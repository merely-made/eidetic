use std::collections::HashMap;
use std::ops::Range;

use crate::tokenize::Tokenizer;

#[derive(Debug, Default)]
pub struct CandidateIndex<K> {
    keys: Vec<K>,
    token_blob: String,
    token_starts: Vec<u32>,
    postings: Vec<u32>,
    posting_starts: Vec<u32>,
    tokenizer: Tokenizer,
}

impl<K> CandidateIndex<K> {
    pub fn build<'a, T: AsRef<[&'a str]>>(entries: impl IntoIterator<Item = (K, T)>) -> Self {
        Self::build_with(entries, Tokenizer::new())
    }

    pub fn build_with<'a, T: AsRef<[&'a str]>>(
        entries: impl IntoIterator<Item = (K, T)>,
        tokenizer: Tokenizer,
    ) -> Self {
        let mut keys = Vec::new();
        let mut by_token: HashMap<String, Vec<u32>> = HashMap::new();
        let mut buf: Vec<String> = Vec::new();
        for (key, texts) in entries {
            let id = keys.len() as u32;
            keys.push(key);
            buf.clear();
            for text in texts.as_ref() {
                tokenizer.tokens_into(text, &mut buf);
            }
            buf.sort_unstable();
            buf.dedup();
            for token in buf.drain(..) {
                by_token.entry(token).or_default().push(id);
            }
        }

        let mut terms: Vec<(String, Vec<u32>)> = by_token.into_iter().collect();
        terms.sort_unstable_by(|left, right| left.0.cmp(&right.0));
        let mut index = Self {
            keys,
            token_blob: String::new(),
            token_starts: Vec::with_capacity(terms.len() + 1),
            postings: Vec::new(),
            posting_starts: Vec::with_capacity(terms.len() + 1),
            tokenizer,
        };
        for (token, ids) in &terms {
            index.token_starts.push(index.token_blob.len() as u32);
            index.token_blob.push_str(token);
            index.posting_starts.push(index.postings.len() as u32);
            index.postings.extend_from_slice(ids);
        }
        index.token_starts.push(index.token_blob.len() as u32);
        index.posting_starts.push(index.postings.len() as u32);
        index
    }

    pub fn candidates(&self, query: &str) -> impl Iterator<Item = &K> {
        self.candidate_ids(query)
            .into_iter()
            .map(|id| &self.keys[id as usize])
    }

    pub fn key(&self, id: u32) -> &K {
        &self.keys[id as usize]
    }

    pub fn candidate_ids(&self, query: &str) -> Vec<u32> {
        let mut found: Option<Vec<u32>> = None;
        for token in self.tokenizer.tokens(query) {
            let matched = self.matching(&token);
            found = Some(match found {
                None => matched,
                Some(previous) => intersect(&previous, &matched),
            });
            if found.as_ref().is_some_and(Vec::is_empty) {
                break;
            }
        }
        found.unwrap_or_default()
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn token_count(&self) -> usize {
        self.token_starts.len().saturating_sub(1)
    }

    pub fn memory_bytes(&self) -> usize {
        self.token_blob.len()
            + size_of::<u32>()
                * (self.token_starts.len() + self.postings.len() + self.posting_starts.len())
    }

    fn token(&self, index: usize) -> &str {
        let start = self.token_starts[index] as usize;
        let end = self.token_starts[index + 1] as usize;
        &self.token_blob[start..end]
    }

    fn ids(&self, index: usize) -> &[u32] {
        let start = self.posting_starts[index] as usize;
        let end = self.posting_starts[index + 1] as usize;
        &self.postings[start..end]
    }

    fn prefix_range(&self, prefix: &str) -> Range<usize> {
        let count = self.token_count();
        let start = partition_point(0..count, |i| self.token(i) < prefix);
        let end = partition_point(start..count, |i| self.token(i).starts_with(prefix));
        start..end
    }

    fn matching(&self, prefix: &str) -> Vec<u32> {
        let range = self.prefix_range(prefix);
        match range.len() {
            0 => Vec::new(),
            1 => self.ids(range.start).to_vec(),
            _ => {
                let mut out = Vec::new();
                for index in range {
                    out.extend_from_slice(self.ids(index));
                }
                out.sort_unstable();
                out.dedup();
                out
            },
        }
    }
}

fn partition_point(range: Range<usize>, mut pred: impl FnMut(usize) -> bool) -> usize {
    let (mut low, mut high) = (range.start, range.end);
    while low < high {
        let mid = low + (high - low) / 2;
        if pred(mid) {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    low
}

fn intersect(left: &[u32], right: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(left.len().min(right.len()));
    let (mut l, mut r) = (0, 0);
    while l < left.len() && r < right.len() {
        match left[l].cmp(&right[r]) {
            std::cmp::Ordering::Less => l += 1,
            std::cmp::Ordering::Greater => r += 1,
            std::cmp::Ordering::Equal => {
                out.push(left[l]);
                l += 1;
                r += 1;
            },
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corpus() -> CandidateIndex<&'static str> {
        CandidateIndex::build([
            ("a", ["https://example.test/rust", "The Gazette Morning"]),
            (
                "b",
                ["https://elsewhere.test/gazette", "Vello Scene Encoding"],
            ),
            ("c", ["https://example.test/vello", "Rust Async Book"]),
        ])
    }

    fn found<'a>(index: &'a CandidateIndex<&'static str>, query: &str) -> Vec<&'a &'static str> {
        index.candidates(query).collect()
    }

    #[test]
    fn a_title_token_matches_by_prefix() {
        let index = corpus();
        assert_eq!(found(&index, "gaz"), [&"a", &"b"]);
        assert_eq!(found(&index, "morn"), [&"a"]);
        assert_eq!(found(&index, "encoding"), [&"b"]);
    }

    #[test]
    fn a_host_component_matches_by_prefix() {
        let index = corpus();
        assert_eq!(found(&index, "ex"), [&"a", &"c"]);
        assert_eq!(found(&index, "elsewhere"), [&"b"]);
        assert_eq!(found(&index, "te"), [&"a", &"b", &"c"]);
    }

    #[test]
    fn every_query_token_must_match() {
        let index = corpus();
        assert_eq!(found(&index, "example vello"), [&"c"]);
        assert_eq!(found(&index, "gaz morn"), [&"a"]);
        assert!(found(&index, "elsewhere rust").is_empty());
        assert!(found(&index, "gazette nowhere").is_empty());
    }

    #[test]
    fn a_key_appears_once_however_many_tokens_match() {
        let index = corpus();
        assert_eq!(found(&index, "e"), [&"a", &"b", &"c"]);
        let repeated = CandidateIndex::build([("solo", ["gazette gazette", "Gazette"])]);
        assert_eq!(repeated.candidates("gaz").count(), 1);
    }

    #[test]
    fn an_empty_query_yields_no_candidates() {
        let index = corpus();
        assert!(found(&index, "").is_empty());
        assert!(found(&index, "   ---  ").is_empty());
        assert!(
            CandidateIndex::<&str>::build::<[&str; 0]>([])
                .candidates("gazette")
                .next()
                .is_none()
        );
    }

    #[test]
    fn a_mid_word_substring_no_longer_matches() {
        let index = corpus();
        assert_eq!(found(&index, "zette"), Vec::<&&str>::new());
        assert!(found(&index, "azette").is_empty());
        assert!(found(&index, "ello").is_empty());
        assert!(found(&index, "ncoding").is_empty());
        assert_eq!(found(&index, "gaz"), [&"a", &"b"]);
        assert_eq!(found(&index, "vell"), [&"b", &"c"]);
    }

    #[test]
    fn the_layout_stays_consistent_with_what_it_indexed() {
        let index = corpus();
        assert_eq!(index.len(), 3);
        assert_eq!(index.token_starts.len(), index.token_count() + 1);
        assert_eq!(index.posting_starts.len(), index.token_count() + 1);
        for i in 1..index.token_count() {
            assert!(index.token(i - 1) < index.token(i), "tokens are sorted");
            assert!(index.ids(i).windows(2).all(|w| w[0] < w[1]), "ids ascend");
        }
        assert!(index.memory_bytes() > 0);
    }

    #[test]
    #[ignore = "timing receipt; run with --release --nocapture"]
    fn candidate_index_at_corpus_scale() {
        use std::time::Instant;

        const PAGES: usize = 42_000;
        let hosts = ["example", "elsewhere", "gazette", "vello", "kestrel"];
        let words = [
            "rust", "async", "book", "scene", "encoding", "morning", "paper", "index", "search",
            "memory", "trail", "canvas", "shader", "render", "atlas",
        ];
        let rows: Vec<(String, String)> = (0..PAGES)
            .map(|i| {
                let host = hosts[i % hosts.len()];
                let url = format!(
                    "https://{host}{}.test/{}/{i}",
                    i % 97,
                    words[i % words.len()]
                );
                let title = format!(
                    "{} {} {i}",
                    words[(i / 3) % words.len()],
                    words[(i / 7) % words.len()]
                );
                (url, title)
            })
            .collect();

        let started = Instant::now();
        let index = CandidateIndex::build(
            rows.iter()
                .map(|(url, title)| (url.clone(), [url.as_str(), title.as_str()])),
        );
        let build = started.elapsed();

        let queries: Vec<String> = (0..100)
            .map(|i| {
                let word = if i % 2 == 0 {
                    hosts[(i / 2) % hosts.len()]
                } else {
                    words[(i / 2) % words.len()]
                };
                word.chars().take(2).collect()
            })
            .collect();
        let mut timings = Vec::new();
        let mut hits = 0_usize;
        for query in &queries {
            let started = Instant::now();
            hits += index.candidates(query).count();
            timings.push(started.elapsed().as_micros());
        }
        timings.sort_unstable();

        let key_bytes: usize = rows
            .iter()
            .map(|(url, _)| url.len() + size_of::<String>())
            .sum();
        println!(
            "candidate index pages={PAGES} tokens={} build_ms={:.1} index_bytes={} bytes_per_page={:.1} with_keys={:.1} median_query_us={} p90_us={} max_us={} total_candidates={hits}",
            index.token_count(),
            build.as_secs_f64() * 1e3,
            index.memory_bytes(),
            index.memory_bytes() as f64 / PAGES as f64,
            (index.memory_bytes() + key_bytes) as f64 / PAGES as f64,
            timings[timings.len() / 2],
            timings[timings.len() * 9 / 10],
            timings[timings.len() - 1],
        );
        assert_eq!(index.len(), PAGES);
    }
}
