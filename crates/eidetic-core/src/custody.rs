// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Immutable logical manifests and independently replaceable physical copies.
//!
//! A caller supplies the owning namespace and its current epoch sealer. It
//! authorizes requests before using this trusted storage layer. Access grants,
//! acquisition provenance, and retention events belong to their owning logs.

mod copies;
pub mod holds;

pub use copies::{PhysicalCopy, physical_copies, retire_rotated_copy};
pub(crate) use copies::{resolve_scoped, store_scoped_locators};

use crate::{
    BlobManifest, Error, Hash, ManifestId, ModerationState, PayloadSealer, PrivacyClass,
    ProvenanceOrigin, ProvenanceRecord, Result, SchemaRef, Store, Timestamp, TrustEnvelope,
    TrustLevel,
};
use serde::{Deserialize, Serialize};

const SCOPE_KEY: &str = "_eidetic_custody";

/// Stable trust boundary. Epochs, user devices, and store paths are not scopes.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CustodyScope {
    Persona([u8; 32]),
    Moot([u8; 32]),
    Public,
}

impl CustodyScope {
    pub fn admits(self, privacy: PrivacyClass) -> bool {
        matches!(
            (self, privacy),
            (
                Self::Persona(_),
                PrivacyClass::LocalOnly | PrivacyClass::TrustedPeersOnly
            ) | (Self::Moot(_), PrivacyClass::MootScoped)
                | (Self::Public, PrivacyClass::PublicPortable)
        )
    }

    fn key(self) -> String {
        match self {
            Self::Persona(id) => format!("persona/{}", hex(&id)),
            Self::Moot(id) => format!("moot/{}", hex(&id)),
            Self::Public => "public".to_string(),
        }
    }
}

fn privacy_tag(privacy: PrivacyClass) -> &'static str {
    match privacy {
        PrivacyClass::LocalOnly => "local-only",
        PrivacyClass::TrustedPeersOnly => "trusted-peers-only",
        PrivacyClass::MootScoped => "moot-scoped",
        PrivacyClass::PublicPortable => "public-portable",
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").expect("writing to a string cannot fail");
    }
    out
}

fn hash_slot(hash: Hash) -> String {
    format!("{}-{}", hash.func().name(), hash.to_hex())
}

/// V2 address: BLAKE3 over the canonical-CBOR array
/// `["eidetic.manifest", 2, content multihash, schema multihash, privacy, scope]`.
/// The digests use the `Hash` text form (`algorithm:hex`); scope uses
/// `persona/<hex>`, `moot/<hex>`, or `public`.
pub fn scoped_manifest_id(
    scope: CustodyScope,
    schema: SchemaRef,
    privacy: PrivacyClass,
    content_hash: Hash,
) -> Result<ManifestId> {
    if !scope.admits(privacy) {
        return Err(Error::new(
            "Manifest custody scope does not admit its privacy class",
        ));
    }
    let payload = crate::pack::to_canonical(&(
        "eidetic.manifest",
        BlobManifest::SCOPED_VERSION,
        content_hash,
        schema,
        privacy_tag(privacy),
        scope.key(),
    ))
    .map_err(|error| Error::new(format!("Encode manifest identity: {error}")))?;
    Ok(ManifestId::from_hash(Hash::of(&payload)))
}

impl BlobManifest {
    /// The explicitly declared v2 scope. V1 had no stable scope field.
    pub fn custody_scope(&self) -> Result<Option<CustodyScope>> {
        if self.manifest_version != Self::SCOPED_VERSION {
            return Ok(None);
        }
        let scope = self
            .schema_metadata
            .get(SCOPE_KEY)
            .ok_or_else(|| Error::new("Manifest custody scope missing"))?;
        serde_json::from_value(scope.clone())
            .map(Some)
            .map_err(|error| Error::new(format!("Invalid manifest custody scope: {error}")))
    }
}

/// Save a scoped v2 payload. The same content and privacy in the same scope
/// can share one physical copy across schemas; different scopes cannot.
/// New private and group-scoped writes require the owner-selected epoch sealer.
/// For a weaker disclosure use a distinct outgoing store and an explicitly
/// selected scope; this call never edits the original manifest or acts.
pub async fn save_scoped_payload(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    scope: CustodyScope,
    schema: SchemaRef,
    bytes: &[u8],
    privacy: PrivacyClass,
) -> Result<ManifestId> {
    let content_hash = Hash::of(bytes);
    let id = scoped_manifest_id(scope, schema, privacy, content_hash)?;
    let manifest = BlobManifest {
        id,
        schema,
        content_hash,
        byte_size: bytes.len() as u64,
        created_at: Timestamp::ZERO,
        last_accessed: None,
        sources: Vec::new(),
        privacy,
        provenance: ProvenanceRecord {
            origin: ProvenanceOrigin::Generated,
            upstream: Vec::new(),
            tooling: None,
            generated_at: Timestamp::ZERO,
        },
        trust: TrustEnvelope {
            level: TrustLevel::SelfAsserted,
            signatures: Vec::new(),
            moderation_state: ModerationState::Unreviewed,
        },
        schema_metadata: serde_json::json!({ SCOPE_KEY: scope }),
        manifest_version: BlobManifest::SCOPED_VERSION,
    };
    let prior = crate::manifest::load_manifest(store, id).await?;
    if prior
        .as_ref()
        .is_some_and(|record| record.byte_size != manifest.byte_size)
    {
        return Err(Error::new(
            "Existing scoped manifest declares a different size",
        ));
    }
    copies::store_copy(store, sealer, scope, &manifest, bytes).await?;
    if prior.is_none() {
        crate::manifest::save_manifest(store, &manifest).await?;
    }
    Ok(id)
}

/// Seal-aware, custody-scoped counterpart of `save_typed_sealed`.
pub async fn save_scoped_typed<T: crate::TypedPayload>(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    scope: CustodyScope,
    value: &T,
    privacy: PrivacyClass,
) -> Result<ManifestId> {
    save_scoped_payload(
        store,
        sealer,
        scope,
        T::schema_ref(),
        &value.serialize_to_bytes()?,
        privacy,
    )
    .await
}

/// Move one authorized, complete v2 closure into another device's store.
/// The recipient seals with its own authorized current epoch. This is scoped
/// replication, not disclosure: changing scope requires rebuilding references
/// in the application-selected outgoing archive.
///
/// Only selected members are read or written. A lost acknowledgement can be
/// retried without changing logical addresses or granting any sibling root.
#[allow(clippy::too_many_arguments)]
pub async fn replicate_scoped_bundle(
    source: &mut dyn Store,
    source_sealer: Option<&dyn PayloadSealer>,
    recipient: &mut dyn Store,
    recipient_sealer: Option<&dyn PayloadSealer>,
    scope: CustodyScope,
    root: ManifestId,
    limits: crate::bundle::BundleLimits,
    authorize: &dyn Fn(&BlobManifest) -> Result<()>,
) -> Result<crate::bundle::BundleClosure> {
    let authorize = |manifest: &BlobManifest| {
        if manifest.custody_scope()? != Some(scope) {
            return Err(Error::new("Replication closure crosses custody scopes"));
        }
        authorize(manifest)
    };
    let closure = crate::bundle::verify_bundle_closure(
        source,
        &mut crate::NoFetcher,
        source_sealer,
        root,
        limits,
        &authorize,
    )
    .await?;
    // The root is published into the recipient's local namespace last.
    for member in closure.members.iter().rev() {
        copies::store_copy(
            recipient,
            recipient_sealer,
            scope,
            &member.manifest,
            &member.bytes,
        )
        .await?;
        crate::manifest::save_manifest(recipient, &member.manifest).await?;
    }
    crate::bundle::verify_bundle_closure(
        recipient,
        &mut crate::NoFetcher,
        recipient_sealer,
        root,
        limits,
        &authorize,
    )
    .await
}

#[cfg(test)]
mod tests;
