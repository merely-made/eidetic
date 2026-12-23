use super::*;

struct Draws(u64);

impl Draws {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % end
    }
}

fn scope(profile: usize) -> BrowserSourceScope {
    BrowserSourceScope {
        product: "firefox".into(),
        profile: format!("profile-{profile}"),
        generation: "history-1".into(),
    }
}

fn visit(id: usize, profile: usize, parent: BrowserParent) -> BrowserEncounter {
    BrowserEncounter {
        identity: BrowserEncounterRef {
            scope: scope(profile),
            visit_id: id.to_string(),
        },
        parent,
        url: format!("https://example.org/{}", id % 17),
        title: None,
        raw_transition: "link".into(),
        at_ms: 1_000 + id as u64,
        original_unix_micros: None,
        source_is_local: None,
        persona: "persona:a".into(),
        acquisition_device: "device:a".into(),
        intake_at_ms: 2_000,
    }
}

fn history(draws: &mut Draws, visits: usize) -> Vec<BrowserEncounter> {
    let mut history: Vec<_> = (0..visits)
        .map(|id| {
            let visit_id = draws.below(visits + 5).to_string();
            let parent = match draws.below(5) {
                0 => BrowserParent::Root,
                1 => BrowserParent::OutsideRange { visit_id },
                _ => BrowserParent::Visit { visit_id },
            };
            visit(id, draws.below(2), parent)
        })
        .collect();
    for at in (1..history.len()).rev() {
        history.swap(at, draws.below(at + 1));
    }
    history
}

#[derive(Default)]
struct EveryPass {
    known: Vec<BrowserEncounterRef>,
    pending: Vec<BrowserEncounter>,
}

impl EveryPass {
    fn resolve(&mut self) -> Vec<BrowserEncounter> {
        let mut admitted = Vec::new();
        loop {
            let before = admitted.len();
            for visit in std::mem::take(&mut self.pending) {
                if parent_ref(&visit).is_none_or(|parent| self.known.contains(&parent)) {
                    self.known.push(visit.identity.clone());
                    admitted.push(visit);
                } else {
                    self.pending.push(visit);
                }
            }
            if admitted.len() == before {
                return admitted;
            }
        }
    }
}

#[test]
fn visits_are_admitted_in_the_order_repeated_passes_over_all_of_them_give() {
    for seed in 0..60 {
        let mut draws = Draws(seed);
        let history = history(&mut draws, 120);
        let mut plain = EveryPass::default();
        let mut live = BrowserEncounters::default();
        let mut rest = history.as_slice();
        while !rest.is_empty() {
            let (batch, later) = rest.split_at((1 + draws.below(30)).min(rest.len()));
            for visit in batch {
                assert_eq!(live.receive(visit.clone(), usize::MAX), Ok(true));
                assert_eq!(live.receive(visit.clone(), usize::MAX), Ok(false));
                plain.pending.push(visit.clone());
            }
            if draws.below(4) == 0 {
                live = BrowserEncounters::from_ledger(live.to_ledger());
            }
            assert_eq!(live.resolve(), plain.resolve(), "seed {seed}");
            assert_eq!(live.pending, plain.pending, "seed {seed}");
            assert!(live.resolve().is_empty());
            rest = later;
            let received = history.len() - rest.len();
            for (at, visit) in history.iter().enumerate() {
                let held = live.encounter(&visit.identity);
                assert_eq!(held, (at < received).then_some(visit), "seed {seed}");
            }
            assert_eq!(live.len(), received);
        }
    }
}

#[test]
fn a_parent_that_arrives_last_admits_everything_waiting_for_it() {
    let link = |id: usize| BrowserParent::Visit {
        visit_id: id.to_string(),
    };
    let mut live = BrowserEncounters::default();
    for id in (1..200).rev() {
        live.receive(visit(id, 0, link(id - 1)), usize::MAX).unwrap();
        assert!(live.resolve().is_empty());
    }
    live.receive(visit(0, 0, BrowserParent::Root), usize::MAX)
        .unwrap();
    let admitted: Vec<_> = live
        .resolve()
        .into_iter()
        .map(|visit| visit.at_ms - 1_000)
        .collect();
    assert_eq!(admitted, (0..200).collect::<Vec<u64>>());
    assert!(live.pending.is_empty() && live.waiting.is_empty() && live.awaited.is_empty());
}
