// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::holds::*;
use super::*;
use crate::bundle::{Bundle, BundleLimits, BundleMember, verify_bundle_closure};
use crate::manifest::{load_manifest, save_manifest};
use crate::{MemoryBackend, NoFetcher, SealEpochId, SealedBlobRef, load_payload_sealed};

const PERSON: CustodyScope = CustodyScope::Persona([1; 32]);
const LOCAL: PrivacyClass = PrivacyClass::LocalOnly;

struct Epoch(u8, bool);

impl PayloadSealer for Epoch {
    fn seal(&self, hash: &Hash, clear: &[u8]) -> Result<(Vec<u8>, SealedBlobRef)> {
        let marker = SealedBlobRef {
            epoch: SealEpochId([self.0; 16]),
            format: "test".to_string(),
        };
        let mut sealed = hash.as_bytes().to_vec();
        sealed.extend(clear.iter().map(|byte| byte ^ self.0));
        Ok((sealed, marker))
    }

    fn unseal(&self, hash: &Hash, marker: &SealedBlobRef, sealed: &[u8]) -> Result<Vec<u8>> {
        let epoch = marker.epoch.0[0];
        if (epoch != self.0 && !self.1) || !sealed.starts_with(hash.as_bytes()) {
            return Err(Error::new("Not a held epoch or binding mismatch"));
        }
        Ok(sealed[32..].iter().map(|byte| byte ^ epoch).collect())
    }
}

fn schema(name: &str) -> SchemaRef {
    SchemaRef::from_id(ManifestId::of_blob(name.as_bytes()))
}

fn member(id: ManifestId, required: bool) -> BundleMember {
    BundleMember {
        kind: "member".into(),
        manifest: id,
        required,
        note: None,
    }
}

fn bundle(members: Vec<BundleMember>) -> Bundle {
    Bundle {
        bundle_id: "test".into(),
        bundle_kind: "test".into(),
        description: String::new(),
        members,
    }
}

fn permit(_: &BlobManifest) -> Result<()> {
    Ok(())
}

#[test]
fn content_schema_scope_and_epoch_are_independent() {
    pollster::block_on(async {
        let mut store = MemoryBackend::default();
        let data = b"same source";
        let sealer = Epoch(1, false);
        let group = CustodyScope::Moot([2; 32]);
        let a = save_scoped_payload(&mut store, Some(&sealer), PERSON, schema("a"), data, LOCAL)
            .await
            .unwrap();
        let b = save_scoped_payload(&mut store, Some(&sealer), PERSON, schema("b"), data, LOCAL)
            .await
            .unwrap();
        let c = save_scoped_payload(
            &mut store,
            Some(&sealer),
            group,
            schema("a"),
            data,
            PrivacyClass::MootScoped,
        )
        .await
        .unwrap();
        let other_group = save_scoped_payload(
            &mut store,
            Some(&sealer),
            CustodyScope::Moot([3; 32]),
            schema("a"),
            data,
            PrivacyClass::MootScoped,
        )
        .await
        .unwrap();
        let public = save_scoped_payload(
            &mut store,
            None,
            CustodyScope::Public,
            schema("a"),
            data,
            PrivacyClass::PublicPortable,
        )
        .await
        .unwrap();
        assert_eq!(
            std::collections::HashSet::from([a, b, c, other_group, public]).len(),
            5
        );
        let record = load_manifest(&mut store, a).await.unwrap().unwrap();
        let other = load_manifest(&mut store, b).await.unwrap().unwrap();
        assert_eq!(record.content_hash, other.content_hash);
        assert_eq!(
            physical_copies(&store, &record).await.unwrap(),
            physical_copies(&store, &other).await.unwrap()
        );
        assert_ne!(a.0, record.content_hash);
        assert!(
            load_payload_sealed(
                &mut store,
                &mut NoFetcher,
                Some(&Epoch(2, false)),
                schema("a"),
                a
            )
            .await
            .is_err()
        );
        assert!(
            load_payload_sealed(&mut store, &mut NoFetcher, None, schema("a"), c)
                .await
                .is_err()
        );
        assert_eq!(
            save_scoped_payload(
                &mut store,
                Some(&Epoch(2, false)),
                PERSON,
                schema("a"),
                data,
                LOCAL
            )
            .await
            .unwrap(),
            a
        );
        let physical = physical_copies(&store, &record).await.unwrap();
        assert_eq!(physical.len(), 2);
        for epoch in [1, 2] {
            assert_eq!(
                load_payload_sealed(
                    &mut store,
                    &mut NoFetcher,
                    Some(&Epoch(epoch, false)),
                    schema("a"),
                    a
                )
                .await
                .unwrap()
                .unwrap(),
                data
            );
        }
        assert_eq!(record, load_manifest(&mut store, a).await.unwrap().unwrap());

        let by_epoch = |epoch| {
            physical
                .iter()
                .find(|copy| {
                    copy.seal
                        .as_ref()
                        .is_some_and(|seal| seal.epoch == SealEpochId([epoch; 16]))
                })
                .unwrap()
        };
        let epoch_hold = |_: &PhysicalCopy, _: &PhysicalCopy| {
            Err(Error::new("Offline member still needs old epoch"))
        };
        assert!(
            retire_rotated_copy(
                &store,
                &record,
                &Epoch(2, false),
                by_epoch(1),
                by_epoch(2),
                &epoch_hold
            )
            .await
            .is_err()
        );
        let allow = |_: &PhysicalCopy, _: &PhysicalCopy| Ok(());
        retire_rotated_copy(
            &store,
            &record,
            &Epoch(2, false),
            by_epoch(1),
            by_epoch(2),
            &allow,
        )
        .await
        .unwrap();
        assert_eq!(
            physical_copies(&store, &record).await.unwrap(),
            [by_epoch(2).clone()]
        );

        let mut stripped = record.clone();
        stripped.schema_metadata = serde_json::Value::Null;
        assert!(save_manifest(&mut store, &stripped).await.is_err());
        let mut wrong_schema = record;
        wrong_schema.schema = schema("substituted");
        assert!(save_manifest(&mut store, &wrong_schema).await.is_err());
    });
}

#[test]
fn required_members_and_changed_grants_are_verified_after_staging() {
    pollster::block_on(async {
        let mut store = MemoryBackend::default();
        let sealer = Epoch(1, false);
        let leaf = save_scoped_payload(
            &mut store,
            Some(&sealer),
            PERSON,
            schema("leaf"),
            b"leaf",
            LOCAL,
        )
        .await
        .unwrap();
        let missing = ManifestId::of_blob(b"not on this device");
        let inner = save_scoped_typed(
            &mut store,
            Some(&sealer),
            PERSON,
            &bundle(vec![member(leaf, true), member(missing, false)]),
            LOCAL,
        )
        .await
        .unwrap();
        let root = save_scoped_typed(
            &mut store,
            Some(&sealer),
            PERSON,
            &bundle(vec![member(inner, true), member(leaf, true)]),
            LOCAL,
        )
        .await
        .unwrap();
        let closure = verify_bundle_closure(
            &mut store,
            &mut NoFetcher,
            Some(&sealer),
            root,
            BundleLimits::default(),
            &permit,
        )
        .await
        .unwrap();
        assert_eq!(
            closure
                .members
                .iter()
                .map(|member| member.manifest.id)
                .collect::<Vec<_>>(),
            [root, inner, leaf]
        );
        assert_eq!(closure.omitted_optional, [missing]);
        assert!(
            verify_bundle_closure(
                &mut store,
                &mut NoFetcher,
                Some(&sealer),
                root,
                BundleLimits {
                    max_depth: 1,
                    ..BundleLimits::default()
                },
                &permit
            )
            .await
            .is_err()
        );
        let denied = |manifest: &BlobManifest| {
            if manifest.id == leaf {
                Err(Error::new("Grant revoked"))
            } else {
                Ok(())
            }
        };
        assert!(
            verify_bundle_closure(
                &mut store,
                &mut NoFetcher,
                Some(&sealer),
                root,
                BundleLimits::default(),
                &denied
            )
            .await
            .is_err()
        );
        crate::delete_manifest(&mut store, leaf).await.unwrap();
        assert!(
            verify_bundle_closure(
                &mut store,
                &mut NoFetcher,
                Some(&sealer),
                root,
                BundleLimits::default(),
                &permit
            )
            .await
            .is_err()
        );
    });
}

#[test]
fn separate_claims_keep_shared_physical_bytes_until_last_authorized_release() {
    pollster::block_on(async {
        let mut store = MemoryBackend::default();
        let sealer = Epoch(1, false);
        let leaf = save_scoped_payload(
            &mut store,
            Some(&sealer),
            PERSON,
            schema("leaf"),
            b"leaf",
            LOCAL,
        )
        .await
        .unwrap();
        let root = save_scoped_typed(
            &mut store,
            Some(&sealer),
            PERSON,
            &bundle(vec![member(leaf, true)]),
            LOCAL,
        )
        .await
        .unwrap();
        let requests = [Hash::of(b"automatic"), Hash::of(b"manual")];
        let claims = [
            RetentionClaim {
                event: Hash::of(b"auto event"),
                claimant: PERSON,
                root,
            },
            RetentionClaim {
                event: Hash::of(b"manual event"),
                claimant: CustodyScope::Persona([2; 32]),
                root,
            },
        ];
        let quota = stage_bundle(
            &mut store,
            Some(&sealer),
            PERSON,
            requests[0],
            root,
            BundleLimits::default(),
            0,
            &permit,
        )
        .await
        .unwrap_err();
        assert!(is_quota_exhausted(&quota));
        assert!(
            load_stage(&store, PERSON, requests[0])
                .await
                .unwrap()
                .is_none()
        );
        for (request, claim) in requests.into_iter().zip(claims) {
            let stage = stage_bundle(
                &mut store,
                Some(&sealer),
                PERSON,
                request,
                root,
                BundleLimits::default(),
                4096,
                &permit,
            )
            .await
            .unwrap();
            assert_eq!(
                load_stage(&store, PERSON, request).await.unwrap(),
                Some(stage)
            );
            acknowledge_stage(&store, PERSON, request, claim)
                .await
                .unwrap();
            acknowledge_stage(&store, PERSON, request, claim)
                .await
                .unwrap();
        }
        let mut physical_bytes = 0;
        for id in [root, leaf] {
            let manifest = load_manifest(&mut store, id).await.unwrap().unwrap();
            physical_bytes += physical_copies(&store, &manifest).await.unwrap()[0].stored_bytes;
        }
        assert_eq!(charged_bytes(&store, PERSON).await.unwrap(), physical_bytes);
        let release = Hash::of(b"first release");
        assert!(
            release_claim(&store, PERSON, PERSON, claims[1].event, release)
                .await
                .is_err()
        );
        release_claim(&store, PERSON, PERSON, claims[0].event, release)
            .await
            .unwrap();
        release_claim(&store, PERSON, PERSON, claims[0].event, release)
            .await
            .unwrap();
        assert_eq!(collect_released(&store, PERSON, &[]).await.unwrap(), 0);
        assert!(
            verify_bundle_closure(
                &mut store,
                &mut NoFetcher,
                Some(&sealer),
                root,
                BundleLimits::default(),
                &permit
            )
            .await
            .is_ok()
        );
        release_claim(
            &store,
            PERSON,
            claims[1].claimant,
            claims[1].event,
            Hash::of(b"second release"),
        )
        .await
        .unwrap();
        assert!(collect_released(&store, PERSON, &[leaf]).await.unwrap() > 0);
        assert!(
            verify_bundle_closure(
                &mut store,
                &mut NoFetcher,
                Some(&sealer),
                root,
                BundleLimits::default(),
                &permit
            )
            .await
            .is_err()
        );
        assert!(collect_released(&store, PERSON, &[]).await.unwrap() > 0);
        assert_eq!(charged_bytes(&store, PERSON).await.unwrap(), 0);
    });
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn epoch_inventory_counts_pending_and_independent_claims_across_rotation() {
    pollster::block_on(async {
        let path = tempfile::tempdir().unwrap();
        let mut store = muniment::DirectoryBackend::open(path.path()).unwrap();
        let group = CustodyScope::Moot([8; 32]);
        let privacy = PrivacyClass::MootScoped;
        let old = Epoch(1, false);
        let current = Epoch(2, true);
        let body = bundle(Vec::new());
        let root = save_scoped_typed(&mut store, Some(&old), group, &body, privacy)
            .await
            .unwrap();
        let external = save_scoped_payload(
            &mut store,
            Some(&old),
            group,
            schema("external"),
            b"work in progress",
            privacy,
        )
        .await
        .unwrap();
        let first = Hash::of(b"pending");
        let second = Hash::of(b"manual");
        for request in [first, second] {
            stage_bundle(
                &mut store,
                Some(&old),
                group,
                request,
                root,
                BundleLimits::default(),
                4096,
                &permit,
            )
            .await
            .unwrap();
        }
        let event = Hash::of(b"admitted second claim");
        let claim = RetentionClaim {
            event,
            claimant: PERSON,
            root,
        };
        acknowledge_stage(&store, group, second, claim)
            .await
            .unwrap();
        assert_eq!(
            save_scoped_typed(&mut store, Some(&current), group, &body, privacy)
                .await
                .unwrap(),
            root
        );
        let epochs =
            |seals: Vec<SealedBlobRef>| seals.into_iter().map(|s| s.epoch).collect::<Vec<_>>();
        let old_epoch = SealEpochId([1; 16]);
        let new_epoch = SealEpochId([2; 16]);
        drop(store);
        let mut store = muniment::DirectoryBackend::open(path.path()).unwrap();
        assert_eq!(
            epochs(held_seals(&store, group, &[]).await.unwrap()),
            [old_epoch, new_epoch]
        );
        release_claim(
            &store,
            group,
            PERSON,
            event,
            Hash::of(b"release only manual"),
        )
        .await
        .unwrap();
        assert_eq!(
            epochs(held_seals(&store, group, &[]).await.unwrap()),
            [old_epoch, new_epoch]
        );

        let manifest = load_manifest(&mut store, root).await.unwrap().unwrap();
        let bound = physical_copies(&store, &manifest).await.unwrap();
        let old_copy = bound
            .iter()
            .find(|p| p.seal.as_ref().unwrap().epoch == old_epoch)
            .unwrap();
        let new_copy = bound
            .iter()
            .find(|p| p.seal.as_ref().unwrap().epoch == new_epoch)
            .unwrap();
        retire_rotated_copy(&store, &manifest, &current, old_copy, new_copy, &|_, _| {
            Ok(())
        })
        .await
        .unwrap();
        drop(store);
        let store = muniment::DirectoryBackend::open(path.path()).unwrap();
        assert_eq!(
            epochs(held_seals(&store, group, &[]).await.unwrap()),
            [new_epoch]
        );
        assert_eq!(
            epochs(held_seals(&store, group, &[external]).await.unwrap()),
            [old_epoch, new_epoch]
        );
        assert!(held_seals(&store, PERSON, &[external]).await.is_err());

        abandon_stage(&store, group, first).await.unwrap();
        assert!(held_seals(&store, group, &[]).await.unwrap().is_empty());
        assert_eq!(
            epochs(held_seals(&store, group, &[external]).await.unwrap()),
            [old_epoch]
        );
    });
}

mod retained_access;
