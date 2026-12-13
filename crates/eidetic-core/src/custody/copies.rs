// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use super::{CustodyScope, hash_slot, privacy_tag};
use crate::{
    BlobFetcher, BlobManifest, BlobSource, Error, Hash, PayloadSealer, PrivacyClass, Result,
    SealedBlobRef, Store,
};
use serde::{Deserialize, Serialize};

const PREFIX: &str = "eidetic/copies/v2/";
const LOCATOR_PREFIX: &str = "eidetic/locators/v2/";
const MAX_COPY_HEADER: usize = 4096;

/// One actual storage binding, independent of any particular manifest or act.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PhysicalCopy {
    pub scope: CustodyScope,
    pub privacy: PrivacyClass,
    pub content_hash: Hash,
    pub stored_hash: Hash,
    pub stored_bytes: u64,
    pub seal: Option<SealedBlobRef>,
    /// Digest of the scope-bound plaintext supplied to the host sealer.
    pub seal_input_hash: Option<Hash>,
}

pub(super) fn scope_copy_prefix(scope: CustodyScope) -> String {
    format!("{PREFIX}{}/", scope.key())
}

pub(super) fn content_prefix(scope: CustodyScope, manifest: &BlobManifest) -> String {
    payload_prefix(scope, manifest.privacy, manifest.content_hash)
}

fn payload_prefix(scope: CustodyScope, privacy: PrivacyClass, digest: Hash) -> String {
    format!(
        "{}{}/{}/",
        scope_copy_prefix(scope),
        privacy_tag(privacy),
        hash_slot(digest),
    )
}

fn locator_prefix(manifest: &BlobManifest) -> String {
    format!(
        "{LOCATOR_PREFIX}public/{}/",
        hash_slot(manifest.content_hash)
    )
}

/// Admit advisory locations independently of the immutable logical record.
/// Protected transfer uses an authorized importer and the recipient's sealer.
pub(crate) async fn store_scoped_locators(
    store: &dyn Store,
    manifest: &BlobManifest,
) -> Result<()> {
    if !manifest.sources.is_empty() && manifest.custody_scope()? != Some(CustodyScope::Public) {
        return Err(Error::new(
            "Protected source locators need an authorized importer",
        ));
    }
    let prefix = locator_prefix(manifest);
    for source in &manifest.sources {
        let bytes = serde_json::to_vec(source).map_err(|error| Error::new(error.to_string()))?;
        store
            .put(&format!("{prefix}{}", hash_slot(Hash::of(&bytes))), &bytes)
            .await?;
    }
    Ok(())
}

async fn scoped_locators(store: &dyn Store, manifest: &BlobManifest) -> Result<Vec<BlobSource>> {
    let prefix = locator_prefix(manifest);
    let mut sources = manifest.sources.clone();
    for key in store.list(&prefix).await? {
        if let Some(raw) = store.get(&key).await? {
            if key != format!("{prefix}{}", hash_slot(Hash::of(&raw))) {
                return Err(Error::new("Scoped locator integrity mismatch"));
            }
            sources
                .push(serde_json::from_slice(&raw).map_err(|error| Error::new(error.to_string()))?);
        }
    }
    Ok(sources)
}

fn seal_context(scope: CustodyScope, privacy: PrivacyClass) -> String {
    format!("eidetic.copy/v2/{}/{}/", scope.key(), privacy_tag(privacy))
}

impl PhysicalCopy {
    pub(super) fn content_prefix(&self) -> String {
        payload_prefix(self.scope, self.privacy, self.content_hash)
    }

    fn key(&self) -> String {
        let seal = self.seal.as_ref().map_or_else(
            || "clear".to_string(),
            |seal| {
                format!(
                    "{}/{}",
                    seal.epoch.to_hex(),
                    Hash::of(seal.format.as_bytes()).to_hex()
                )
            },
        );
        format!(
            "{}{seal}/{}",
            self.content_prefix(),
            hash_slot(self.stored_hash)
        )
    }

    fn encode(&self, body: &[u8]) -> Result<Vec<u8>> {
        let header = serde_json::to_vec(self).map_err(|e| Error::new(e.to_string()))?;
        if header.len() > MAX_COPY_HEADER {
            return Err(Error::new("Physical copy header exceeds its limit"));
        }
        let mut packed = Vec::with_capacity(4 + header.len() + body.len());
        packed.extend_from_slice(&(header.len() as u32).to_be_bytes());
        packed.extend(header);
        packed.extend_from_slice(body);
        Ok(packed)
    }

    pub(super) fn decode<'a>(key: &str, raw: &'a [u8]) -> Result<(Self, &'a [u8])> {
        let header_size = raw
            .first_chunk::<4>()
            .map(|len| u32::from_be_bytes(*len) as usize)
            .filter(|len| *len <= MAX_COPY_HEADER)
            .ok_or_else(|| Error::new("Invalid physical copy framing"))?;
        let (header, body) = raw[4..]
            .split_at_checked(header_size)
            .ok_or_else(|| Error::new("Truncated physical copy header"))?;
        let copy: Self = serde_json::from_slice(header).map_err(|e| Error::new(e.to_string()))?;
        if !copy.scope.admits(copy.privacy)
            || (copy.scope == CustodyScope::Public) != copy.seal.is_none()
            || copy.seal_input_hash.is_some() != copy.seal.is_some()
            || copy.key() != key
            || copy.stored_bytes != body.len() as u64
            || copy.stored_hash != Hash::of(body)
        {
            return Err(Error::new(
                "Physical copy binding or stored integrity mismatch",
            ));
        }
        Ok((copy, body))
    }

    fn open(
        &self,
        manifest: &BlobManifest,
        sealer: Option<&dyn PayloadSealer>,
        bytes: &[u8],
    ) -> Result<Vec<u8>> {
        let clear = match &self.seal {
            Some(seal) => {
                let sealer = sealer.ok_or_else(|| {
                    Error::new("Scoped copy is sealed; its epoch key is required")
                })?;
                let hash = self
                    .seal_input_hash
                    .ok_or_else(|| Error::new("Missing scoped seal digest"))?;
                let framed = sealer.unseal(&hash, seal, bytes)?;
                if Hash::of(&framed) != hash {
                    return Err(Error::new("Scoped seal digest mismatch"));
                }
                framed
                    .strip_prefix(seal_context(self.scope, self.privacy).as_bytes())
                    .ok_or_else(|| Error::new("Scoped seal binding mismatch"))?
                    .to_vec()
            }
            None => bytes.to_vec(),
        };
        manifest.verify_content(&clear)?;
        Ok(clear)
    }
}

/// Enumerate and hash-verify physical records currently present for a logical
/// manifest. This is an inventory operation, not a claim of readable plaintext.
pub async fn physical_copies(
    store: &dyn Store,
    manifest: &BlobManifest,
) -> Result<Vec<PhysicalCopy>> {
    manifest.verify_identity()?;
    let scope = manifest
        .custody_scope()?
        .ok_or_else(|| Error::new("Not a scoped manifest"))?;
    let mut copies = Vec::new();
    for key in store.list(&content_prefix(scope, manifest)).await? {
        if let Some(raw) = store.get(&key).await? {
            copies.push(PhysicalCopy::decode(&key, &raw)?.0);
        }
    }
    Ok(copies)
}

/// Retire one old physical copy after resealing and opening its replacement.
/// The custody owner must authorize the exact transition and keep its writer
/// lock while checking the epoch obligations (decryption, authority, pending
/// causality and offline recovery). This does not retire an epoch key.
pub async fn retire_rotated_copy(
    store: &dyn crate::retention::CustodyStore,
    manifest: &BlobManifest,
    sealer: &dyn PayloadSealer,
    old: &PhysicalCopy,
    replacement: &PhysicalCopy,
    authorize: &dyn Fn(&PhysicalCopy, &PhysicalCopy) -> Result<()>,
) -> Result<()> {
    manifest.verify_identity()?;
    let scope = manifest
        .custody_scope()?
        .ok_or_else(|| Error::new("Not a scoped manifest"))?;
    if old.scope != scope
        || replacement.scope != scope
        || old.content_hash != manifest.content_hash
        || replacement.content_hash != manifest.content_hash
        || old.privacy != manifest.privacy
        || replacement.privacy != manifest.privacy
        || old.seal.is_none()
        || replacement.seal.is_none()
        || old.seal == replacement.seal
    {
        return Err(Error::new("Seal rotation does not preserve scoped content"));
    }
    authorize(old, replacement)?;
    let replacement_key = replacement.key();
    let raw = store
        .get(&replacement_key)
        .await?
        .ok_or_else(|| Error::new("Replacement copy is absent"))?;
    let (verified, bytes) = PhysicalCopy::decode(&replacement_key, &raw)?;
    if &verified != replacement {
        return Err(Error::new("Replacement copy changed"));
    }
    verified.open(manifest, Some(sealer), bytes)?;
    let old_key = old.key();
    super::holds::transact(store, move |reader| {
        let current = reader
            .get(&replacement_key)?
            .ok_or_else(|| Error::new("Replacement copy went missing"))?;
        if PhysicalCopy::decode(&replacement_key, &current)?.0 != verified {
            return Err(Error::new("Replacement copy changed during rotation"));
        }
        Ok(((), vec![muniment::WriteOp::Delete { key: old_key }]))
    })
    .await
}

pub(super) async fn store_copy(
    store: &dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    scope: CustodyScope,
    manifest: &BlobManifest,
    bytes: &[u8],
) -> Result<()> {
    let (stored, seal, seal_input_hash) = if scope == CustodyScope::Public {
        (bytes.to_vec(), None, None)
    } else {
        let sealer =
            sealer.ok_or_else(|| Error::new("Scoped private or group writes require a sealer"))?;
        let mut framed = seal_context(scope, manifest.privacy).into_bytes();
        framed.extend_from_slice(bytes);
        let hash = Hash::of(&framed);
        let (stored, marker) = sealer.seal(&hash, &framed)?;
        (stored, Some(marker), Some(hash))
    };
    let copy = PhysicalCopy {
        scope,
        privacy: manifest.privacy,
        content_hash: manifest.content_hash,
        stored_hash: Hash::of(&stored),
        stored_bytes: stored.len() as u64,
        seal,
        seal_input_hash,
    };
    for key in store.list(&content_prefix(scope, manifest)).await? {
        if let Some(raw) = store.get(&key).await? {
            let (prior, body) = PhysicalCopy::decode(&key, &raw)?;
            if prior.seal == copy.seal {
                prior.open(manifest, sealer, body)?;
                return Ok(());
            }
        }
    }
    copy.open(manifest, sealer, &stored)?;
    // Both the slot and the contents are immutable. A competing write with a
    // different randomized ciphertext gets a different key, even on a store
    // without transactions. A partial write cannot change another copy.
    store.put(&copy.key(), &copy.encode(&stored)?).await?;
    Ok(())
}

pub(super) async fn read_local_copy(
    store: &dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    manifest: &BlobManifest,
) -> Result<(String, PhysicalCopy, Vec<u8>)> {
    let scope = manifest
        .custody_scope()?
        .ok_or_else(|| Error::new("Not a scoped manifest"))?;
    if scope != CustodyScope::Public && sealer.is_none() {
        return Err(Error::new(
            "Scoped copy is sealed; its epoch key is required",
        ));
    }
    let mut last_error = None;
    for key in store.list(&content_prefix(scope, manifest)).await? {
        if let Some(raw) = store.get(&key).await? {
            let result = PhysicalCopy::decode(&key, &raw).and_then(|(copy, stored)| {
                let bytes = copy.open(manifest, sealer, stored)?;
                Ok((key, copy, bytes))
            });
            match result {
                Ok(copy) => return Ok(copy),
                Err(error) => last_error = Some(error),
            }
        }
    }
    Err(last_error
        .unwrap_or_else(|| Error::new(format!("No verified local copy for {}", manifest.id))))
}

pub(crate) async fn resolve_scoped(
    store: &mut dyn Store,
    fetcher: &mut dyn BlobFetcher,
    sealer: Option<&dyn PayloadSealer>,
    manifest: &BlobManifest,
) -> Result<Vec<u8>> {
    let scope = manifest
        .custody_scope()?
        .ok_or_else(|| Error::new("Not a scoped manifest"))?;
    let mut last_error = match read_local_copy(store, sealer, manifest).await {
        Ok((_, _, bytes)) => return Ok(bytes),
        Err(error) => error,
    };
    // A protected receiver must authorize, decrypt/re-encrypt and import into
    // its owning store. An unscoped fetcher is not that custody boundary.
    if scope != CustodyScope::Public {
        return Err(last_error);
    }
    for source in scoped_locators(store, manifest).await? {
        let candidate = match &source {
            BlobSource::Embedded { bytes, .. } => Some(bytes.clone()),
            BlobSource::Local { key } => store.get(key).await?,
            _ => match fetcher.fetch(&source).await {
                Ok(bytes) => bytes,
                Err(error) => {
                    last_error = error;
                    continue;
                }
            },
        };
        if let Some(bytes) = candidate {
            match manifest.verify_content(&bytes) {
                Ok(()) => {
                    store_copy(store, None, scope, manifest, &bytes).await?;
                    return Ok(bytes);
                }
                Err(error) => last_error = error,
            }
        }
    }
    Err(last_error)
}
