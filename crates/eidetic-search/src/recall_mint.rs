use crate::{CandidateIndex, FusedHit, IndexConfig, Ranking, SearchError, TrailIndex, fuse_many};
use eidetic::{
    BrowsingTrace, FrecencyConfig, PageFingerprint, PageRef, PageTable, PageTexts, TraceEvent,
    frecency_by_page, page_table,
};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub const RRF_K: f64 = 60.0;

pub const FUSION_CANDIDATE_MULTIPLIER: usize = 4;

pub const DEFAULT_FRECENCY_WEIGHT: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecallConfig {
    frecency_weight: f32,
}

impl Default for RecallConfig {
    fn default() -> Self {
        Self {
            frecency_weight: DEFAULT_FRECENCY_WEIGHT,
        }
    }
}

impl RecallConfig {
    #[must_use]
    pub fn with_frecency_weight(mut self, weight: f32) -> Self {
        self.frecency_weight = Self::clamp_weight(weight);
        self
    }

    fn clamp_weight(weight: f32) -> f32 {
        if weight.is_finite() {
            weight.clamp(0.0, 4.0)
        } else {
            0.0
        }
    }

    #[must_use]
    pub fn frecency_enabled(self) -> bool {
        self.frecency_weight > 0.0
    }

    #[must_use]
    pub fn frecency_weight(self) -> f32 {
        self.frecency_weight
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RecallSource {
    pub url: String,
    pub title: String,
}

impl RecallSource {
    pub fn new(url: impl Into<String>, title: impl Into<String>) -> Option<Self> {
        let url = url.into();
        let title = title.into().trim().to_string();
        (!title.is_empty() && title != url).then_some(Self { url, title })
    }
}

#[must_use]
pub fn canonical_sources(mut sources: Vec<RecallSource>) -> Vec<RecallSource> {
    sources.sort_unstable();
    sources.dedup_by(|left, right| left.url == right.url);
    sources
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecallHit {
    pub url: String,
    pub title: Option<String>,
    pub at_ms: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MintCounts {
    pub traces: usize,
    pub events: usize,
    pub pages: usize,
    pub pages_with_text: usize,
    pub collapsed_urls: usize,
    pub corpus_bytes: usize,
    pub text_bytes: usize,
    pub candidate_bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MintPhase {
    PageTable,
    Lexical,
    Frecency,
    Candidates,
}

pub trait MintObserver {
    fn phase_done(&mut self, phase: MintPhase);
}

impl MintObserver for () {
    fn phase_done(&mut self, _phase: MintPhase) {}
}

#[must_use]
pub fn index_dir(memory: &Path) -> PathBuf {
    let mut dir = memory.as_os_str().to_os_string();
    dir.push(".index");
    PathBuf::from(dir)
}

fn corpus_size(traces: &[BrowsingTrace]) -> (usize, usize, usize) {
    let mut events = 0;
    let mut bytes = 0;
    let mut urls = HashSet::new();
    for trace in traces {
        events += trace.events.len();
        for event in &trace.events {
            bytes += event.to.url.len() + event.to.title.as_deref().map_or(0, str::len);
            urls.insert(event.to.url.as_str());
        }
    }
    (events, bytes, urls.len())
}

fn recall_documents(table: &PageTable) -> BTreeMap<String, RecallHit> {
    table
        .records
        .values()
        .map(|record| {
            (
                record.last_url.clone(),
                RecallHit {
                    url: record.last_url.clone(),
                    title: record.title.clone(),
                    at_ms: record.last_seen_ms,
                },
            )
        })
        .collect()
}

#[must_use]
pub fn page_corpus(traces: &[BrowsingTrace], table: &PageTable) -> Vec<BrowsingTrace> {
    let mut latest: BTreeMap<PageFingerprint, (String, TraceEvent)> = BTreeMap::new();
    for trace in traces {
        for event in &trace.events {
            let Some(fingerprint) = table.by_address.get(&event.to.url).copied() else {
                continue;
            };
            match latest.get_mut(&fingerprint) {
                Some(entry) if event.at_ms >= entry.1.at_ms => {
                    *entry = (trace.owner.clone(), event.clone());
                }
                Some(_) => {}
                None => {
                    latest.insert(fingerprint, (trace.owner.clone(), event.clone()));
                }
            }
        }
    }
    let mut by_owner: BTreeMap<String, Vec<TraceEvent>> = BTreeMap::new();
    for (fingerprint, (owner, mut event)) in latest {
        let Some(record) = table.records.get(&fingerprint) else {
            continue;
        };
        event.to = PageRef {
            url: record.last_url.clone(),
            title: record.title.clone(),
        };
        by_owner.entry(owner).or_default().push(event);
    }
    by_owner
        .into_iter()
        .map(|(owner, mut events)| {
            events.sort_by_key(|event| event.at_ms);
            BrowsingTrace::from_events(owner, events)
        })
        .collect()
}

pub struct MintedRecall {
    lexical: TrailIndex,
    frecency: BTreeMap<String, f64>,
    candidates: CandidateIndex<String>,
    frecency_by_id: Vec<f64>,
    documents: BTreeMap<String, RecallHit>,
    counts: MintCounts,
}

impl MintedRecall {
    pub fn mint(
        memory_dir: &Path,
        traces: &[BrowsingTrace],
        texts: &PageTexts,
        now_ms: u64,
        observer: &mut dyn MintObserver,
    ) -> Result<Self, SearchError> {
        let (events, corpus_bytes, urls) = corpus_size(traces);
        let table = page_table(traces, texts.lookup());
        let documents = recall_documents(&table);
        let page_traces = page_corpus(traces, &table);
        observer.phase_done(MintPhase::PageTable);

        let bodies: BTreeMap<&str, &str> = table
            .records
            .values()
            .filter_map(|record| Some((record.last_url.as_str(), record.text.as_deref()?)))
            .collect();
        let lexical = TrailIndex::rebuild_with_config(
            index_dir(memory_dir),
            &page_traces,
            |url| bodies.get(url).map(|text| (*text).to_string()),
            IndexConfig {
                persist: false,
                ..IndexConfig::default()
            },
        )?;
        observer.phase_done(MintPhase::Lexical);

        let frecency: BTreeMap<String, f64> =
            frecency_by_page(traces, now_ms, &FrecencyConfig::default(), &table)
                .into_iter()
                .filter_map(|(fingerprint, score)| {
                    table
                        .records
                        .get(&fingerprint)
                        .map(|record| (record.last_url.clone(), score))
                })
                .collect();
        observer.phase_done(MintPhase::Frecency);

        let mut frecency_by_id = Vec::with_capacity(table.records.len());
        let candidates = CandidateIndex::build(table.records.values().map(|record| {
            let mut texts: Vec<&str> = record.urls.iter().map(String::as_str).collect();
            texts.push(record.last_url.as_str());
            if let Some(title) = record.title.as_deref() {
                texts.push(title);
            }
            frecency_by_id.push(frecency.get(&record.last_url).copied().unwrap_or(0.0));
            (record.last_url.clone(), texts)
        }));
        observer.phase_done(MintPhase::Candidates);

        let counts = MintCounts {
            traces: traces.len(),
            events,
            pages: documents.len(),
            pages_with_text: bodies.len(),
            collapsed_urls: urls.saturating_sub(documents.len()),
            corpus_bytes,
            text_bytes: bodies.values().map(|text| text.len()).sum(),
            candidate_bytes: candidates.memory_bytes(),
        };
        Ok(Self {
            lexical,
            frecency,
            candidates,
            frecency_by_id,
            documents,
            counts,
        })
    }

    #[must_use]
    pub fn frecency_score(&self, url: &str) -> Option<f64> {
        self.frecency.get(url).copied()
    }

    #[must_use]
    pub fn counts(&self) -> MintCounts {
        self.counts
    }

    #[must_use]
    pub fn frecency_urls(&self, query: &str, limit: usize) -> Vec<String> {
        if limit == 0 {
            return Vec::new();
        }
        let mut scored: Vec<(u32, f64)> = self
            .candidates
            .candidate_ids(query)
            .into_iter()
            .map(|id| (id, self.frecency_by_id[id as usize]))
            .filter(|(_, score)| score.is_finite() && *score > 0.0)
            .collect();
        let order = |left: &(u32, f64), right: &(u32, f64)| {
            right
                .1
                .total_cmp(&left.1)
                .then_with(|| left.0.cmp(&right.0))
        };
        if scored.len() > limit {
            scored.select_nth_unstable_by(limit - 1, order);
            scored.truncate(limit);
        }
        scored.sort_unstable_by(order);
        scored
            .into_iter()
            .map(|(id, _)| self.candidates.key(id).clone())
            .collect()
    }

    pub fn fused_hits(
        &self,
        query: &str,
        limit: usize,
        config: RecallConfig,
    ) -> Result<Vec<FusedHit>, SearchError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let candidate_limit = limit.saturating_mul(FUSION_CANDIDATE_MULTIPLIER).max(limit);
        let lexical_hits = self.lexical.search(query, candidate_limit)?;
        let mut seen = HashSet::new();
        let mut lexical_urls = Vec::new();
        for hit in &lexical_hits {
            if seen.insert(hit.url.clone()) {
                lexical_urls.push(hit.url.clone());
            }
        }
        let frecency_urls = if config.frecency_enabled() {
            self.frecency_urls(query, candidate_limit)
        } else {
            Vec::new()
        };
        Ok(fuse_many(
            &[
                Ranking::new(&lexical_urls, 1.0),
                Ranking::new(&frecency_urls, f64::from(config.frecency_weight)),
            ],
            RRF_K,
        )
        .into_iter()
        .take(limit)
        .collect())
    }

    pub fn search(
        &self,
        query: &str,
        limit: usize,
        config: RecallConfig,
    ) -> Result<Vec<RecallHit>, SearchError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        if !config.frecency_enabled() {
            return Ok(self
                .lexical
                .search(query, limit)?
                .into_iter()
                .map(|hit| RecallHit {
                    url: hit.url,
                    title: hit.title,
                    at_ms: hit.at_ms,
                })
                .collect());
        }
        Ok(self
            .fused_hits(query, limit, config)?
            .into_iter()
            .filter_map(|fused| self.documents.get(&fused.url).cloned())
            .collect())
    }
}
