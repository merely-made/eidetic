use std::collections::{BTreeMap, HashSet};

use super::{Graphs, Quad, QuadIndex, QuadMeta, TermId, View};

pub(super) fn id(raw: u32) -> TermId {
    TermId::from_u32(raw).expect("non-zero")
}

pub(super) const NAMED: [u32; 4] = [100_001, 100_002, 100_003, 100_004];
const WITHDRAWN_ONLY: u32 = 100_004;
pub(super) const ABSENT: u32 = 999_999;

pub(super) struct Rng(pub(super) u64);

impl Rng {
    pub(super) fn next(&mut self, below: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        u32::try_from((self.0 >> 32) % u64::from(below)).expect("below a u32")
    }
}

pub(super) fn dataset(count: usize, nodes: u32) -> Vec<(Quad, QuadMeta)> {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut rows = Vec::with_capacity(count);
    while rows.len() < count {
        let graph = match rng.next(10) {
            0..4 => TermId::DEFAULT_GRAPH,
            pick => id(NAMED[(pick % 4) as usize]),
        };
        let object = if rng.next(2) == 0 {
            1 + rng.next(nodes)
        } else {
            200_000 + rng.next(nodes * 2)
        };
        let quad = Quad {
            subject: id(1 + rng.next(nodes)),
            predicate: id(10_000_001 + rng.next(8)),
            object: id(object),
            graph,
        };
        let meta = QuadMeta {
            held: graph != id(WITHDRAWN_ONLY) && rng.next(5) != 0,
            asserter: [None, Some(id(300_001)), Some(id(300_002))][rng.next(3) as usize],
            statement: [None, Some(id(400_000 + rng.next(9) + 1))][rng.next(2) as usize],
        };
        rows.push((quad, meta));
        if rows.len() % 7 == 0 {
            rows.push((quad, meta));
        }
        if rows.len() % 11 == 0 {
            let other = QuadMeta {
                held: graph != id(WITHDRAWN_ONLY) && !meta.held,
                asserter: Some(id(300_003)),
                statement: None,
            };
            rows.push((quad, other));
        }
    }
    rows
}

pub(super) type Pattern = (Option<TermId>, Option<TermId>, Option<TermId>, Graphs);

pub(super) fn bind(mask: u32, quad: &Quad) -> Pattern {
    (
        (mask & 1 != 0).then_some(quad.subject),
        (mask & 2 != 0).then_some(quad.predicate),
        (mask & 4 != 0).then_some(quad.object),
        if mask & 8 != 0 {
            Graphs::One(quad.graph)
        } else {
            Graphs::All
        },
    )
}

fn in_graphs(graphs: Graphs, quad: &Quad) -> bool {
    match graphs {
        Graphs::All => true,
        Graphs::Named => !quad.graph.is_default_graph(),
        Graphs::One(graph) => graph == quad.graph,
    }
}

fn brute_force(rows: &[(Quad, QuadMeta)], pattern: Pattern, view: View) -> Vec<(Quad, QuadMeta)> {
    let (s, p, o, g) = pattern;
    let mut best: BTreeMap<Quad, QuadMeta> = BTreeMap::new();
    for (quad, meta) in rows {
        let matches = s.is_none_or(|s| s == quad.subject)
            && p.is_none_or(|p| p == quad.predicate)
            && o.is_none_or(|o| o == quad.object)
            && in_graphs(g, quad);
        if !matches || !view.admits(meta) {
            continue;
        }
        best.entry(*quad)
            .and_modify(|kept| {
                if meta.rank() < kept.rank() {
                    *kept = *meta;
                }
            })
            .or_insert(*meta);
    }
    best.into_iter().collect()
}

fn read(index: &QuadIndex, pattern: Pattern, view: View) -> Vec<(Quad, QuadMeta)> {
    let (s, p, o, g) = pattern;
    let mut got: Vec<(Quad, QuadMeta)> = index.pattern(s, p, o, g, view).collect();
    let distinct: HashSet<Quad> = got.iter().map(|(quad, _)| *quad).collect();
    assert_eq!(distinct.len(), got.len(), "a quad was yielded twice");
    got.sort_by_key(|(quad, _)| *quad);
    got
}

fn sixteen_shapes_match(view: View) {
    let rows = dataset(3_000, 40);
    let index = QuadIndex::build(rows.iter().copied());
    let absent = Quad {
        subject: id(ABSENT),
        predicate: id(ABSENT),
        object: id(ABSENT),
        graph: id(ABSENT),
    };
    let mut probes: Vec<Quad> = rows.iter().step_by(97).map(|(quad, _)| *quad).collect();
    probes.push(absent);
    assert!(probes.iter().any(|quad| quad.graph.is_default_graph()));
    let mut nonempty = 0;
    for mask in 0..16 {
        for probe in &probes {
            let pattern = bind(mask, probe);
            let expected = brute_force(&rows, pattern, view);
            assert_eq!(
                read(&index, pattern, view),
                expected,
                "shape {mask:04b} {view:?}"
            );
            nonempty += usize::from(!expected.is_empty());
        }
    }
    assert!(nonempty > 16 * 20, "probes mostly hit: {nonempty}");
}

#[test]
fn sixteen_shapes_match_brute_force_live() {
    sixteen_shapes_match(View::Live);
}

#[test]
fn sixteen_shapes_match_brute_force_history() {
    sixteen_shapes_match(View::History);
}

#[test]
fn the_default_graph_can_be_read_alone() {
    let rows = dataset(3_000, 40);
    let index = QuadIndex::build(rows.iter().copied());
    let default: Vec<_> = index
        .pattern(
            None,
            None,
            None,
            Graphs::One(TermId::DEFAULT_GRAPH),
            View::History,
        )
        .collect();
    assert!(!default.is_empty());
    assert!(
        default
            .iter()
            .all(|(quad, _)| quad.graph.is_default_graph())
    );
    let named = index.pattern(None, None, None, Graphs::One(id(NAMED[0])), View::History);
    assert!(
        named
            .into_iter()
            .all(|(quad, _)| quad.graph == id(NAMED[0]))
    );
}

#[test]
fn counts_are_those_of_the_rows_and_named_graphs_can_be_read_alone() {
    let rows: HashSet<_> = dataset(3_000, 40).into_iter().collect();
    let index = QuadIndex::build(rows.iter().copied());
    for (probe, _) in dataset(40, 40) {
        for mask in 0..16 {
            let (s, p, o, g) = bind(mask, &probe);
            let fits = |quad: &Quad| {
                s.is_none_or(|s| s == quad.subject)
                    && p.is_none_or(|p| p == quad.predicate)
                    && o.is_none_or(|o| o == quad.object)
                    && in_graphs(g, quad)
            };
            let expected = rows.iter().filter(|(quad, _)| fits(quad)).count();
            assert_eq!(
                index.count(s, p, o, g),
                expected,
                "shape {mask:04b} probe {probe:?}"
            );
        }
        let (s, p, o, _) = bind(probe.object.as_u32() % 8, &probe);
        for view in [View::Live, View::History] {
            let named = index.pattern(s, p, o, Graphs::Named, view);
            let all = index.pattern(s, p, o, Graphs::All, view);
            assert!(named.eq(all.filter(|(quad, _)| !quad.graph.is_default_graph())));
        }
    }
}

#[test]
fn identical_rows_collapse_and_differing_metas_stay() {
    let quad = Quad::in_default_graph(id(1), id(2), id(3));
    let withdrawn = QuadMeta {
        held: false,
        asserter: Some(id(7)),
        statement: Some(id(9)),
    };
    let by_eight = QuadMeta {
        asserter: Some(id(8)),
        ..QuadMeta::HELD
    };
    let rows = [
        (quad, withdrawn),
        (quad, by_eight),
        (quad, withdrawn),
        (quad, QuadMeta::HELD),
    ];
    let index = QuadIndex::build(rows);
    assert_eq!(index.len(), 3);

    let live: Vec<_> = index
        .pattern(Some(id(1)), None, None, Graphs::All, View::Live)
        .collect();
    assert_eq!(
        live,
        [(quad, QuadMeta::HELD)],
        "held first, None asserter first"
    );
    let history: Vec<_> = index
        .pattern(None, None, Some(id(3)), Graphs::All, View::History)
        .collect();
    assert_eq!(history, [(quad, QuadMeta::HELD)]);

    let only_withdrawn = QuadIndex::build([(quad, withdrawn)]);
    assert_eq!(
        only_withdrawn
            .pattern(None, None, None, Graphs::All, View::Live)
            .count(),
        0
    );
    let seen: Vec<_> = only_withdrawn
        .pattern(None, None, None, Graphs::All, View::History)
        .collect();
    assert_eq!(seen, [(quad, withdrawn)]);
}

#[test]
fn a_quad_with_rows_in_two_blocks_is_read_once() {
    let quads = (1..=600).map(|raw| Quad::in_default_graph(id(raw), id(7), id(raw)));
    let two = Quad::in_default_graph(id(256), id(7), id(256));
    for graph in [TermId::DEFAULT_GRAPH, id(NAMED[0])] {
        let in_graph = |quad| Quad { graph, ..quad };
        let mut rows: Vec<_> = quads
            .clone()
            .map(|quad| (in_graph(quad), QuadMeta::HELD))
            .collect();
        let by_someone = QuadMeta {
            asserter: Some(id(8)),
            ..QuadMeta::HELD
        };
        rows.push((in_graph(two), by_someone));
        let index = QuadIndex::build(rows);
        assert_eq!(index.len(), 601);
        for (s, p, o) in [
            (None, None, None),
            (None, Some(id(7)), None),
            (Some(id(256)), None, None),
        ] {
            let found: Vec<_> = index.pattern(s, p, o, Graphs::All, View::Live).collect();
            assert_eq!(found.len(), if s.is_some() { 1 } else { 600 });
            assert!(found.contains(&(in_graph(two), QuadMeta::HELD)));
        }
    }
}

#[test]
fn graph_names_follow_the_view() {
    let rows = dataset(3_000, 40);
    let index = QuadIndex::build(rows.iter().copied());
    let history: Vec<TermId> = index.graph_names(View::History).collect();
    assert_eq!(history, NAMED.map(id));
    let live: Vec<TermId> = index.graph_names(View::Live).collect();
    assert_eq!(
        live,
        NAMED[..3].iter().map(|&raw| id(raw)).collect::<Vec<_>>()
    );

    assert!(index.contains_graph(id(NAMED[0]), View::Live));
    assert!(index.contains_graph(id(WITHDRAWN_ONLY), View::History));
    assert!(!index.contains_graph(id(WITHDRAWN_ONLY), View::Live));
    assert!(!index.contains_graph(id(ABSENT), View::History));
    assert!(!index.contains_graph(TermId::DEFAULT_GRAPH, View::History));
}

#[test]
fn an_empty_index_reads_nothing() {
    let index = QuadIndex::build([]);
    assert!(index.is_empty());
    assert_eq!(
        index
            .pattern(None, None, None, Graphs::All, View::History)
            .count(),
        0
    );
    assert_eq!(
        index
            .pattern(
                Some(id(1)),
                None,
                None,
                Graphs::One(TermId::DEFAULT_GRAPH),
                View::Live
            )
            .count(),
        0
    );
    assert_eq!(index.graph_names(View::History).count(), 0);
}

#[test]
fn eighty_thousand_quads_fit_the_budget() {
    let mut seen = HashSet::new();
    let rows: Vec<(Quad, QuadMeta)> = dataset(100_000, 10_000)
        .into_iter()
        .filter(|row| seen.insert(*row))
        .take(80_000)
        .collect();
    let index = QuadIndex::build(rows);
    assert_eq!(index.len(), 80_000);
    let bytes = index.memory_bytes();
    println!("quads::memory_bytes at {} rows: {bytes}", index.len());
    assert!(
        bytes < 10_000_000,
        "brief §4: under 10 MB at 80k quads, got {bytes}"
    );
}
