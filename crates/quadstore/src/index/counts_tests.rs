use std::collections::BTreeMap;

use super::QuadIndex;
use crate::tests::{NAMED, bind, dataset, id};
use crate::{Graphs, Place, Quad, QuadMeta, TermId, View};

fn at(quad: &Quad, place: Place) -> TermId {
    match place {
        Place::Subject => quad.subject,
        Place::Predicate => quad.predicate,
        Place::Object => quad.object,
        Place::Graph => quad.graph,
    }
}

/// How many of the shapes and places are counted, after a comparison of each with the quads themselves.
fn counted(index: &QuadIndex, probe: &Quad, graphs: Graphs, view: View) -> usize {
    let mut counted = 0;
    for shape in 0..8 {
        let (s, p, o, _) = bind(shape, probe);
        let quads: Vec<_> = index.pattern(s, p, o, graphs, view).collect();
        assert_eq!(
            index.pattern(s, p, o, graphs, view).count(),
            quads.len(),
            "shape {shape:03b} {graphs:?} {view:?}"
        );
        let mut some = index.pattern(s, p, o, graphs, view);
        let read = some.by_ref().take(300).fold(0, |read, _| read + 1);
        assert_eq!(read + some.count(), quads.len());
        for place in [
            Place::Subject,
            Place::Predicate,
            Place::Object,
            Place::Graph,
        ] {
            let Some(counts) = index.counts(s, p, o, graphs, place, view) else {
                continue;
            };
            let mut expected = BTreeMap::new();
            for (quad, _) in &quads {
                *expected.entry(at(quad, place)).or_insert(0) += 1;
            }
            assert!(
                counts.eq(expected),
                "shape {shape:03b} {place:?} {graphs:?} {view:?}"
            );
            counted += 1;
        }
    }
    counted
}

#[test]
fn counts_are_those_of_the_quads() {
    let mixed = dataset(4_000, 40);
    // Most blocks of these say nothing but that their quads are held.
    let mut plain = dataset(20_000, 700);
    for (quad, meta) in &mut plain {
        if quad.subject.as_u32() % 40 != 0 {
            *meta = QuadMeta::HELD;
        }
    }
    for rows in [mixed, plain] {
        let index = QuadIndex::build(rows.iter().copied());
        for (probe, _) in rows.iter().step_by(rows.len() / 20) {
            for view in [View::Live, View::History] {
                let default = Graphs::One(TermId::DEFAULT_GRAPH);
                let named = Graphs::One(id(NAMED[0]));
                assert_eq!(counted(&index, probe, named, view), 9);
                assert_eq!(counted(&index, probe, default, view), 10);
                assert_eq!(counted(&index, probe, Graphs::Named, view), 11);
                assert_eq!(counted(&index, probe, Graphs::All, view), 0);
            }
        }
    }
    let empty = QuadIndex::build([]);
    let counts = empty.counts(None, None, None, Graphs::Named, Place::Graph, View::Live);
    assert_eq!(counts.map(Iterator::count), Some(0));
}

/// Its held row can end a block, and a withdrawn one begin the next.
#[test]
fn a_quad_with_rows_in_two_blocks_is_counted_once() {
    let at = |raw| Quad::in_default_graph(id(raw), id(7), id(9));
    let gone = QuadMeta {
        held: false,
        ..QuadMeta::HELD
    };
    let default = Graphs::One(TermId::DEFAULT_GRAPH);
    for edge in 254..=258 {
        let held = (1..=600).map(|raw| (at(raw), QuadMeta::HELD));
        let index = QuadIndex::build(held.chain([(at(edge), gone)]));
        assert_eq!(counted(&index, &at(edge), default, View::History), 10);
        let all = index.counts(None, None, None, default, Place::Predicate, View::History);
        assert!(all.unwrap().eq([(id(7), 600)]), "{edge}");
    }
}
