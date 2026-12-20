use crate::{Result, Store};

const BODY_PREFIX: &str = "content/body/";
const CT_PREFIX: &str = "content/ct/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredContent {
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

fn body_key(url: &str) -> String {
    format!("{BODY_PREFIX}{url}")
}

fn ct_key(url: &str) -> String {
    format!("{CT_PREFIX}{url}")
}

pub async fn load_content(store: &mut dyn Store, url: &str) -> Result<Option<StoredContent>> {
    let Some(body) = store.get(&body_key(url)).await? else {
        return Ok(None);
    };
    let content_type = store
        .get(&ct_key(url))
        .await?
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    Ok(Some(StoredContent { content_type, body }))
}

pub async fn save_content(store: &mut dyn Store, url: &str, content: &StoredContent) -> Result<()> {
    store.put(&body_key(url), &content.body).await?;
    if let Some(content_type) = &content.content_type {
        store.put(&ct_key(url), content_type.as_bytes()).await?;
    }
    Ok(())
}

pub async fn evict_content(store: &mut dyn Store, url: &str) -> Result<bool> {
    let body = body_key(url);
    let existed = store.get(&body).await?.is_some();
    let _ = store.delete(&ct_key(url)).await?;
    store.delete(&body).await?;
    Ok(existed)
}

#[cfg(test)]
mod tests {
    use super::*;

    use muniment::MemoryBackend as MemStore;

    #[test]
    fn evict_drops_cached_content() {
        pollster::block_on(async {
            let mut store = MemStore::default();
            let content = StoredContent {
                content_type: Some("text/html".into()),
                body: b"<h1>bye</h1>".to_vec(),
            };
            save_content(&mut store, "https://gone.example/", &content)
                .await
                .unwrap();

            let dropped = evict_content(&mut store, "https://gone.example/")
                .await
                .unwrap();
            assert!(
                dropped,
                "the body was present, so eviction reports it removed"
            );
            assert!(
                load_content(&mut store, "https://gone.example/")
                    .await
                    .unwrap()
                    .is_none(),
                "content is gone after eviction",
            );
            assert!(
                !evict_content(&mut store, "https://gone.example/")
                    .await
                    .unwrap()
            );
        });
    }

    #[test]
    fn round_trips_body_and_content_type() {
        pollster::block_on(async {
            let mut store = MemStore::default();
            let content = StoredContent {
                content_type: Some("text/html; charset=utf-8".into()),
                body: b"<h1>hi</h1>".to_vec(),
            };
            save_content(&mut store, "https://example.com/", &content)
                .await
                .unwrap();
            let loaded = load_content(&mut store, "https://example.com/")
                .await
                .unwrap()
                .expect("stored");
            assert_eq!(
                loaded, content,
                "content-type + raw body survive the round trip"
            );
        });
    }

    #[test]
    fn body_only_round_trips_with_no_content_type() {
        pollster::block_on(async {
            let mut store = MemStore::default();
            let content = StoredContent {
                content_type: None,
                body: b"raw bytes".to_vec(),
            };
            save_content(&mut store, "mere://x", &content)
                .await
                .unwrap();
            assert_eq!(
                load_content(&mut store, "mere://x").await.unwrap().unwrap(),
                content
            );
        });
    }

    #[test]
    fn absent_url_loads_to_none() {
        pollster::block_on(async {
            let mut store = MemStore::default();
            assert!(
                load_content(&mut store, "https://absent")
                    .await
                    .unwrap()
                    .is_none()
            );
        });
    }
}
