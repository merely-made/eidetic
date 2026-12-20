use crate::{Result, Store, content_store};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ForgetProposal {
    pub urls: Vec<String>,
}

impl ForgetProposal {
    pub fn is_empty(&self) -> bool {
        self.urls.is_empty()
    }

    pub fn len(&self) -> usize {
        self.urls.len()
    }
}

pub async fn apply_forgetting(store: &mut dyn Store, proposal: &ForgetProposal) -> Result<usize> {
    let mut dropped = 0;
    for url in &proposal.urls {
        if content_store::evict_content(store, url).await? {
            dropped += 1;
        }
    }
    Ok(dropped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content_store::{StoredContent, save_content};
    use muniment::MemoryBackend as MemStore;

    #[test]
    fn apply_drops_proposed_content_and_leaves_the_rest() {
        pollster::block_on(async {
            let mut store = MemStore::default();
            let page = |b: &str| StoredContent {
                content_type: None,
                body: b.as_bytes().to_vec(),
            };
            save_content(&mut store, "https://stale.example/", &page("old"))
                .await
                .unwrap();
            save_content(&mut store, "https://fresh.example/", &page("new"))
                .await
                .unwrap();

            let proposal = ForgetProposal {
                urls: vec!["https://stale.example/".to_string()],
            };
            let dropped = apply_forgetting(&mut store, &proposal).await.unwrap();
            assert_eq!(dropped, 1, "one url's content removed");

            assert!(
                content_store::load_content(&mut store, "https://stale.example/")
                    .await
                    .unwrap()
                    .is_none(),
                "the forgotten content is gone",
            );
            assert!(
                content_store::load_content(&mut store, "https://fresh.example/")
                    .await
                    .unwrap()
                    .is_some(),
                "un-proposed content is untouched",
            );
        });
    }
}
