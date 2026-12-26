use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::tests::{ABSENT, NAMED, Pattern, Rng, bind, id};
use super::{Graphs, Place, Quad, QuadIndex, QuadMeta, TermId, View};

const VIEWS: [View; 3] = [View::Live, View::History, View::Combined];

/// What an index has to have: held and withdrawn rows, and derived quads.
#[derive(Clone, Default)]
struct Model {
    rows: HashSet<(Quad, QuadMeta)>,
    derived: BTreeSet<Quad>,
}

impl Model {
    fn is_held(&self, quad: &Quad) -> bool {
        let mut rows = self.rows.iter();
        rows.any(|(other, meta)| other == quad && meta.held)
    }

    fn derive(&mut self, added: &[Quad], removed: &[Quad]) {
        for quad in removed {
            self.derived.remove(quad);
        }
        let new: Vec<_> = added.iter().filter(|quad| !self.is_held(quad)).collect();
        self.derived.extend(new);
    }

    /// Every quad that a view shows, and whether it is held.
    fn shown(&self, view: View) -> BTreeMap<Quad, bool> {
        let mut shown = BTreeMap::new();
        for (quad, meta) in &self.rows {
            if view.admits(meta) {
                *shown.entry(*quad).or_default() |= meta.held;
            }
        }
        if view == View::Combined {
            shown.extend(self.derived.iter().map(|quad| (*quad, false)));
        }
        shown
    }
}

fn fits(quad: &Quad, (s, p, o, graphs): Pattern) -> bool {
    s.is_none_or(|s| s == quad.subject)
        && p.is_none_or(|p| p == quad.predicate)
        && o.is_none_or(|o| o == quad.object)
        && match graphs {
            Graphs::All => true,
            Graphs::Named => !quad.graph.is_default_graph(),
            Graphs::One(graph) => graph == quad.graph,
        }
}

fn check(index: &QuadIndex, model: &Model, probes: &[Quad], context: &str) {
    assert_eq!(
        index.len(),
        model.rows.len() + model.derived.len(),
        "{context}"
    );
    // A large model is asked for some of the shapes with each quad.
    let every = if model.rows.len() > 200 { 7 } else { 1 };
    for view in VIEWS {
        let shown = model.shown(view);
        let graphs: BTreeSet<_> = shown.keys().map(|quad| quad.graph).collect();
        let names = graphs.iter().filter(|graph| !graph.is_default_graph());
        assert!(
            index.graph_names(view).eq(names.copied()),
            "{context}: {view:?}"
        );
        for graph in NAMED.map(id).into_iter().chain([id(ABSENT)]) {
            assert_eq!(index.contains_graph(graph, view), graphs.contains(&graph));
        }
        for (at, probe) in probes.iter().enumerate() {
            for shape in (0..24).skip(at % every).step_by(every) {
                let (s, p, o, mut graphs) = bind(shape % 16, probe);
                if shape >= 16 {
                    graphs = Graphs::Named;
                }
                let pattern = (s, p, o, graphs);
                let context = format!("{context}: {pattern:?} {view:?}");
                let found: Vec<_> = index.pattern(s, p, o, graphs, view).collect();
                assert_eq!(
                    index.pattern(s, p, o, graphs, view).count(),
                    found.len(),
                    "{context}"
                );
                let by_quad: BTreeMap<_, _> = found
                    .iter()
                    .map(|(quad, meta)| (*quad, meta.held))
                    .collect();
                assert_eq!(by_quad.len(), found.len(), "a quad came twice: {context}");
                let expected = shown.iter().filter(|(quad, _)| fits(quad, pattern));
                let expected: BTreeMap<_, _> =
                    expected.map(|(quad, held)| (*quad, *held)).collect();
                assert_eq!(by_quad, expected, "{context}");
                let mut objects = BTreeMap::new();
                for quad in expected.keys() {
                    *objects.entry(quad.object).or_insert(0) += 1;
                }
                if let Some(counts) = index.counts(s, p, o, graphs, Place::Object, view) {
                    assert!(counts.eq(objects), "{context}");
                }
            }
        }
    }
    for quad in probes {
        assert_eq!(index.is_derived(quad), model.derived.contains(quad));
    }
}

fn quad(rng: &mut Rng, nodes: u32) -> Quad {
    let graph = match rng.next(4) {
        0 | 1 => TermId::DEFAULT_GRAPH,
        pick => id(NAMED[pick as usize]),
    };
    Quad {
        subject: id(1 + rng.next(nodes)),
        predicate: id(1_000 + rng.next(2)),
        object: id(1 + rng.next(nodes)),
        graph,
    }
}

/// Most rows say no more than whether they are held, and with some seeds all are.
fn row(rng: &mut Rng, nodes: u32, seed: u64) -> (Quad, QuadMeta) {
    let meta = QuadMeta {
        held: rng.next(4) != 0 || seed.is_multiple_of(4),
        asserter: (rng.next(20) == 0).then(|| id(2_000)),
        statement: None,
    };
    (quad(rng, nodes), meta)
}

#[test]
fn derived_quads_are_only_in_the_combined_view() {
    for seed in 1..=30_u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let nodes = [3, 6, 30][seed as usize % 3];
        let most = [6, 40, 900][seed as usize % 3];
        let start = (0..rng.next(most)).map(|_| row(&mut rng, nodes, seed));
        let start: Vec<_> = start.collect();
        let mut model = Model::default();
        model.rows.extend(start.iter().copied());
        let mut index = QuadIndex::build(start);
        for step in 0..12 {
            let mut some = |most: u32| -> Vec<Quad> {
                (0..rng.next(most)).map(|_| quad(&mut rng, nodes)).collect()
            };
            // Fewer and more than are added in another way.
            let (added, mut removed) = (some(most), some(most / 2));
            removed.extend(model.derived.iter().step_by(3));
            let before = (index.clone(), model.clone());
            match step % 4 {
                0 | 1 => {
                    index.derive(added.iter().copied(), removed.iter().copied());
                    model.derive(&added, &removed);
                }
                2 => {
                    // One that comes as withdrawn can still be derived.
                    let held = |quad: &Quad| quad.object != id(2);
                    let rows = added.iter().map(|quad| {
                        let held = held(quad);
                        (
                            *quad,
                            QuadMeta {
                                held,
                                ..QuadMeta::HELD
                            },
                        )
                    });
                    let taken: Vec<_> = model.rows.iter().copied().take(3).collect();
                    index.apply(rows.clone(), [], taken.iter().copied());
                    for row in &taken {
                        model.rows.remove(row);
                    }
                    model.rows.extend(rows);
                    for quad in added.iter().filter(|quad| held(quad)) {
                        model.derived.remove(quad);
                    }
                }
                _ if step == 11 || seed % 5 == 0 => {
                    index.clear_derived();
                    model.derived.clear();
                }
                _ => {
                    let held = model.rows.iter().filter(|(_, meta)| meta.held);
                    let gone: Vec<_> = held.copied().take(4).collect();
                    index.apply([], gone.iter().copied(), []);
                    for (quad, meta) in gone {
                        model.rows.remove(&(quad, meta));
                        let held = false;
                        model.rows.insert((quad, QuadMeta { held, ..meta }));
                    }
                }
            }
            let mut probes: Vec<_> = (0..3).map(|_| quad(&mut rng, nodes)).collect();
            probes.extend(added.iter().chain(&removed).step_by(200));
            probes.extend(model.derived.iter().step_by(400));
            let context = format!("seed {seed}, step {step}");
            check(&index, &model, &probes, &context);
            check(&before.0, &before.1, &probes[..1], "a copy stays as it was");
        }
        assert_eq!(index.len(), model.rows.len());
    }
}

/// As a rule about every subject does it: one held and one derived quad for each, in blocks and groups of both.
#[test]
fn many_derived_quads_come_between_the_held_ones() {
    let kind = |subject: u32, object: u32, graph| Quad {
        subject: id(subject),
        predicate: id(9),
        object: id(object),
        graph,
    };
    for graph in [TermId::DEFAULT_GRAPH, id(NAMED[1])] {
        let held = (1..=30_000).map(|at| (kind(at, 5 + at % 2 * 2, graph), QuadMeta::HELD));
        let mut index = QuadIndex::build(held);
        // Every third one is held already.
        let derived = |at: u32| kind(at, [5, 6, 7][at as usize % 3], graph);
        let new =
            (1..=30_000).filter(|&at| derived(at).object != kind(at, 5 + at % 2 * 2, graph).object);
        let new = new.count();
        index.derive((1..=30_000).map(derived), []);
        assert_eq!(index.len(), 30_000 + new);
        index.derive((1..=30_000).map(derived), []);
        assert_eq!(index.len(), 30_000 + new);
        let count = |index: &QuadIndex, object, view| {
            let graphs = Graphs::One(graph);
            index.pattern(None, None, object, graphs, view).count()
        };
        assert_eq!(count(&index, None, View::Live), 30_000);
        assert_eq!(count(&index, None, View::History), 30_000);
        assert_eq!(count(&index, None, View::Combined), 30_000 + new);
        assert_eq!(count(&index, Some(id(6)), View::Combined), 10_000);
        assert_eq!(count(&index, Some(id(6)), View::Live), 0);
        let read = index.pattern(None, None, None, Graphs::All, View::Combined);
        let read: BTreeMap<_, _> = read.map(|(quad, meta)| (quad, meta.held)).collect();
        assert_eq!(read.len(), 30_000 + new);
        assert_eq!(read.values().filter(|held| !**held).count(), new);
        let all = index.clone();
        index.clear_derived();
        assert_eq!(index.len(), 30_000);
        assert_eq!(count(&index, None, View::Combined), 30_000);
        assert_eq!(count(&all, None, View::Combined), 30_000 + new);
    }
}

#[test]
fn a_graph_is_named_as_long_as_something_is_derived_in_it() {
    let graphs = [3_000, 3_001, 3_002].map(id);
    let quads = |graph: TermId, count: u32| {
        (1..=count).map(move |raw| Quad {
            subject: id(raw),
            predicate: id(7),
            object: id(9),
            graph,
        })
    };
    // Few and many are added in different ways.
    for count in [1, 40] {
        let mut index =
            QuadIndex::build([(Quad::in_default_graph(id(1), id(7), id(9)), QuadMeta::HELD)]);
        index.derive(graphs.into_iter().flat_map(|graph| quads(graph, count)), []);
        for left in (0..3).rev() {
            let names = |view| index.graph_names(view).collect::<Vec<_>>();
            assert_eq!(names(View::Combined), graphs[..=left]);
            assert!(names(View::Live).is_empty());
            assert!(!index.contains_graph(graphs[0], View::History));
            index.derive([], quads(graphs[left], count));
        }
        assert_eq!(index.len(), 1);
    }
}

/// So many that their counts take several blocks.
#[test]
fn many_graphs_are_named_as_long_as_they_have_a_row() {
    let rows = |raw: u32| {
        (3_000..4_500).map(move |graph| Quad {
            subject: id(raw),
            predicate: id(7),
            object: id(9),
            graph: id(graph),
        })
    };
    let held = |raw: u32| rows(raw).map(|quad| (quad, QuadMeta::HELD));
    let mut index = QuadIndex::build((1..=3).flat_map(held));
    index.derive(rows(4), []);
    let all: Vec<_> = (3_000..4_500).map(id).collect();
    for (raw, at_once, live) in [(1, 1_500, &all[..]), (2, 7, &all), (3, 1_500, &[])] {
        for gone in held(raw).collect::<Vec<_>>().chunks(at_once) {
            index.apply([], [], gone.iter().copied());
        }
        assert!(index.graph_names(View::Live).eq(live.iter().copied()));
        assert!(index.graph_names(View::Combined).eq(all.iter().copied()));
    }
    index.derive([], rows(4));
    assert!(index.graph_names(View::Combined).next().is_none());
}

/// The rows of one quad are next to each other, and can be on two sides of the end of a block.
#[test]
fn a_withdrawn_quad_that_is_derived_is_read_once() {
    let gone = QuadMeta {
        held: false,
        ..QuadMeta::HELD
    };
    let at = |raw| Quad::in_default_graph(id(raw), id(7), id(raw));
    for edge in [254, 255, 256, 257, 300] {
        for bare in [true, false] {
            let someone = (!bare).then(|| id(8));
            let meta = QuadMeta {
                asserter: someone,
                ..gone
            };
            let rows = (1..=600).filter(|&raw| raw != edge);
            let rows = rows.map(|raw| (at(raw), QuadMeta::HELD));
            let mut index = QuadIndex::build(rows.chain([(at(edge), meta)]));
            index.derive([at(edge)], []);
            for (view, quads, shown) in [
                (View::Live, 599, None),
                (View::History, 600, Some(meta)),
                (View::Combined, 600, Some(gone)),
            ] {
                let found: Vec<_> = index.pattern(None, None, None, Graphs::All, view).collect();
                assert_eq!(found.len(), quads, "{edge} {view:?}");
                let there = found.iter().find(|(quad, _)| *quad == at(edge));
                assert_eq!(there.map(|(_, meta)| *meta), shown, "{edge} {view:?}");
                let count = index.pattern(None, None, None, Graphs::All, view).count();
                assert_eq!(count, quads);
            }
        }
    }
}
