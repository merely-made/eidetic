use std::collections::BTreeMap;

use super::{BrowsingTrace, TraceEvent, TraceTransition};

const DAY_MS: u64 = 24 * 60 * 60 * 1_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransitionWeights {
    pub link_click: f64,
    pub url_typed: f64,
    pub back: f64,
    pub forward: f64,
    pub reload: f64,
    pub redirect: f64,
    pub tab_spawn: f64,
    pub restore: f64,
    pub imported: f64,
    pub unknown: f64,
}

impl TransitionWeights {
    pub fn of(&self, transition: TraceTransition) -> f64 {
        match transition {
            TraceTransition::LinkClick => self.link_click,
            TraceTransition::UrlTyped => self.url_typed,
            TraceTransition::Back => self.back,
            TraceTransition::Forward => self.forward,
            TraceTransition::Reload => self.reload,
            TraceTransition::Redirect => self.redirect,
            TraceTransition::TabSpawn => self.tab_spawn,
            TraceTransition::Restore => self.restore,
            TraceTransition::Imported => self.imported,
            TraceTransition::Unknown => self.unknown,
        }
    }
}

impl Default for TransitionWeights {
    fn default() -> Self {
        Self {
            link_click: 1.0,
            url_typed: 20.0,
            back: 0.25,
            forward: 0.25,
            reload: 0.0,
            redirect: 0.0,
            tab_spawn: 1.0,
            restore: 0.0,
            imported: 0.75,
            unknown: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrecencyConfig {
    pub weights: TransitionWeights,
    pub half_life_ms: u64,
    pub dwell_bonus: f64,
    pub dwell_threshold_ms: u64,
}

impl Default for FrecencyConfig {
    fn default() -> Self {
        Self {
            weights: TransitionWeights::default(),
            half_life_ms: 30 * DAY_MS,
            dwell_bonus: 0.5,
            dwell_threshold_ms: 30_000,
        }
    }
}

impl FrecencyConfig {
    pub fn decay(&self, now_ms: u64, at_ms: u64) -> f64 {
        if self.half_life_ms == 0 {
            return 1.0;
        }
        let age = now_ms.saturating_sub(at_ms) as f64;
        0.5f64.powf(age / self.half_life_ms as f64)
    }

    pub fn dwell_multiplier(&self, dwell_ms: Option<u64>) -> f64 {
        match dwell_ms {
            Some(dwell) if dwell >= self.dwell_threshold_ms => 1.0 + self.dwell_bonus,
            _ => 1.0,
        }
    }

    pub fn visit_score(&self, event: &TraceEvent, now_ms: u64) -> f64 {
        self.weights.of(event.transition)
            * self.decay(now_ms, event.at_ms)
            * self.dwell_multiplier(event.dwell_ms)
    }
}

pub fn frecency(
    traces: &[BrowsingTrace],
    now_ms: u64,
    config: &FrecencyConfig,
) -> BTreeMap<String, f64> {
    frecency_by(traces, now_ms, config, |event| event.to.url.clone())
}

pub fn frecency_by<K, F>(
    traces: &[BrowsingTrace],
    now_ms: u64,
    config: &FrecencyConfig,
    key: F,
) -> BTreeMap<K, f64>
where
    K: Ord,
    F: Fn(&TraceEvent) -> K,
{
    let mut scores = BTreeMap::new();
    for event in traces.iter().flat_map(|trace| trace.events.iter()) {
        *scores.entry(key(event)).or_insert(0.0) += config.visit_score(event, now_ms);
    }
    scores
}

pub fn ranked<K: Ord + Clone>(scores: &BTreeMap<K, f64>) -> Vec<K> {
    let mut by_score: Vec<(&K, f64)> = scores.iter().map(|(key, s)| (key, *s)).collect();
    by_score.sort_by(|left, right| right.1.total_cmp(&left.1).then_with(|| left.0.cmp(right.0)));
    by_score.into_iter().map(|(key, _)| key.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browsing::PageRef;

    const NOW: u64 = 100 * DAY_MS;

    fn visit(
        url: &str,
        transition: TraceTransition,
        at_ms: u64,
        dwell_ms: Option<u64>,
    ) -> TraceEvent {
        TraceEvent {
            from: None,
            to: PageRef {
                url: url.to_string(),
                title: None,
            },
            transition,
            at_ms,
            dwell_ms,
            candidates: Vec::new(),
        }
    }

    fn corpus(events: Vec<TraceEvent>) -> Vec<BrowsingTrace> {
        vec![BrowsingTrace::from_events("p", events)]
    }

    #[test]
    fn recency_decays_on_the_half_life() {
        let config = FrecencyConfig::default();
        let traces = corpus(vec![
            visit(
                "https://fresh.example/",
                TraceTransition::LinkClick,
                NOW,
                None,
            ),
            visit(
                "https://stale.example/",
                TraceTransition::LinkClick,
                NOW - config.half_life_ms,
                None,
            ),
        ]);
        let scores = frecency(&traces, NOW, &config);
        let fresh = scores["https://fresh.example/"];
        let stale = scores["https://stale.example/"];
        assert!(fresh > stale, "the older visit of the same kind loses");
        assert!(
            (stale - fresh / 2.0).abs() < 1e-9,
            "one half-life halves it"
        );
        assert_eq!(
            ranked(&scores),
            vec![
                "https://fresh.example/".to_string(),
                "https://stale.example/".to_string()
            ]
        );
    }

    #[test]
    fn transition_weights_order_the_kinds() {
        let kinds = [
            TraceTransition::UrlTyped,
            TraceTransition::LinkClick,
            TraceTransition::Imported,
            TraceTransition::Back,
            TraceTransition::Redirect,
        ];
        let traces = corpus(
            kinds
                .iter()
                .map(|kind| visit(&format!("https://{kind:?}.example/"), *kind, NOW, None))
                .collect(),
        );
        let scores = frecency(&traces, NOW, &FrecencyConfig::default());
        let order: Vec<String> = kinds
            .iter()
            .map(|kind| format!("https://{kind:?}.example/"))
            .collect();
        assert_eq!(ranked(&scores), order);
    }

    #[test]
    fn redirects_and_reloads_contribute_near_zero() {
        let config = FrecencyConfig::default();
        let traces = corpus(vec![
            visit(
                "https://noise.example/",
                TraceTransition::Redirect,
                NOW,
                None,
            ),
            visit("https://noise.example/", TraceTransition::Reload, NOW, None),
            visit(
                "https://real.example/",
                TraceTransition::LinkClick,
                NOW,
                None,
            ),
        ]);
        let scores = frecency(&traces, NOW, &config);
        let noise = scores["https://noise.example/"];
        assert!(
            noise < config.weights.link_click * 0.01,
            "two zero-weight visits stay under a hundredth of one link click, got {noise}"
        );
        assert_eq!(ranked(&scores)[0], "https://real.example/");
    }

    #[test]
    fn dwell_past_the_threshold_promotes() {
        let config = FrecencyConfig::default();
        let traces = corpus(vec![
            visit(
                "https://read.example/",
                TraceTransition::LinkClick,
                NOW,
                Some(config.dwell_threshold_ms),
            ),
            visit(
                "https://bounced.example/",
                TraceTransition::LinkClick,
                NOW,
                Some(config.dwell_threshold_ms - 1),
            ),
        ]);
        let scores = frecency(&traces, NOW, &config);
        assert_eq!(ranked(&scores)[0], "https://read.example/");
        assert!(
            (scores["https://read.example/"]
                - scores["https://bounced.example/"] * (1.0 + config.dwell_bonus))
                .abs()
                < 1e-9,
            "the bonus is exactly the configured one"
        );
        let flat = FrecencyConfig {
            dwell_bonus: 0.0,
            ..config
        };
        let flat_scores = frecency(&traces, NOW, &flat);
        assert_eq!(
            flat_scores["https://read.example/"],
            flat_scores["https://bounced.example/"]
        );
    }
}
