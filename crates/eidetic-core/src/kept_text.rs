use std::collections::BTreeSet;

use crate::PageTextStore;
use muniment::Backend;
use serde::{Deserialize, Serialize};
use url::Url;

pub const MAX_KEPT_BYTES: usize = 256 * 1024;
pub const DEFAULT_KEPT_BYTES: usize = 128 * 1024;
pub const MAX_PAGES_PER_DELIVERY: usize = 32;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeepTextPolicy {
    pub enabled: bool,
    #[serde(default)]
    pub max_bytes: usize,
    #[serde(default)]
    pub excluded_origins: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KeptPage {
    pub url: String,
    pub text: String,
    pub at_ms: u64,
    #[serde(default)]
    pub private: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptBatch {
    pub policy: KeepTextPolicy,
    pub pages: Vec<KeptPage>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptRefusal {
    Disabled,
    Private,
    Scheme,
    Excluded,
    Empty,
    TooLarge,
    Excess,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptSummary {
    pub active: bool,
    pub kept: usize,
    pub unchanged: usize,
    pub refused: usize,
    pub error: Option<String>,
}

pub const KEEP_PAGES_INTENT: &str = "retained.keep/v1";
pub const KEEP_SETTING_INTENT: &str = "retained.setting/v1";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KeepPagesV1 {
    pub pages: Vec<KeptPage>,
    #[serde(default)]
    pub fetches: Vec<FetchRecordV1>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FetchRecordV1 {
    pub requested: String,
    pub final_url: String,
    pub fetched_at_ms: u64,
    pub status: u16,
    pub content_type: Option<String>,
    pub html_bytes: u64,
    pub text_bytes: u64,
    pub text_version: String,
}

pub fn text_version(text: &str) -> String {
    crate::Hash::of(text.as_bytes()).to_hex()
}

pub fn fetch_record_key(final_url: &str, fetched_at_ms: u64) -> String {
    format!(
        "retained-text/fetch/v1/{}/{fetched_at_ms}",
        crate::Hash::of(final_url.as_bytes()).to_hex()
    )
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KeepSettingV1 {
    pub enabled: bool,
    #[serde(default)]
    pub max_bytes: usize,
    #[serde(default)]
    pub excluded_origins: BTreeSet<String>,
}

impl KeptRefusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Disabled => "Keep page text is off for this mere.",
            Self::Private => "Private pages are never kept.",
            Self::Scheme => "Only http and https pages can be kept.",
            Self::Excluded => "That site is excluded from kept page text.",
            Self::Empty => "The page had no text to keep.",
            Self::TooLarge => "The page text is larger than the per-page bound.",
            Self::Excess => "Too many pages in one delivery.",
        }
    }
}

pub fn judge(policy: &KeepTextPolicy, page: &KeptPage) -> Result<(), KeptRefusal> {
    if !policy.enabled {
        return Err(KeptRefusal::Disabled);
    }
    if page.private {
        return Err(KeptRefusal::Private);
    }
    let url = Url::parse(&page.url).map_err(|_| KeptRefusal::Scheme)?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(KeptRefusal::Scheme);
    }
    if policy
        .excluded_origins
        .contains(&url.origin().ascii_serialization())
    {
        return Err(KeptRefusal::Excluded);
    }
    if page.text.trim().is_empty() {
        return Err(KeptRefusal::Empty);
    }
    let bound = match policy.max_bytes {
        0 => DEFAULT_KEPT_BYTES,
        asked => asked.min(MAX_KEPT_BYTES),
    };
    if page.text.len() > bound {
        return Err(KeptRefusal::TooLarge);
    }
    Ok(())
}

pub async fn record_kept_pages<B: Backend + Clone>(backend: &B, batch: &KeptBatch) -> KeptSummary {
    let mut summary = KeptSummary {
        active: batch.policy.enabled,
        ..KeptSummary::default()
    };
    let store = PageTextStore::new(backend.clone());
    for (index, page) in batch.pages.iter().enumerate() {
        if index >= MAX_PAGES_PER_DELIVERY || judge(&batch.policy, page).is_err() {
            summary.refused += 1;
            continue;
        }
        let version = crate::Hash::of(page.text.as_bytes()).to_hex();
        let recorded = async {
            let held = store
                .reference(&page.url)
                .await
                .map_err(|e| e.to_string())?;
            let unchanged = held.is_some_and(|entry| entry.blob == version);
            store
                .put(&page.url, &page.text, page.at_ms)
                .await
                .map_err(|e| e.to_string())?;
            Ok::<_, String>(unchanged)
        }
        .await;
        match recorded {
            Ok(true) => summary.unchanged += 1,
            Ok(false) => summary.kept += 1,
            Err(error) => {
                summary.error = Some(error);
                return summary;
            }
        }
    }
    summary
}

pub async fn forget_kept_text<B: Backend + Clone>(backend: &B, url: &str) -> Result<(), String> {
    PageTextStore::new(backend.clone())
        .forget(url)
        .await
        .map_err(|error| error.to_string())
}
