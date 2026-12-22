use crate::manifest::{
    BlobFetcher, BlobManifest, BlobSource, NoFetcher, list_manifests, load_manifest, save_manifest,
};
use crate::schema::{
    Hash, ManifestId, PrivacyClass, ProvenanceRecord, SchemaRef, Timestamp, TrustEnvelope,
};
use crate::seal::{
    PayloadSealer, is_private_lane, open_local_blob, resolve_sealed_blob, seal_marker,
    seal_payload_for_store,
};
use crate::{Error, Result, Store};

#[allow(clippy::too_many_arguments)]
pub async fn save_payload_sealed(
    store: &mut dyn Store,
    sealer: Option<&dyn PayloadSealer>,
    schema: SchemaRef,
    bytes: &[u8],
    additional_sources: Vec<BlobSource>,
    privacy: PrivacyClass,
    provenance: ProvenanceRecord,
    trust: TrustEnvelope,
    created_at: Timestamp,
) -> Result<ManifestId> {
    let hash = Hash::of(bytes);
    let id = ManifestId::from_hash(hash);
    let local_key = format!("blob:{}", hash.to_hex());

    if let Some(existing) = load_manifest(store, id).await? {
        if existing.schema != schema
            || existing.privacy != privacy
            || seal_marker(&existing)?.is_some() != (sealer.is_some() && is_private_lane(privacy))
        {
            return Err(Error::new(
                "Legacy manifest role or seal conflicts; use explicit scoped custody",
            ));
        }
        if resolve_sealed_blob(store, &mut NoFetcher, sealer, &existing).await? != bytes {
            return Err(Error::new("Legacy manifest payload conflicts"));
        }
        return Ok(id);
    }
    if let Some(existing) = store.get(&local_key).await?
        && (sealer.is_some() && is_private_lane(privacy) || existing != bytes)
    {
        return Err(Error::new("Legacy body exists without compatible manifest"));
    }

    let mut sources = Vec::with_capacity(1 + additional_sources.len());
    sources.push(BlobSource::Local {
        key: local_key.clone(),
    });
    sources.extend(additional_sources);

    let mut manifest = BlobManifest {
        id,
        schema,
        content_hash: hash,
        byte_size: bytes.len() as u64,
        created_at,
        last_accessed: None,
        sources,
        privacy,
        provenance,
        trust,
        schema_metadata: serde_json::Value::Null,
        manifest_version: BlobManifest::CURRENT_VERSION,
    };

    let stored = seal_payload_for_store(sealer, &mut manifest, bytes)?;
    store.put(&local_key, &stored).await?;
    save_manifest(store, &manifest).await?;
    Ok(id)
}

pub async fn list_payloads(store: &mut dyn Store, schema: SchemaRef) -> Result<Vec<BlobManifest>> {
    list_manifests(store, Some(schema)).await
}

pub async fn load_payload_sealed(
    store: &mut dyn Store,
    fetcher: &mut dyn BlobFetcher,
    sealer: Option<&dyn PayloadSealer>,
    schema: SchemaRef,
    id: ManifestId,
) -> Result<Option<Vec<u8>>> {
    let Some(manifest) = load_manifest(store, id).await? else {
        return Ok(None);
    };

    if manifest.schema != schema {
        return Err(Error::new(format!(
            "schema mismatch loading manifest {}: declared {}, requested {}",
            id, manifest.schema, schema
        )));
    }

    resolve_sealed_blob(store, fetcher, sealer, &manifest)
        .await
        .map(Some)
}

const PAYLOADS_PER_READ: usize = 512;

fn first_local_key(manifest: &BlobManifest) -> Option<&String> {
    if manifest.manifest_version == BlobManifest::SCOPED_VERSION {
        return None;
    }
    match manifest.sources.first() {
        Some(BlobSource::Local { key }) => Some(key),
        _ => None,
    }
}

pub async fn load_payloads_sealed(
    store: &mut dyn Store,
    fetcher: &mut dyn BlobFetcher,
    sealer: Option<&dyn PayloadSealer>,
    schema: SchemaRef,
) -> Result<Vec<(BlobManifest, Vec<u8>)>> {
    let manifests = list_payloads(store, schema).await?;
    let mut payloads = Vec::with_capacity(manifests.len());
    let mut manifests = manifests.into_iter().peekable();
    while manifests.peek().is_some() {
        let batch: Vec<_> = manifests.by_ref().take(PAYLOADS_PER_READ).collect();
        let keys: Vec<_> = batch.iter().filter_map(first_local_key).cloned().collect();
        let mut stored = store.get_many(&keys).await?.into_iter();
        for manifest in batch {
            let local = first_local_key(&manifest)
                .and_then(|_| stored.next().flatten())
                .and_then(|bytes| open_local_blob(sealer, &manifest, bytes));
            let bytes = match local {
                Some(bytes) => bytes,
                None => resolve_sealed_blob(store, fetcher, sealer, &manifest).await?,
            };
            payloads.push((manifest, bytes));
        }
    }
    Ok(payloads)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::NoFetcher;
    use crate::schema::{ModerationState, ProvenanceOrigin, TrustLevel};
    use crate::{TypedPayload, list_typed, load_typed, save_typed_sealed};
    use muniment::{Backend, MemoryBackend};
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct Note {
        text: String,
    }

    impl TypedPayload for Note {
        fn schema_ref() -> SchemaRef {
            schema(b"schema:test-note/v1")
        }
    }

    fn schema(id: &[u8]) -> SchemaRef {
        SchemaRef::from_id(ManifestId::of_blob(id))
    }

    fn provenance() -> ProvenanceRecord {
        ProvenanceRecord {
            origin: ProvenanceOrigin::Generated,
            upstream: Vec::new(),
            tooling: Some("eidetic-test/0.0.1".into()),
            generated_at: Timestamp(1_700_000_000_000),
        }
    }

    fn trust() -> TrustEnvelope {
        TrustEnvelope {
            level: TrustLevel::SelfAsserted,
            signatures: Vec::new(),
            moderation_state: ModerationState::Unreviewed,
        }
    }

    async fn save(store: &mut MemoryBackend, schema: SchemaRef, bytes: &[u8]) -> ManifestId {
        save_payload_sealed(
            store,
            None,
            schema,
            bytes,
            Vec::new(),
            PrivacyClass::LocalOnly,
            provenance(),
            trust(),
            Timestamp(7),
        )
        .await
        .unwrap()
    }

    async fn contents(store: &MemoryBackend) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        for key in store.list("").await.unwrap() {
            out.push((key.clone(), store.get(&key).await.unwrap().unwrap()));
        }
        out.sort();
        out
    }

    #[test]
    fn the_runtime_form_stores_exactly_what_the_typed_form_stores() {
        pollster::block_on(async {
            let note = Note {
                text: "runtime".into(),
            };
            let mut typed = MemoryBackend::default();
            let typed_id = save_typed_sealed(
                &mut typed,
                None,
                &note,
                Vec::new(),
                PrivacyClass::LocalOnly,
                provenance(),
                trust(),
                Timestamp(7),
            )
            .await
            .unwrap();
            let bytes = note.serialize_to_bytes().unwrap();
            let mut runtime = MemoryBackend::default();
            let runtime_id = save(&mut runtime, Note::schema_ref(), &bytes).await;
            assert_eq!(runtime_id, typed_id);
            assert_eq!(contents(&runtime).await, contents(&typed).await);
            let mut fetcher = NoFetcher;
            let read: Note = load_typed(&mut runtime, &mut fetcher, runtime_id)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(read, note);
            assert_eq!(
                load_payload_sealed(&mut typed, &mut fetcher, None, Note::schema_ref(), typed_id)
                    .await
                    .unwrap(),
                Some(bytes.clone())
            );
            let mut other = MemoryBackend::default();
            save(&mut other, schema(b"schema:test-other/v1"), &bytes).await;
            assert_ne!(contents(&other).await, contents(&typed).await);
        });
    }

    #[test]
    fn a_runtime_load_refuses_another_schema_and_lists_only_its_own() {
        pollster::block_on(async {
            let mut store = MemoryBackend::default();
            let (a, b) = (schema(b"schema:test-a/v1"), schema(b"schema:test-b/v1"));
            let id = save(&mut store, a.clone(), b"payload a").await;
            let other = save(&mut store, b.clone(), b"payload b").await;
            let mut fetcher = NoFetcher;
            assert_eq!(
                load_payload_sealed(&mut store, &mut fetcher, None, a.clone(), id)
                    .await
                    .unwrap(),
                Some(b"payload a".to_vec())
            );
            let refused = load_payload_sealed(&mut store, &mut fetcher, None, b.clone(), id)
                .await
                .unwrap_err();
            assert!(refused.to_string().contains("schema mismatch"), "{refused}");
            let missing = ManifestId::of_blob(b"never saved");
            assert_eq!(
                load_payload_sealed(&mut store, &mut fetcher, None, a.clone(), missing)
                    .await
                    .unwrap(),
                None
            );
            let listed: Vec<ManifestId> = list_payloads(&mut store, a.clone())
                .await
                .unwrap()
                .into_iter()
                .map(|manifest| manifest.id)
                .collect();
            assert_eq!(listed, [id]);
            assert_eq!(list_payloads(&mut store, b).await.unwrap().len(), 1);
            assert!(list_typed::<Note>(&mut store).await.unwrap().is_empty());
            assert_ne!(id, other);
        });
    }

    #[test]
    fn loading_every_payload_matches_loading_each_and_refuses_a_damaged_one() {
        pollster::block_on(async {
            let mut store = MemoryBackend::default();
            let wanted = schema(b"schema:test-many/v1");
            for n in 0..PAYLOADS_PER_READ + 3 {
                let bytes = format!("payload {n}");
                save(&mut store, wanted, bytes.as_bytes()).await;
            }
            save(&mut store, schema(b"schema:test-else/v1"), b"elsewhere").await;
            let mut fetcher = NoFetcher;
            let all = load_payloads_sealed(&mut store, &mut fetcher, None, wanted)
                .await
                .unwrap();
            assert_eq!(all.len(), PAYLOADS_PER_READ + 3);
            for (manifest, bytes) in &all {
                assert_eq!(
                    load_payload_sealed(&mut store, &mut fetcher, None, wanted, manifest.id)
                        .await
                        .unwrap()
                        .as_ref(),
                    Some(bytes)
                );
            }
            let damaged = first_local_key(&all[1].0).unwrap().clone();
            store.put(&damaged, b"damaged").await.unwrap();
            assert!(
                load_payloads_sealed(&mut store, &mut fetcher, None, wanted)
                    .await
                    .is_err()
            );
        });
    }
}
