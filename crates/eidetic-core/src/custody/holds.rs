// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Durable local protection derived from staging and admitted retention acts.
//!
//! Request and claim IDs come from the host. This local ledger protects the
//! custody bytes; the owning causal log remains the authority over who may
//! release a claim and should replay its accepted acts upon recovery.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc;

use muniment::{TransactionReader, WriteOp};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::copies::{PhysicalCopy, content_prefix, read_local_copy, scope_copy_prefix};
use super::{CustodyScope, hash_slot};
use crate::bundle::{BundleLimits, verify_bundle_closure};
use crate::retention::CustodyStore;
use crate::{
    BlobManifest, Error, Hash, ManifestId, NoFetcher, PayloadSealer, Result, SealedBlobRef,
};

const QUOTA_ERROR: &str = "Retention stored quota exceeded";

/// The native save may still complete when this specific refusal is returned.
pub fn is_quota_exhausted(error: &Error) -> bool {
    error.message == QUOTA_ERROR
}

/// Durable pending closure, protected until acknowledgement or abandonment.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StagedBundle {
    pub scope: CustodyScope,
    pub request: Hash,
    pub root: ManifestId,
    pub members: Vec<ManifestId>,
    copies: BTreeSet<String>,
}

/// Attribution belongs to the act, not the root or storage receipt.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct RetentionClaim {
    pub event: Hash,
    pub claimant: CustodyScope,
    pub root: ManifestId,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
enum StageStatus {
    Pending,
    Acknowledged(Hash),
    Abandoned,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct StageRecord {
    bundle: StagedBundle,
    status: StageStatus,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct ClaimRecord {
    claim: RetentionClaim,
    request: Hash,
    released_by: BTreeSet<String>,
}

fn prefix(scope: CustodyScope, kind: &str) -> String {
    format!("eidetic/holds/v2/{}/{kind}/", scope.key())
}

fn key(scope: CustodyScope, kind: &str, id: Hash) -> String {
    format!("{}{}", prefix(scope, kind), hash_slot(id))
}

fn unpack<T: DeserializeOwned>(raw: &[u8]) -> Result<T> {
    serde_json::from_slice(raw)
        .map_err(|error| Error::new(format!("Invalid retention ledger: {error}")))
}

fn put<T: Serialize>(key: String, record: &T) -> Result<WriteOp> {
    let value = serde_json::to_vec(record).map_err(|error| Error::new(error.to_string()))?;
    Ok(WriteOp::Put { key, value })
}

fn get<T: DeserializeOwned>(reader: &dyn TransactionReader, key: &str) -> Result<Option<T>> {
    reader.get(key)?.map(|raw| unpack(&raw)).transpose()
}

pub(super) async fn transact<T: Send + 'static>(
    store: &dyn CustodyStore,
    transaction: impl FnOnce(&dyn TransactionReader) -> Result<(T, Vec<WriteOp>)> + Send + 'static,
) -> Result<T> {
    let (send, receive) = mpsc::channel();
    store
        .transact(Box::new(move |reader| match transaction(reader) {
            Ok((output, writes)) => {
                let _ = send.send(Ok(output));
                writes
            }
            Err(error) => {
                let _ = send.send(Err(error));
                Vec::new()
            }
        }))
        .await?;
    receive
        .try_recv()
        .map_err(|_| Error::new("Retention transaction did not run"))?
}

/// Verify a complete offline closure and install a lease under a request ID.
/// The transaction rechecks the verified local copies against deletion or
/// replacement, and checks quota against the actual distinct stored copies.
/// A compatible request can be retried without allocating another claim.
#[allow(clippy::too_many_arguments)]
pub async fn stage_bundle(
    store: &mut dyn CustodyStore,
    sealer: Option<&dyn PayloadSealer>,
    scope: CustodyScope,
    request: Hash,
    root: ManifestId,
    closure_limits: BundleLimits,
    max_stored_bytes: u64,
    authorize: &dyn Fn(&BlobManifest) -> Result<()>,
) -> Result<StagedBundle> {
    let stage_key = key(scope, "stage", request);
    let prior = load_stage(store, scope, request).await?;
    if prior.as_ref().is_some_and(|stage| stage.root != root) {
        return Err(Error::new(
            "Retention request already names a different root",
        ));
    }
    let check_scope = |manifest: &BlobManifest| {
        if manifest.custody_scope()? != Some(scope) {
            return Err(Error::new("Retention closure crosses custody scopes"));
        }
        if prior
            .as_ref()
            .is_some_and(|stage| !stage.members.contains(&manifest.id))
        {
            return Err(Error::new("Member was not selected in the staged request"));
        }
        authorize(manifest)
    };
    let closure = verify_bundle_closure(
        store,
        &mut NoFetcher,
        sealer,
        root,
        closure_limits,
        &check_scope,
    )
    .await?;
    let mut checked = Vec::with_capacity(closure.members.len());
    let mut bundle = StagedBundle {
        scope,
        request,
        root,
        members: Vec::new(),
        copies: BTreeSet::new(),
    };
    for member in closure.members {
        let manifest = member.manifest;
        let (copy_key, copy, _) = read_local_copy(store, sealer, &manifest).await?;
        bundle.copies.insert(content_prefix(scope, &manifest));
        bundle.members.push(manifest.id);
        checked.push((manifest, copy_key, copy));
    }
    transact(store, move |reader| {
        if let Some(existing) = get::<StageRecord>(reader, &stage_key)? {
            if existing.bundle != bundle || existing.status == StageStatus::Abandoned {
                return Err(Error::new(
                    "Retention request conflicts with the stored stage",
                ));
            }
            return Ok((existing.bundle, Vec::new()));
        }
        for (manifest, copy_key, copy) in checked {
            let current =
                get::<BlobManifest>(reader, &crate::manifest::scoped_store_key(manifest.id))?;
            if current.as_ref() != Some(&manifest) {
                return Err(Error::new(
                    "Manifest changed while preparing retention; retry",
                ));
            }
            let raw = reader
                .get(&copy_key)?
                .ok_or_else(|| Error::new("Verified copy went missing; retry"))?;
            if PhysicalCopy::decode(&copy_key, &raw)?.0 != copy {
                return Err(Error::new(
                    "Physical copy changed while preparing retention; retry",
                ));
            }
        }
        let (mut live, _) = references(reader, scope)?;
        live.extend(bundle.copies.iter().cloned());
        if stored_bytes(reader, &live)? > max_stored_bytes {
            return Err(Error::new(QUOTA_ERROR));
        }
        let record = StageRecord {
            bundle: bundle.clone(),
            status: StageStatus::Pending,
        };
        Ok((bundle, vec![put(stage_key, &record)?]))
    })
    .await
}

/// Recover owner-local stage metadata without claiming the signed act happened.
pub async fn load_stage(
    store: &dyn CustodyStore,
    scope: CustodyScope,
    request: Hash,
) -> Result<Option<StagedBundle>> {
    if let Some(raw) = store.get(&key(scope, "stage", request)).await? {
        let stage: StageRecord = unpack(&raw)?;
        if stage.bundle.scope != scope || stage.bundle.request != request {
            return Err(Error::new("Stage identity mismatch"));
        }
        if stage.status == StageStatus::Pending {
            return Ok(Some(stage.bundle));
        }
    }
    Ok(None)
}

/// Install one independent claim and acknowledge its lease in one transaction.
/// Call only after the owning, authorized causal operation is durable.
pub async fn acknowledge_stage(
    store: &dyn CustodyStore,
    scope: CustodyScope,
    request: Hash,
    claim: RetentionClaim,
) -> Result<()> {
    if claim.claimant == CustodyScope::Public {
        return Err(Error::new("Retention claims need an accountable claimant"));
    }
    transact(store, move |reader| {
        let claim_key = key(scope, "claim", claim.event);
        if let Some(existing) = get::<ClaimRecord>(reader, &claim_key)? {
            if existing.claim == claim && existing.request == request {
                return Ok(((), Vec::new()));
            }
            return Err(Error::new("Retention event already names another claim"));
        }
        let stage_key = key(scope, "stage", request);
        let mut stage: StageRecord =
            get(reader, &stage_key)?.ok_or_else(|| Error::new("Retention stage is missing"))?;
        if stage.status != StageStatus::Pending || stage.bundle.root != claim.root {
            return Err(Error::new("Retention claim does not match a pending stage"));
        }
        stage.status = StageStatus::Acknowledged(claim.event);
        let record = ClaimRecord {
            claim,
            request,
            released_by: BTreeSet::new(),
        };
        Ok(((), vec![put(claim_key, &record)?, put(stage_key, &stage)?]))
    })
    .await
}

/// Cancel an unadmitted stage. The caller reconciles the durable operation log
/// first; a previously acknowledged stage cannot be abandoned.
pub async fn abandon_stage(
    store: &dyn CustodyStore,
    scope: CustodyScope,
    request: Hash,
) -> Result<()> {
    transact(store, move |reader| {
        let stage_key = key(scope, "stage", request);
        let Some(mut stage) = get::<StageRecord>(reader, &stage_key)? else {
            return Ok(((), Vec::new()));
        };
        match stage.status {
            StageStatus::Pending => {
                stage.status = StageStatus::Abandoned;
                Ok(((), vec![put(stage_key, &stage)?]))
            }
            StageStatus::Abandoned => Ok(((), Vec::new())),
            StageStatus::Acknowledged(_) => Err(Error::new(
                "Admitted stage needs an authorized claim release",
            )),
        }
    })
    .await
}

/// Fold a causal release of a specific claim. Concurrent authorized releases
/// commute and are both preserved. The caller supplies the authorized claimant
/// and release operation ID from its log; editing or reading a root is not
/// evidence of that authority.
pub async fn release_claim(
    store: &dyn CustodyStore,
    scope: CustodyScope,
    claimant: CustodyScope,
    event: Hash,
    release: Hash,
) -> Result<()> {
    transact(store, move |reader| {
        let claim_key = key(scope, "claim", event);
        let mut claim: ClaimRecord =
            get(reader, &claim_key)?.ok_or_else(|| Error::new("Retention claim is missing"))?;
        if claim.claim.claimant != claimant || claim.claim.event != event {
            return Err(Error::new(
                "Release is not authorized for this retention claim",
            ));
        }
        if !claim.released_by.insert(release.to_string()) {
            return Ok(((), Vec::new()));
        }
        Ok(((), vec![put(claim_key, &claim)?]))
    })
    .await
}

fn references(
    reader: &dyn TransactionReader,
    scope: CustodyScope,
) -> Result<(BTreeSet<String>, BTreeSet<String>)> {
    let mut active = BTreeSet::new();
    let mut released = BTreeSet::new();
    for stage_key in reader.list(&prefix(scope, "stage"))? {
        let stage: StageRecord =
            get(reader, &stage_key)?.ok_or_else(|| Error::new("Retention stage is missing"))?;
        if stage.bundle.scope != scope || key(scope, "stage", stage.bundle.request) != stage_key {
            return Err(Error::new("Retention stage identity mismatch"));
        }
        let active_stage = match stage.status {
            StageStatus::Pending => true,
            StageStatus::Abandoned => false,
            StageStatus::Acknowledged(event) => {
                let claim: ClaimRecord = get(reader, &key(scope, "claim", event))?
                    .ok_or_else(|| Error::new("Acknowledged stage has no claim"))?;
                if claim.request != stage.bundle.request
                    || claim.claim.root != stage.bundle.root
                    || claim.claim.event != event
                {
                    return Err(Error::new("Acknowledged claim conflicts with its stage"));
                }
                claim.released_by.is_empty()
            }
        };
        if active_stage {
            active.extend(stage.bundle.copies);
        } else {
            released.extend(stage.bundle.copies);
        }
    }
    Ok((active, released))
}

fn inspect_held_copies(
    reader: &dyn TransactionReader,
    prefixes: &BTreeSet<String>,
    mut inspect: impl FnMut(PhysicalCopy) -> Result<()>,
) -> Result<()> {
    for prefix in prefixes {
        let copies = reader.list(prefix)?;
        if copies.is_empty() {
            return Err(Error::new("Held content has no physical copy"));
        }
        for key in copies {
            let raw = reader
                .get(&key)?
                .ok_or_else(|| Error::new("Held copy is missing"))?;
            inspect(PhysicalCopy::decode(&key, &raw)?.0)?;
        }
    }
    Ok(())
}

fn stored_bytes(reader: &dyn TransactionReader, prefixes: &BTreeSet<String>) -> Result<u64> {
    let mut bytes = 0u64;
    inspect_held_copies(reader, prefixes, |copy| {
        bytes = bytes
            .checked_add(copy.stored_bytes)
            .ok_or_else(|| Error::new("Retention accounting overflow"))?;
        Ok(())
    })?;
    Ok(bytes)
}

fn protect(
    reader: &dyn TransactionReader,
    active: &mut BTreeSet<String>,
    scope: CustodyScope,
    protected: Vec<ManifestId>,
) -> Result<()> {
    for id in protected {
        let manifest: BlobManifest = get(reader, &crate::manifest::scoped_store_key(id))?
            .ok_or_else(|| Error::new("Externally protected manifest is missing"))?;
        manifest.verify_identity()?;
        if manifest.id != id || manifest.custody_scope()? != Some(scope) {
            return Err(Error::new(
                "Externally protected manifest has the wrong scope",
            ));
        }
        active.insert(content_prefix(scope, &manifest));
    }
    Ok(())
}

/// Actual on-disk body bytes charged to live stages and claims, including
/// sealing overhead. Multiple compatible manifest IDs may share a copy.
pub async fn charged_bytes(store: &dyn CustodyStore, scope: CustodyScope) -> Result<u64> {
    transact(store, move |reader| {
        let (active, _) = references(reader, scope)?;
        Ok((stored_bytes(reader, &active)?, Vec::new()))
    })
    .await
}

/// Physical sealing bindings protected by a pending stage, an active claim,
/// or an externally held manifest, in one consistent store snapshot. When
/// several copies of held content exist, every seal counts, including the
/// older one until the owner verifies and retires that physical copy.
///
/// The caller supplies every member of externally held closures and keeps
/// its single-writer guard through any key retirement decision. This snapshot
/// does not inspect application authority, causal or offline recovery holds,
/// and does not establish that any epoch is decryptable or safe to forget.
pub async fn held_seals(
    store: &dyn CustodyStore,
    scope: CustodyScope,
    protected: &[ManifestId],
) -> Result<Vec<SealedBlobRef>> {
    let protected = protected.to_vec();
    transact(store, move |reader| {
        let (mut active, _) = references(reader, scope)?;
        protect(reader, &mut active, scope, protected)?;
        let mut seals = BTreeMap::new();
        inspect_held_copies(reader, &active, |copy| {
            if let Some(seal) = copy.seal {
                seals
                    .entry((seal.epoch.0, seal.format.clone()))
                    .or_insert(seal);
            }
            Ok(())
        })?;
        Ok((seals.into_values().collect(), Vec::new()))
    })
    .await
}

/// Reclaim only physical copies whose ledger dependencies have all ended.
/// The owner must pass the complete externally protected manifest set under
/// the same lock as its other consumers (working bases, imports, transfer
/// leases, caches that promise pinning). Unknown roots are not deletable.
/// Manifests and release tombstones remain, so recorded history survives.
pub async fn collect_released(
    store: &dyn CustodyStore,
    scope: CustodyScope,
    protected: &[ManifestId],
) -> Result<u64> {
    collect(store, scope, protected, false).await
}

/// Reclaim unclaimed copies, including bodies left before a manifest write or
/// after a quota refusal. In addition to supplying every external hold, the
/// owning writer must exclude concurrent scoped deposits until this completes.
pub async fn collect_unclaimed(
    store: &dyn CustodyStore,
    scope: CustodyScope,
    protected: &[ManifestId],
) -> Result<u64> {
    collect(store, scope, protected, true).await
}

async fn collect(
    store: &dyn CustodyStore,
    scope: CustodyScope,
    protected: &[ManifestId],
    include_orphans: bool,
) -> Result<u64> {
    if !store.single_owner() {
        return Err(Error::new(
            "Physical collection requires a single-owner store",
        ));
    }
    let protected = protected.to_vec();
    transact(store, move |reader| {
        let (mut active, released) = references(reader, scope)?;
        protect(reader, &mut active, scope, protected)?;
        let mut freed = 0u64;
        let mut writes = Vec::new();
        let candidates = if include_orphans {
            reader.list(&scope_copy_prefix(scope))?
        } else {
            let mut candidates = Vec::new();
            for copy_prefix in released.difference(&active) {
                candidates.extend(reader.list(copy_prefix)?);
            }
            candidates
        };
        for key in candidates {
            let raw = reader
                .get(&key)?
                .ok_or_else(|| Error::new("Released copy is missing"))?;
            let copy = PhysicalCopy::decode(&key, &raw)?.0;
            if include_orphans && active.contains(&copy.content_prefix()) {
                continue;
            }
            freed = freed
                .checked_add(copy.stored_bytes)
                .ok_or_else(|| Error::new("Retention accounting overflow"))?;
            writes.push(WriteOp::Delete { key });
        }
        Ok((freed, writes))
    })
    .await
}
