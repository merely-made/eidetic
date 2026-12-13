// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Layer 2 — typed metadata about blobs.
//!
//! A [`BlobManifest`] describes a blob without reading it. It carries content
//! hash, size, schema reference, source list, timestamps, and the three-axis
//! classification (privacy / provenance / trust). Manifests are themselves
//! serialized (as JSON) to the Layer 1 [`Store`](crate::Store) under a known
//! prefix; the blob layer doesn't know they're manifests.
//!
//! ## Sources and the [`BlobFetcher`] split
//!
//! A manifest carries a *list* of sources where its blob can be obtained.
//! [`resolve_blob`] walks them in order:
//!
//! - [`BlobSource::Embedded`] — bytes are inline; return them directly.
//! - [`BlobSource::Local`] — bytes live in the [`Store`](crate::Store);
//!   `resolve_blob` loads them.
//! - Anything else (`Iroh`, `Https`, `LocalFile`, `LocalOnlyRef`) — eidetic
//!   delegates to a [`BlobFetcher`]. Concrete fetchers (an iroh-blobs
//!   fetcher, an HTTP fetcher) live in companion crates so eidetic stays
//!   wasm-friendly and dependency-light.
//!
//! Hash verification (BLAKE3) runs on every successful fetch before the
//! bytes are returned or cached.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::schema::{
    Hash, ManifestId, PrivacyClass, ProvenanceRecord, SchemaRef, Timestamp, TrustEnvelope,
};
use crate::{Error, Result, Store};

const SCOPED_MANIFEST_PREFIX: &str = "manifest/v2/";

pub(crate) fn scoped_store_key(id: ManifestId) -> String {
    format!("{SCOPED_MANIFEST_PREFIX}{}", id.0.to_hex())
}

fn manifest_store_key(manifest: &BlobManifest) -> String {
    match manifest.manifest_version {
        BlobManifest::SCOPED_VERSION => scoped_store_key(manifest.id),
        _ => manifest.id.store_key(),
    }
}

/// Where a blob can be obtained. The variant carries semantic meaning beyond
/// routing: [`BlobSource::LocalOnlyRef`] literally cannot leave the host
/// (safety rail for slicing — see `to_transferable`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlobSource {
    /// Bytes embedded directly in the manifest (small metadata blobs only).
    Embedded { bytes: Vec<u8>, media_type: String },
    /// Cached locally in the [`Store`](crate::Store) under this key.
    Local { key: String },
    /// Fetchable via an iroh blob ticket. iroh verifies BLAKE3 natively.
    Iroh { ticket: String },
    /// Fetchable via HTTPS (e.g. HuggingFace Hub).
    Https { url: String },
    /// User-provided file path on the host (not wasm-portable).
    LocalFile { path: String },
    /// Local-only reference; never serialized for transfer.
    LocalOnlyRef { local_ref: String },
}

impl BlobSource {
    /// True if this source is safe to include in a manifest serialized for
    /// transfer to another host. `LocalOnlyRef` is the only variant that
    /// returns false.
    pub fn is_transferable(&self) -> bool {
        !matches!(self, BlobSource::LocalOnlyRef { .. })
    }
}

/// Layer 2 typed metadata describing a blob in the [`Store`](crate::Store).
///
/// The manifest is serialized as JSON for inspectability and forward-compat
/// (per the design pass §11 resolutions). The [`manifest_version`] field
/// gates lazy migrations on read.
///
/// [`manifest_version`]: BlobManifest::manifest_version
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobManifest {
    /// Stable identifier. V1 uses the content digest; v2 binds the content,
    /// schema and custody policy.
    pub id: ManifestId,
    /// Schema reference — content-addressed pointer to a schema codicil.
    pub schema: SchemaRef,
    /// BLAKE3 hash of the blob bytes (matches `id.0` for `Local` /
    /// `Embedded` sources; held separately so out-of-band sources can
    /// declare integrity independent of the manifest id).
    pub content_hash: Hash,
    pub byte_size: u64,
    pub created_at: Timestamp,
    #[serde(default)]
    pub last_accessed: Option<Timestamp>,
    /// Sources tried in order by [`resolve_blob`].
    pub sources: Vec<BlobSource>,
    /// Privacy axis — who is allowed to see this.
    pub privacy: PrivacyClass,
    /// Provenance axis — where this came from.
    pub provenance: ProvenanceRecord,
    /// Trust axis — how confident the local node is.
    pub trust: TrustEnvelope,
    /// Free-form metadata interpreted per-schema.
    #[serde(default)]
    pub schema_metadata: serde_json::Value,
    /// Forward-compatibility version. New fields added in later versions
    /// default-on-read; semantic changes bump this and run migrations.
    #[serde(default = "BlobManifest::default_version")]
    pub manifest_version: u32,
}

impl BlobManifest {
    pub const LEGACY_VERSION: u32 = 1;
    pub const SCOPED_VERSION: u32 = 2;
    /// Version used by the legacy unscoped constructor. Use `SCOPED_VERSION`
    /// for explicit custody manifests.
    pub const CURRENT_VERSION: u32 = Self::LEGACY_VERSION;

    fn default_version() -> u32 {
        Self::LEGACY_VERSION
    }

    /// Check the logical address before trusting metadata or locating bytes.
    pub fn verify_identity(&self) -> Result<()> {
        let expected = match self.manifest_version {
            Self::LEGACY_VERSION => ManifestId::from_hash(self.content_hash),
            Self::SCOPED_VERSION => crate::custody::scoped_manifest_id(
                self.custody_scope()?
                    .ok_or_else(|| Error::new("Manifest custody scope missing"))?,
                self.schema,
                self.privacy,
                self.content_hash,
            )?,
            version => {
                return Err(Error::new(format!(
                    "Unsupported manifest version {version}"
                )));
            },
        };
        if expected != self.id {
            return Err(Error::new(format!(
                "manifest identity mismatch at {}",
                self.id
            )));
        }
        Ok(())
    }

    /// Verify exact plaintext independently of the manifest's identity.
    pub fn verify_content(&self, bytes: &[u8]) -> Result<()> {
        if Hash::digest(self.content_hash.func(), bytes) != self.content_hash
            || bytes.len() as u64 != self.byte_size
        {
            return Err(Error::new(format!(
                "content hash mismatch or size mismatch for {}",
                self.id
            )));
        }
        Ok(())
    }

    /// True if every source in this manifest is safe to transfer (no
    /// `LocalOnlyRef`).
    pub fn is_transferable(&self) -> bool {
        (self.manifest_version == Self::LEGACY_VERSION
            || (self.manifest_version == Self::SCOPED_VERSION
                && self.custody_scope().ok().flatten()
                    == Some(crate::custody::CustodyScope::Public)))
            && self.sources.iter().all(BlobSource::is_transferable)
    }

    /// Return a clone of the manifest with all `LocalOnlyRef` sources
    /// stripped. Errors if no transferable sources remain (you'd be
    /// shipping a manifest no recipient could resolve).
    pub fn to_transferable(&self) -> Result<Self> {
        self.verify_identity()?;
        if self.manifest_version == Self::SCOPED_VERSION
            && self.custody_scope()? != Some(crate::custody::CustodyScope::Public)
        {
            return Err(Error::new(
                "Scoped private or group manifests need authorized replication",
            ));
        }
        let sources: Vec<_> = self
            .sources
            .iter()
            .filter(|source| source.is_transferable())
            .cloned()
            .collect();
        if sources.is_empty() {
            return Err(Error::new(
                "manifest has no transferable sources after stripping LocalOnlyRef",
            ));
        }
        Ok(Self {
            sources,
            ..self.clone()
        })
    }
}

/// Plug-in fetcher for non-local blob sources.
///
/// Eidetic itself only knows how to load `Local` blobs from the Store and
/// return `Embedded` bytes inline. Anything else (`Iroh`, `Https`, `LocalFile`)
/// is delegated to a `BlobFetcher` provided by the host wiring. The
/// Fetch's `https-blobs` and `iroh-blobs` features implement it for those sources.
///
/// Return semantics:
/// - `Ok(Some(bytes))` — fetched successfully. Caller hash-verifies.
/// - `Ok(None)` — this fetcher does not handle the given source kind;
///   [`resolve_blob`] tries the next source.
/// - `Err(_)` — fetch attempted but failed.
#[async_trait(?Send)]
pub trait BlobFetcher {
    async fn fetch(&mut self, source: &BlobSource) -> Result<Option<Vec<u8>>>;
}

/// A fetcher that handles no remote sources. Useful for tests and for hosts
/// that only need local resolution. Always returns `Ok(None)`.
pub struct NoFetcher;

#[async_trait(?Send)]
impl BlobFetcher for NoFetcher {
    async fn fetch(&mut self, _source: &BlobSource) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

/// Enumerate every manifest in the Store, optionally filtering by
/// schema reference.
///
/// Walks the legacy and scoped key prefixes, loads
/// each manifest, and (if `schema_filter` is `Some`) keeps only those
/// whose `schema` matches. Errors if the backing Store doesn't support
/// enumeration.
pub async fn list_manifests(
    store: &mut dyn Store,
    schema_filter: Option<SchemaRef>,
) -> Result<Vec<BlobManifest>> {
    let mut keys = store.list("manifest:").await?;
    keys.extend(store.list(SCOPED_MANIFEST_PREFIX).await?);
    let mut out = Vec::with_capacity(keys.len());
    for key in keys {
        let bytes = match store.get(&key).await? {
            Some(b) => b,
            None => continue, // race: key disappeared between enumeration and load
        };
        let manifest: BlobManifest = match serde_json::from_slice(&bytes) {
            Ok(m) => m,
            // Tolerate non-manifest entries that happen to share the
            // prefix — surface as a load problem only for the specific
            // key, not as a list-wide error.
            Err(_) => continue,
        };
        if manifest_store_key(&manifest) != key {
            return Err(Error::new(format!(
                "Manifest stored under the wrong key: {key}"
            )));
        }
        manifest.verify_identity()?;
        if let Some(filter) = schema_filter {
            if manifest.schema != filter {
                continue;
            }
        }
        out.push(manifest);
    }
    Ok(out)
}

/// Save a manifest under the version-appropriate address. V1 uses the
/// historical `manifest:<id>` slot; v2 uses a portable slash namespace.
pub async fn save_manifest(store: &mut dyn Store, manifest: &BlobManifest) -> Result<()> {
    manifest.verify_identity()?;
    let logical;
    let record = if manifest.manifest_version == BlobManifest::SCOPED_VERSION {
        if crate::seal::seal_marker(manifest)?.is_some() {
            return Err(Error::new(
                "Scoped seal metadata belongs to a physical copy",
            ));
        }
        logical = BlobManifest {
            sources: Vec::new(),
            ..manifest.clone()
        };
        let prior = load_manifest(store, manifest.id).await?;
        if prior.as_ref().is_some_and(|record| record != &logical) {
            return Err(Error::new(
                "Scoped manifest is immutable; write a separate act or copy",
            ));
        }
        crate::custody::store_scoped_locators(store, manifest).await?;
        if prior.is_some() {
            return Ok(());
        }
        &logical
    } else {
        manifest
    };
    let bytes =
        serde_json::to_vec(record).map_err(|e| Error::new(format!("manifest serialize: {e}")))?;
    store.put(&manifest_store_key(manifest), &bytes).await?;
    Ok(())
}

/// Delete a manifest by id, returning whether one was present.
///
/// Deletes only the manifest record. The blob bytes deliberately
/// stay: a blob may be referenced by multiple manifests, so blob reclamation
/// is an explicit GC pass over manifest reachability (design pass §8), never
/// a side effect of dropping one manifest.
pub async fn delete_manifest(store: &mut dyn Store, id: ManifestId) -> Result<bool> {
    for key in [scoped_store_key(id), id.store_key()] {
        if store.accepts_key(&key) && store.get(&key).await?.is_some() {
            store.delete(&key).await?;
            return Ok(true);
        }
    }
    Ok(false)
}

/// Load a manifest by id. Returns `Ok(None)` if no manifest is stored under
/// that id.
///
/// A version the reader cannot verify is not usable, even if the record
/// happens to deserialize.
pub async fn load_manifest(store: &mut dyn Store, id: ManifestId) -> Result<Option<BlobManifest>> {
    for key in [scoped_store_key(id), id.store_key()] {
        if store.accepts_key(&key)
            && let Some(bytes) = store.get(&key).await?
        {
            let manifest: BlobManifest = serde_json::from_slice(&bytes)
                .map_err(|e| Error::new(format!("manifest deserialize: {e}")))?;
            manifest.verify_identity()?;
            if manifest.id != id || manifest_store_key(&manifest) != key {
                return Err(Error::new(format!("manifest identity mismatch at {id}")));
            }
            return Ok(Some(manifest));
        }
    }
    Ok(None)
}

/// Resolve a manifest into the actual blob bytes, trying sources in order.
///
/// Hash-verifies every successful fetch against `manifest.content_hash`. On
/// hash mismatch the bytes are rejected and resolution moves to the next
/// source.
///
/// On a successful non-Local fetch, the bytes are cached locally under
/// `"blob:<hash>"` and a `BlobSource::Local` entry is implicitly satisfied
/// for next time (callers may want to update the manifest's source list to
/// record this — that's not done automatically here, since we don't own the
/// manifest's mutability story).
pub async fn resolve_blob(
    store: &mut dyn Store,
    fetcher: &mut dyn BlobFetcher,
    manifest: &BlobManifest,
) -> Result<Vec<u8>> {
    manifest.verify_identity()?;
    if manifest.manifest_version == BlobManifest::SCOPED_VERSION {
        return crate::custody::resolve_scoped(store, fetcher, None, manifest).await;
    }
    // A sealed-at-rest blob cannot be resolved through the cleartext path: its
    // stored bytes are ciphertext and would fail the content-hash check with a
    // confusing mismatch. Fail loudly and point at the sealer-aware resolver.
    if crate::seal::seal_marker(manifest)?.is_some() {
        return Err(Error::new(
            "manifest blob is sealed at rest; use seal::resolve_sealed_blob with a PayloadSealer",
        ));
    }
    let mut last_error: Option<Error> = None;
    for source in &manifest.sources {
        let candidate = match source {
            BlobSource::Embedded { bytes, .. } => Some(bytes.clone()),
            BlobSource::Local { key } => store.get(key).await?,
            _ => match fetcher.fetch(source).await {
                Ok(value) => value,
                Err(error) => {
                    last_error = Some(error);
                    continue;
                },
            },
        };

        let Some(bytes) = candidate else {
            continue;
        };

        if let Err(error) = manifest.verify_content(&bytes) {
            last_error = Some(Error::new(format!(
                "source {}: {error}",
                source_kind(source),
            )));
            continue;
        }

        // Cache non-local fetched bytes for next time.
        if !matches!(
            source,
            BlobSource::Local { .. } | BlobSource::Embedded { .. }
        ) {
            let cache_key = blob_cache_key(&manifest.content_hash);
            // V1 has only one slot per content digest. Never replace an
            // existing slot, which could be a protected physical copy.
            if store.get(&cache_key).await?.is_none() {
                store.put(&cache_key, &bytes).await?;
            }
        }

        return Ok(bytes);
    }

    Err(last_error.unwrap_or_else(|| {
        Error::new(format!(
            "no source could resolve blob for manifest {}",
            manifest.id
        ))
    }))
}

/// Store key under which a freshly-fetched blob is cached locally.
fn blob_cache_key(hash: &Hash) -> String {
    format!("blob:{}", hash.to_hex())
}

fn source_kind(source: &BlobSource) -> &'static str {
    match source {
        BlobSource::Embedded { .. } => "Embedded",
        BlobSource::Local { .. } => "Local",
        BlobSource::Iroh { .. } => "Iroh",
        BlobSource::Https { .. } => "Https",
        BlobSource::LocalFile { .. } => "LocalFile",
        BlobSource::LocalOnlyRef { .. } => "LocalOnlyRef",
    }
}

#[cfg(test)]
mod tests;
