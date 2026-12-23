use std::collections::{HashMap, HashSet};

use crate::tests::{Pattern, bind, dataset, id};
use crate::{Estimate, Graphs, Quad, QuadIndex, QuadMeta, TermId, Terms};

fn exact(rows: &HashSet<(Quad, QuadMeta)>, (s, p, o, g): Pattern) -> Estimate {
    let found: Vec<Quad> = rows
        .iter()
        .map(|(quad, _)| *quad)
        .filter(|quad| {
            s.is_none_or(|s| s == quad.subject)
                && p.is_none_or(|p| p == quad.predicate)
                && o.is_none_or(|o| o == quad.object)
                && match g {
                    Graphs::All => true,
                    Graphs::Named => !quad.graph.is_default_graph(),
                    Graphs::One(graph) => graph == quad.graph,
                }
        })
        .collect();
    let terms = |term: fn(&Quad) -> TermId| {
        let mut counts: HashMap<TermId, usize> = HashMap::new();
        for quad in &found {
            *counts.entry(term(quad)).or_default() += 1;
        }
        let squares = counts.values().map(|count| count * count).sum::<usize>() as f64;
        Terms {
            different: counts.len(),
            alike: (squares / found.len().max(1) as f64).round() as usize,
        }
    };
    Estimate {
        rows: found.len(),
        subjects: terms(|quad| quad.subject),
        predicates: terms(|quad| quad.predicate),
        objects: terms(|quad| quad.object),
        graphs: terms(|quad| quad.graph),
    }
}

#[test]
fn estimates_are_near_the_exact_numbers() {
    let rows = dataset(20_000, 400);
    let index = QuadIndex::build(rows.iter().copied());
    let all: HashSet<_> = rows.iter().copied().collect();
    for mask in 0..16 {
        for (quad, _) in rows.iter().step_by(1_999) {
            let (s, p, o, graphs) = bind(mask, quad);
            for graphs in [graphs, Graphs::Named] {
                let pattern = (s, p, o, graphs);
                let (exact, found) = (exact(&all, pattern), index.estimate(s, p, o, graphs));
                assert_eq!(found.rows, exact.rows, "{pattern:?}");
                let numbers = |e: Estimate| {
                    [e.subjects, e.predicates, e.objects, e.graphs]
                        .map(|terms| [terms.different, terms.alike])
                };
                let both = numbers(found).into_iter().zip(numbers(exact));
                for (found, exact) in both.flat_map(|(found, exact)| found.into_iter().zip(exact)) {
                    let range = exact.div_ceil(2)..=2 * exact;
                    assert!(range.contains(&found), "{found} for {exact}: {pattern:?}");
                }
            }
        }
    }
}

#[test]
fn estimates_of_few_rows_are_exact() {
    let rows = dataset(14, 5);
    let index = QuadIndex::build(rows.iter().copied());
    let all: HashSet<_> = rows.iter().copied().collect();
    for (quad, _) in &rows {
        for mask in 0..16 {
            let (s, p, o, _) = bind(mask, quad);
            for graphs in [Graphs::One(quad.graph), Graphs::Named] {
                let pattern = (s, p, o, graphs);
                assert_eq!(index.estimate(s, p, o, graphs), exact(&all, pattern));
            }
        }
    }
    let nothing = index.estimate(Some(id(999_999)), None, None, Graphs::All);
    assert_eq!(nothing, Estimate::default());
    assert_eq!(
        QuadIndex::default().estimate(None, None, None, Graphs::All),
        nothing
    );
}
