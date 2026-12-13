// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::*;

struct RemoteBody(Option<Vec<u8>>);

#[async_trait::async_trait(?Send)]
impl crate::BlobFetcher for RemoteBody {
    async fn fetch(&mut self, _source: &crate::BlobSource) -> Result<Option<Vec<u8>>> {
        Ok(self.0.take())
    }
}

#[test]
fn a_verified_remote_body_is_cached_in_its_scoped_namespace() {
    pollster::block_on(async {
        let mut origin = MemoryBackend::default();
        let mut receiver = MemoryBackend::default();
        let bytes = b"shared bytes";
        let schema = schema("remote");
        let scope = CustodyScope::Public;
        let privacy = PrivacyClass::PublicPortable;
        let id = save_scoped_payload(&mut origin, None, scope, schema, bytes, privacy)
            .await
            .unwrap();
        let mut manifest = load_manifest(&mut origin, id).await.unwrap().unwrap();
        manifest.sources.push(crate::BlobSource::Https {
            url: "https://example.test/body".to_string(),
        });
        save_manifest(&mut receiver, &manifest).await.unwrap();
        let legacy_key = format!("blob:{}", manifest.content_hash.to_hex());
        let unrelated_copy = b"legacy sealed bytes";
        receiver.put(&legacy_key, unrelated_copy).await.unwrap();
        let mut fetcher = RemoteBody(Some(b"incorrect bytes".to_vec()));
        assert!(
            load_payload_sealed(&mut receiver, &mut fetcher, None, schema, id)
                .await
                .is_err()
        );
        assert!(
            physical_copies(&receiver, &manifest)
                .await
                .unwrap()
                .is_empty()
        );
        let mut fetcher = RemoteBody(Some(bytes.to_vec()));
        assert_eq!(
            load_payload_sealed(&mut receiver, &mut fetcher, None, schema, id)
                .await
                .unwrap()
                .unwrap(),
            bytes
        );
        assert_eq!(
            load_payload_sealed(&mut receiver, &mut NoFetcher, None, schema, id)
                .await
                .unwrap()
                .unwrap(),
            bytes
        );
        assert_eq!(
            receiver.get(&legacy_key).await.unwrap().unwrap(),
            unrelated_copy
        );
    });
}

#[test]
fn scoped_manifest_identity_uses_canonical_framing() {
    let content = Hash::of(b"content");
    let schema = schema("test-schema/v1");
    // Fixed CBOR framing independent of the serializer under test:
    // six array entries, ASCII strings with their canonical length headers.
    let mut expected = b"\x86\x70eidetic.manifest\x02\x78\x47".to_vec();
    expected.extend(content.to_string().bytes());
    expected.extend_from_slice(b"\x78\x47");
    expected.extend(schema.to_string().bytes());
    expected.extend_from_slice(b"\x6fpublic-portable\x66public");
    assert_eq!(
        scoped_manifest_id(
            CustodyScope::Public,
            schema,
            PrivacyClass::PublicPortable,
            content
        )
        .unwrap(),
        ManifestId::from_hash(Hash::of(&expected)),
    );
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn only_granted_history_replicates_and_reopens_after_recipient_restart() {
    pollster::block_on(async {
        let mut source = MemoryBackend::default();
        let group = CustodyScope::Moot([7; 32]);
        let privacy = PrivacyClass::MootScoped;
        let old_epoch = Epoch(1, false);
        let current_epoch = Epoch(2, false);
        let leaf = save_scoped_payload(
            &mut source,
            Some(&old_epoch),
            group,
            schema("body"),
            b"precise old text",
            privacy,
        )
        .await
        .unwrap();
        let granted = save_scoped_typed(
            &mut source,
            Some(&old_epoch),
            group,
            &bundle(vec![member(leaf, true)]),
            privacy,
        )
        .await
        .unwrap();
        let denied = save_scoped_typed(
            &mut source,
            Some(&old_epoch),
            group,
            &bundle(vec![]),
            privacy,
        )
        .await
        .unwrap();
        let grant = |manifest: &BlobManifest| {
            if [granted, leaf].contains(&manifest.id) {
                Ok(())
            } else {
                Err(Error::new("Not in the history grant"))
            }
        };
        let path = tempfile::tempdir().unwrap();
        let mut recipient = muniment::DirectoryBackend::open(path.path()).unwrap();
        let limits = BundleLimits::default();
        assert!(
            replicate_scoped_bundle(
                &mut source,
                Some(&old_epoch),
                &mut recipient,
                Some(&current_epoch),
                group,
                denied,
                limits,
                &grant
            )
            .await
            .is_err()
        );
        assert!(
            load_manifest(&mut recipient, denied)
                .await
                .unwrap()
                .is_none()
        );
        replicate_scoped_bundle(
            &mut source,
            Some(&old_epoch),
            &mut recipient,
            Some(&current_epoch),
            group,
            granted,
            limits,
            &grant,
        )
        .await
        .unwrap();
        let request = Hash::of(b"historical import");
        stage_bundle(
            &mut recipient,
            Some(&current_epoch),
            group,
            request,
            granted,
            limits,
            4096,
            &grant,
        )
        .await
        .unwrap();
        drop(recipient);
        drop(source);

        let mut offline = muniment::DirectoryBackend::open(path.path()).unwrap();
        assert!(
            load_stage(&offline, group, request)
                .await
                .unwrap()
                .is_some()
        );
        let claim = RetentionClaim {
            event: Hash::of(b"admitted historical import"),
            claimant: PERSON,
            root: granted,
        };
        acknowledge_stage(&offline, group, request, claim)
            .await
            .unwrap();
        let closure = verify_bundle_closure(
            &mut offline,
            &mut NoFetcher,
            Some(&current_epoch),
            granted,
            limits,
            &grant,
        )
        .await
        .unwrap();
        assert_eq!(closure.members[1].bytes, b"precise old text");
        assert!(
            verify_bundle_closure(
                &mut offline,
                &mut NoFetcher,
                Some(&old_epoch),
                granted,
                limits,
                &grant
            )
            .await
            .is_err()
        );
        assert!(load_manifest(&mut offline, denied).await.unwrap().is_none());
    });
}

#[test]
fn legacy_clear_writer_cannot_replace_an_existing_seal() {
    pollster::block_on(async {
        let mut store = MemoryBackend::default();
        let bytes = b"legacy acquisition";
        let sealer = Epoch(1, false);
        let provenance = ProvenanceRecord {
            origin: ProvenanceOrigin::Generated,
            upstream: Vec::new(),
            tooling: None,
            generated_at: Timestamp::ZERO,
        };
        let trust = TrustEnvelope {
            level: TrustLevel::SelfAsserted,
            signatures: Vec::new(),
            moderation_state: ModerationState::Unreviewed,
        };
        let id = crate::save_payload_sealed(
            &mut store,
            Some(&sealer),
            schema("test"),
            bytes,
            Vec::new(),
            LOCAL,
            provenance.clone(),
            trust.clone(),
            Timestamp::ZERO,
        )
        .await
        .unwrap();
        let before = load_manifest(&mut store, id).await.unwrap().unwrap();
        assert!(
            crate::save_payload_sealed(
                &mut store,
                None,
                schema("test"),
                bytes,
                Vec::new(),
                LOCAL,
                provenance,
                trust,
                Timestamp::ZERO
            )
            .await
            .is_err()
        );
        assert_eq!(
            load_manifest(&mut store, id).await.unwrap().unwrap(),
            before
        );
        assert_eq!(
            load_payload_sealed(
                &mut store,
                &mut NoFetcher,
                Some(&sealer),
                schema("test"),
                id
            )
            .await
            .unwrap()
            .unwrap(),
            bytes
        );
    });
}
