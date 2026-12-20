use std::collections::{BTreeMap, BTreeSet};

use super::frecency::{FrecencyConfig, frecency_by};
use super::{BrowsingTrace, TraceEvent};

pub use periplus::canonical_url;

pub fn normalize_text(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn hash64(bytes: &[u8]) -> u64 {
    let digest = blake3::hash(bytes);
    u64::from_le_bytes(
        digest.as_bytes()[..8]
            .try_into()
            .expect("blake3 is 32 bytes"),
    )
}

fn shingle_hashes(text: &str, shingle: usize) -> Vec<u64> {
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let shingle = shingle.max(1);
    if words.len() <= shingle {
        return vec![hash64(words.join(" ").as_bytes())];
    }
    words
        .windows(shingle)
        .map(|window| hash64(window.join(" ").as_bytes()))
        .collect()
}

pub fn simhash(text: &str, shingle: usize) -> u64 {
    let mut votes = [0i64; 64];
    for hash in shingle_hashes(text, shingle) {
        for (bit, vote) in votes.iter_mut().enumerate() {
            *vote += if (hash >> bit) & 1 == 1 { 1 } else { -1 };
        }
    }
    votes
        .iter()
        .enumerate()
        .filter(|(_, vote)| **vote > 0)
        .fold(0u64, |bits, (bit, _)| bits | (1 << bit))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FingerprintSource {
    Text,
    CanonicalUrl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PageFingerprint {
    pub source: FingerprintSource,
    pub exact: [u8; 32],
    pub near: u64,
}

impl PageFingerprint {
    pub fn of_text(text: &str, shingle: usize) -> Self {
        let normalized = normalize_text(text);
        Self {
            source: FingerprintSource::Text,
            exact: *blake3::hash(normalized.as_bytes()).as_bytes(),
            near: simhash(&normalized, shingle),
        }
    }

    pub fn of_url(canonical: &str) -> Self {
        Self {
            source: FingerprintSource::CanonicalUrl,
            exact: *blake3::hash(canonical.as_bytes()).as_bytes(),
            near: simhash(canonical, 1),
        }
    }

    pub fn hamming(&self, other: &Self) -> u32 {
        (self.near ^ other.near).count_ones()
    }

    pub fn near(&self, other: &Self, max_hamming: u32) -> bool {
        self.source == other.source
            && (self.exact == other.exact || self.hamming(other) <= max_hamming)
    }

    pub fn hex(&self) -> String {
        blake3::Hash::from(self.exact).to_hex().to_string()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageRecord {
    pub fingerprint: PageFingerprint,
    pub urls: BTreeSet<String>,
    pub last_url: String,
    pub title: Option<String>,
    pub first_seen_ms: u64,
    pub last_seen_ms: u64,
    pub visits: u64,
    pub text: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageTableConfig {
    pub shingle_words: usize,
    pub near_hamming: u32,
}

impl PageTableConfig {
    pub const EXACT: Self = Self {
        shingle_words: 3,
        near_hamming: 0,
    };
}

impl Default for PageTableConfig {
    fn default() -> Self {
        Self {
            shingle_words: 3,
            near_hamming: 3,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageTable {
    pub records: BTreeMap<PageFingerprint, PageRecord>,
    pub by_address: BTreeMap<String, PageFingerprint>,
}

impl PageTable {
    pub fn page_of(&self, raw_url: &str) -> PageFingerprint {
        self.by_address
            .get(raw_url)
            .copied()
            .unwrap_or_else(|| PageFingerprint::of_url(&canonical_url(raw_url)))
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

pub fn page_table(
    traces: &[BrowsingTrace],
    text_for: impl Fn(&str) -> Option<String>,
) -> PageTable {
    page_table_with(traces, text_for, &PageTableConfig::default())
}

pub fn page_table_with(
    traces: &[BrowsingTrace],
    text_for: impl Fn(&str) -> Option<String>,
    config: &PageTableConfig,
) -> PageTable {
    let mut seen: BTreeMap<String, (String, Option<String>, PageFingerprint)> = BTreeMap::new();
    let mut records: BTreeMap<PageFingerprint, PageRecord> = BTreeMap::new();
    let mut title_at: BTreeMap<PageFingerprint, u64> = BTreeMap::new();

    for event in traces.iter().flat_map(|trace| trace.events.iter()) {
        let raw = event.to.url.as_str();
        let (canonical, text, fingerprint) = seen.entry(raw.to_string()).or_insert_with(|| {
            let canonical = canonical_url(raw);
            let text = text_for(raw)
                .map(|text| normalize_text(&text))
                .filter(|text| !text.is_empty());
            let fingerprint = match &text {
                Some(text) => PageFingerprint::of_text(text, config.shingle_words),
                None => PageFingerprint::of_url(&canonical),
            };
            (canonical, text, fingerprint)
        });
        let fingerprint = *fingerprint;

        let record = records.entry(fingerprint).or_insert_with(|| PageRecord {
            fingerprint,
            urls: BTreeSet::new(),
            last_url: String::new(),
            title: None,
            first_seen_ms: event.at_ms,
            last_seen_ms: event.at_ms,
            visits: 0,
            text: text.clone(),
        });
        record.urls.insert(canonical.clone());
        record.visits += 1;
        record.first_seen_ms = record.first_seen_ms.min(event.at_ms);
        if event.at_ms >= record.last_seen_ms || record.last_url.is_empty() {
            record.last_seen_ms = record.last_seen_ms.max(event.at_ms);
            record.last_url = raw.to_string();
        }
        if let Some(title) = event
            .to
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            let stamp = title_at.get(&fingerprint).copied();
            if record.title.is_none() || stamp.is_none_or(|at| event.at_ms >= at) {
                record.title = Some(title.to_string());
                title_at.insert(fingerprint, event.at_ms);
            }
        }
    }

    let (records, merged) = collapse_near(records, &title_at, config);
    let by_address = seen
        .into_iter()
        .map(|(raw, (_, _, fingerprint))| {
            let page = merged.get(&fingerprint).copied().unwrap_or(fingerprint);
            (raw, page)
        })
        .collect();
    PageTable {
        records,
        by_address,
    }
}

#[allow(clippy::type_complexity)]
fn collapse_near(
    records: BTreeMap<PageFingerprint, PageRecord>,
    title_at: &BTreeMap<PageFingerprint, u64>,
    config: &PageTableConfig,
) -> (
    BTreeMap<PageFingerprint, PageRecord>,
    BTreeMap<PageFingerprint, PageFingerprint>,
) {
    let mut ordered: Vec<PageRecord> = records.into_values().collect();
    ordered.sort_by(|left, right| {
        left.first_seen_ms
            .cmp(&right.first_seen_ms)
            .then_with(|| left.fingerprint.cmp(&right.fingerprint))
    });

    let mut kept: Vec<PageRecord> = Vec::new();
    let mut kept_title_at: Vec<u64> = Vec::new();
    let mut merged: BTreeMap<PageFingerprint, PageFingerprint> = BTreeMap::new();
    for record in ordered {
        let stamp = title_at.get(&record.fingerprint).copied().unwrap_or(0);
        let mergeable =
            record.fingerprint.source == FingerprintSource::Text && config.near_hamming > 0;
        let target = mergeable
            .then(|| {
                kept.iter()
                    .position(|k| k.fingerprint.near(&record.fingerprint, config.near_hamming))
            })
            .flatten();
        match target {
            Some(index) => {
                merged.insert(record.fingerprint, kept[index].fingerprint);
                let target = &mut kept[index];
                target.visits += record.visits;
                target.first_seen_ms = target.first_seen_ms.min(record.first_seen_ms);
                let newer_title = record.title.is_some()
                    && (target.title.is_none() || stamp >= kept_title_at[index]);
                if record.last_seen_ms > target.last_seen_ms {
                    target.last_seen_ms = record.last_seen_ms;
                    target.last_url = record.last_url;
                }
                if target.text.is_none() {
                    target.text = record.text;
                }
                if newer_title {
                    target.title = record.title;
                    kept_title_at[index] = stamp;
                }
                target.urls.extend(record.urls);
            }
            None => {
                kept.push(record);
                kept_title_at.push(stamp);
            }
        }
    }
    let records = kept
        .into_iter()
        .map(|record| (record.fingerprint, record))
        .collect();
    (records, merged)
}

pub fn frecency_by_page(
    traces: &[BrowsingTrace],
    now_ms: u64,
    config: &FrecencyConfig,
    table: &PageTable,
) -> BTreeMap<PageFingerprint, f64> {
    frecency_by(traces, now_ms, config, |event: &TraceEvent| {
        table.page_of(&event.to.url)
    })
}

#[cfg(test)]
mod tests;
