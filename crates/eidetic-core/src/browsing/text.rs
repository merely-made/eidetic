use std::collections::BTreeMap;

use muniment::{Backend, BlobStore, Hash, JsonSlots};
use serde::{Deserialize, Serialize};

use super::captures::{CaptureContent, ResourceCaptureStore};
use super::page::canonical_url;
use crate::Result;

const SLOT_PREFIX: &str = "page-text/";

fn slot_key(canonical: &str) -> String {
    format!("{SLOT_PREFIX}{}", Hash::of(canonical.as_bytes()).to_hex())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageTextRef {
    pub url: String,
    pub blob: String,
    pub stored_at_ms: u64,
}

pub struct PageTextStore<B> {
    blobs: BlobStore<B>,
    slots: JsonSlots<B>,
}

impl<B: Backend + Clone> PageTextStore<B> {
    pub fn new(backend: B) -> Self {
        Self {
            blobs: BlobStore::new(backend.clone()),
            slots: JsonSlots::new(backend),
        }
    }

    pub async fn put(&self, url: &str, text: &str, stored_at_ms: u64) -> Result<Hash> {
        let canonical = canonical_url(url);
        let hash = Hash::of(text.as_bytes());
        let key = slot_key(&canonical);
        let current: Option<PageTextRef> = self.slots.load(&key).await?;
        if current.is_some_and(|entry| entry.blob == hash.to_hex()) && self.blobs.has(&hash).await?
        {
            self.record_version(&canonical, text, stored_at_ms).await?;
            return Ok(hash);
        }
        self.blobs.put(text.as_bytes()).await?;
        self.record_version(&canonical, text, stored_at_ms).await?;
        self.slots
            .save(
                &key,
                &PageTextRef {
                    url: canonical,
                    blob: hash.to_hex(),
                    stored_at_ms,
                },
            )
            .await?;
        Ok(hash)
    }

    async fn record_version(&self, canonical: &str, text: &str, stored_at_ms: u64) -> Result<()> {
        ResourceCaptureStore::new(self.slots.backend())
            .record(
                canonical,
                crate::Hash::of(text.as_bytes()),
                CaptureContent::PageText,
                stored_at_ms,
            )
            .await?;
        Ok(())
    }

    pub async fn text_for(&self, url: &str) -> Result<Option<String>> {
        let Some(entry) = self.reference(url).await? else {
            return Ok(None);
        };
        self.text_of(&entry).await
    }

    pub async fn reference(&self, url: &str) -> Result<Option<PageTextRef>> {
        Ok(self.slots.load(&slot_key(&canonical_url(url))).await?)
    }

    pub async fn forget(&self, url: &str) -> Result<()> {
        self.slots.delete(&slot_key(&canonical_url(url))).await?;
        ResourceCaptureStore::new(self.slots.backend())
            .forget(url, CaptureContent::PageText)
            .await
    }

    pub async fn references(&self) -> Result<Vec<PageTextRef>> {
        let mut refs = Vec::new();
        for key in self.slots.keys(SLOT_PREFIX).await? {
            if let Some(entry) = self.slots.load::<PageTextRef>(&key).await? {
                if slot_key(&canonical_url(&entry.url)) != key
                    || canonical_url(&entry.url) != entry.url
                {
                    return Err(crate::Error::new(
                        "page-text reference has an invalid address",
                    ));
                }
                refs.push(entry);
            }
        }
        refs.sort_by(|a, b| a.url.cmp(&b.url));
        Ok(refs)
    }

    pub async fn text_at(&self, entry: &PageTextRef) -> Result<Option<String>> {
        let Some(hash) = Hash::from_hex(&entry.blob) else {
            return Err(crate::Error::new("invalid page-text blob reference"));
        };
        let Some(bytes) = self.blobs.get(&hash).await? else {
            return Ok(None);
        };
        if Hash::of(&bytes) != hash {
            return Err(crate::Error::new("page-text blob hash mismatch"));
        }
        String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| crate::Error::new("retained page text is not UTF-8"))
    }

    pub async fn load_all_or_empty(&self) -> (PageTexts, Option<crate::Error>) {
        match self.load_all().await {
            Ok(texts) => (texts, None),
            Err(error) => (PageTexts::default(), Some(error)),
        }
    }

    pub async fn load_all(&self) -> Result<PageTexts> {
        let mut texts = BTreeMap::new();
        for key in self.slots.keys(SLOT_PREFIX).await? {
            let Some(entry): Option<PageTextRef> = self.slots.load(&key).await? else {
                continue;
            };
            if let Some(text) = self.text_of(&entry).await? {
                texts.insert(entry.url, text);
            }
        }
        Ok(PageTexts(texts))
    }

    async fn text_of(&self, entry: &PageTextRef) -> Result<Option<String>> {
        let Some(hash) = Hash::from_hex(&entry.blob) else {
            return Ok(None);
        };
        Ok(self
            .blobs
            .get(&hash)
            .await?
            .and_then(|bytes| String::from_utf8(bytes).ok()))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageTexts(BTreeMap<String, String>);

impl PageTexts {
    pub fn from_canonical(texts: BTreeMap<String, String>) -> Self {
        Self(texts)
    }

    pub fn get(&self, url: &str) -> Option<&str> {
        self.0.get(&canonical_url(url)).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn lookup(&self) -> impl Fn(&str) -> Option<String> + '_ {
        move |url: &str| self.get(url).map(str::to_string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browsing::page::{FingerprintSource, page_table};
    use crate::browsing::{BrowsingTrace, PageRef, TraceEvent, TraceTransition};
    use muniment::MemoryBackend;

    const BODY: &str = "The kestrel hovers on a fixed point of air, head still while the \
        wings work, and drops only when the vole below commits to a run.";

    fn store() -> PageTextStore<MemoryBackend> {
        PageTextStore::new(MemoryBackend::new())
    }

    #[test]
    fn put_then_text_for_round_trips_through_the_canonical_key() {
        pollster::block_on(async {
            let store = store();
            store
                .put("https://Bird.example/kestrel?utm_source=x#top", BODY, 7)
                .await
                .unwrap();
            assert_eq!(
                store
                    .text_for("https://bird.example/kestrel")
                    .await
                    .unwrap(),
                Some(BODY.to_string())
            );
            let entry = store
                .reference("https://bird.example/kestrel")
                .await
                .unwrap()
                .unwrap();
            assert_eq!(entry.url, "https://bird.example/kestrel");
            assert_eq!(entry.blob, Hash::of(BODY.as_bytes()).to_hex());
            assert_eq!(entry.stored_at_ms, 7);
            assert_eq!(
                store.text_for("https://other.example/").await.unwrap(),
                None
            );
        });
    }

    #[test]
    fn the_body_is_stored_once_however_many_addresses_reach_it() {
        pollster::block_on(async {
            let backend = MemoryBackend::new();
            let store = PageTextStore::new(backend.clone());
            store
                .put("https://origin.example/post", BODY, 1)
                .await
                .unwrap();
            store
                .put("https://mirror.example/post", BODY, 2)
                .await
                .unwrap();
            store
                .put("https://origin.example/post", BODY, 3)
                .await
                .unwrap();
            assert_eq!(backend.len(), 5);
            let entry = store
                .reference("https://origin.example/post")
                .await
                .unwrap()
                .unwrap();
            assert_eq!(entry.stored_at_ms, 1, "an unchanged body is not rewritten");

            store
                .put("https://origin.example/post", "different words", 4)
                .await
                .unwrap();
            assert_eq!(backend.len(), 7);
            let entry = store
                .reference("https://origin.example/post")
                .await
                .unwrap()
                .unwrap();
            assert_eq!(entry.stored_at_ms, 4);
            assert_eq!(
                store
                    .text_for("https://origin.example/post")
                    .await
                    .unwrap()
                    .as_deref(),
                Some("different words")
            );
        });
    }

    #[test]
    fn a_second_page_leaves_the_first_slot_alone() {
        pollster::block_on(async {
            let store = store();
            store
                .put("https://a.example/", "alpha text", 1)
                .await
                .unwrap();
            store
                .put("https://b.example/", "beta text", 2)
                .await
                .unwrap();
            let texts = store.load_all().await.unwrap();
            assert_eq!(texts.len(), 2);
            assert_eq!(texts.get("https://a.example/"), Some("alpha text"));
            assert_eq!(texts.get("https://b.example/"), Some("beta text"));

            store.forget("https://a.example/").await.unwrap();
            assert_eq!(store.load_all().await.unwrap().len(), 1);
            let versions = ResourceCaptureStore::new(store.slots.backend());
            assert!(
                versions
                    .for_url("https://a.example/")
                    .await
                    .unwrap()
                    .is_empty()
            );
            assert_eq!(
                versions.for_url("https://b.example/").await.unwrap().len(),
                1
            );
        });
    }

    #[test]
    fn the_snapshot_supplies_page_tables_text() {
        pollster::block_on(async {
            let store = store();
            store
                .put("https://bird.example/kestrel", BODY, 1)
                .await
                .unwrap();
            let texts = store.load_all().await.unwrap();

            let event = TraceEvent {
                from: None,
                to: PageRef {
                    url: "https://bird.example/kestrel?utm_source=news".to_string(),
                    title: None,
                },
                transition: TraceTransition::LinkClick,
                at_ms: 10,
                dwell_ms: None,
                candidates: Vec::new(),
            };
            let traces = vec![BrowsingTrace::from_events("p", vec![event])];

            let table = page_table(&traces, texts.lookup());
            let record = table.records.values().next().unwrap();
            assert_eq!(record.fingerprint.source, FingerprintSource::Text);
            assert_eq!(record.text.as_deref(), Some(BODY));

            let bare = page_table(&traces, PageTexts::default().lookup());
            assert_eq!(
                bare.records.values().next().unwrap().fingerprint.source,
                FingerprintSource::CanonicalUrl,
                "no stored text still yields the honest URL fallback"
            );
        });
    }
}
