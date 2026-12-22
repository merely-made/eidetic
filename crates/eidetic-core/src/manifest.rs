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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlobSource {
    Embedded { bytes: Vec<u8>, media_type: String },
    Local { key: String },
    Iroh { ticket: String },
    Https { url: String },
    LocalFile { path: String },
    LocalOnlyRef { local_ref: String },
}

impl BlobSource {
    pub fn is_transferable(&self) -> bool {
        !matches!(self, BlobSource::LocalOnlyRef { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlobManifest {
    pub id: ManifestId,
    pub schema: SchemaRef,
    pub content_hash: Hash,
    pub byte_size: u64,
    pub created_at: Timestamp,
    #[serde(default)]
    pub last_accessed: Option<Timestamp>,
    pub sources: Vec<BlobSource>,
    pub privacy: PrivacyClass,
    pub provenance: ProvenanceRecord,
    pub trust: TrustEnvelope,
    #[serde(default)]
    pub schema_metadata: serde_json::Value,
    #[serde(default = "BlobManifest::default_version")]
    pub manifest_version: u32,
}

impl BlobManifest {
    pub const LEGACY_VERSION: u32 = 1;
    pub const SCOPED_VERSION: u32 = 2;
    pub const CURRENT_VERSION: u32 = Self::LEGACY_VERSION;

    fn default_version() -> u32 {
        Self::LEGACY_VERSION
    }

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
            }
        };
        if expected != self.id {
            return Err(Error::new(format!(
                "manifest identity mismatch at {}",
                self.id
            )));
        }
        Ok(())
    }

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

    pub fn is_transferable(&self) -> bool {
        (self.manifest_version == Self::LEGACY_VERSION
            || (self.manifest_version == Self::SCOPED_VERSION
                && self.custody_scope().ok().flatten()
                    == Some(crate::custody::CustodyScope::Public)))
            && self.sources.iter().all(BlobSource::is_transferable)
    }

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

#[async_trait(?Send)]
pub trait BlobFetcher {
    async fn fetch(&mut self, source: &BlobSource) -> Result<Option<Vec<u8>>>;
}

pub struct NoFetcher;

#[async_trait(?Send)]
impl BlobFetcher for NoFetcher {
    async fn fetch(&mut self, _source: &BlobSource) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

pub async fn list_manifests(
    store: &mut dyn Store,
    schema_filter: Option<SchemaRef>,
) -> Result<Vec<BlobManifest>> {
    let mut keys = store.list("manifest:").await?;
    keys.extend(store.list(SCOPED_MANIFEST_PREFIX).await?);
    let mut out = Vec::with_capacity(keys.len());
    let values = store.get_many(&keys).await?;
    for (key, bytes) in keys.into_iter().zip(values) {
        let Some(bytes) = bytes else {
            continue;
        };
        let manifest: BlobManifest = match serde_json::from_slice(&bytes) {
            Ok(m) => m,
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

pub async fn delete_manifest(store: &mut dyn Store, id: ManifestId) -> Result<bool> {
    for key in [scoped_store_key(id), id.store_key()] {
        if store.accepts_key(&key) && store.get(&key).await?.is_some() {
            store.delete(&key).await?;
            return Ok(true);
        }
    }
    Ok(false)
}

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

pub async fn resolve_blob(
    store: &mut dyn Store,
    fetcher: &mut dyn BlobFetcher,
    manifest: &BlobManifest,
) -> Result<Vec<u8>> {
    manifest.verify_identity()?;
    if manifest.manifest_version == BlobManifest::SCOPED_VERSION {
        return crate::custody::resolve_scoped(store, fetcher, None, manifest).await;
    }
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
                }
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

        if !matches!(
            source,
            BlobSource::Local { .. } | BlobSource::Embedded { .. }
        ) {
            let cache_key = blob_cache_key(&manifest.content_hash);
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
