use std::collections::BTreeSet;

use crate::block::{BLOCK, Row};
use crate::sorted::Sorted;
use crate::tests::Rng;

fn all<const W: usize>(sorted: &Sorted<W>) -> Vec<Row<W>> {
    sorted.rows(sorted.span(&[])).collect()
}

/// A row in which some columns have few values and others have many.
fn row(rng: &mut Rng, spread: u32) -> Row<4> {
    let high = if rng.next(50) == 0 { u32::MAX - 9 } else { 0 };
    [
        rng.next(spread),
        rng.next(3),
        high + rng.next(9),
        rng.next(2),
    ]
}

fn assert_same(sorted: &Sorted<4>, model: &BTreeSet<Row<4>>, rng: &mut Rng, context: &str) {
    sorted.check();
    assert_eq!(sorted.len(), model.len(), "{context}");
    assert_eq!(sorted.span(&[]).rows, model.len(), "{context}");
    assert!(all(sorted).iter().eq(model), "{context}");
    let mut probes: Vec<Row<4>> = (0..40).map(|_| row(rng, 60)).collect();
    probes.extend(model.iter().step_by(model.len() / 40 + 1));
    for probe in probes {
        assert_eq!(
            sorted.contains(&probe),
            model.contains(&probe),
            "{context}: {probe:?}"
        );
        for length in 1..=4 {
            let prefix = &probe[..length];
            let [mut from, mut to] = [[0; 4], [u32::MAX; 4]];
            from[..length].copy_from_slice(prefix);
            to[..length].copy_from_slice(prefix);
            let expected = model.range(from..=to);
            let span = sorted.span(prefix);
            assert_eq!(span.rows, expected.clone().count(), "{context}: {prefix:?}");
            assert!(sorted.rows(span).eq(expected.copied()));
        }
    }
}

#[test]
fn changed_rows_are_those_of_a_set() {
    for seed in 1..=12_u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let spread = [4, 60, 5_000][seed as usize % 3];
        let start = [0, 1, BLOCK as u32, 3_000, 70_000][seed as usize % 5];
        let mut model: BTreeSet<_> = (0..start).map(|_| row(&mut rng, spread)).collect();
        let rows: Vec<_> = model.iter().copied().collect();
        let mut sorted = Sorted::new(rows.len(), |at| rows[at]);
        for step in 0..12 {
            // It grows, and then it shrinks to nothing.
            let most = [3, 300, 9_000][rng.next(3) as usize];
            let size = 1 + rng.next(most);
            let mut changes = BTreeSet::new();
            if step < 7 {
                changes.extend((0..size).map(|_| row(&mut rng, spread)));
            } else {
                let every = 1 + rng.next(4) as usize * usize::from(step != 11);
                changes.extend(
                    model
                        .iter()
                        .skip(rng.next(9) as usize)
                        .step_by(every)
                        .copied(),
                );
                if step == 11 {
                    changes.clone_from(&model);
                }
            }
            let changes: Vec<_> = changes
                .into_iter()
                .map(|row| (row, !model.contains(&row)))
                .collect();
            let before = sorted.clone();
            let mut at_once = sorted.clone();
            let old = model.clone();
            for (row, there) in &changes {
                assert!(if *there {
                    model.insert(*row)
                } else {
                    model.remove(row)
                });
            }
            sorted.change(&changes);
            at_once.change_many(changes.len(), |at| changes[at]);
            let context = format!("seed {seed}, step {step}");
            for sorted in [&sorted, &at_once] {
                assert_same(sorted, &model, &mut rng, &context);
            }
            if step % 3 == 0 {
                sorted = at_once;
            }
            assert!(all(&before).iter().eq(&old), "a copy stays as it was");
        }
        assert_eq!(sorted.len(), 0);
    }
}

#[test]
fn single_changes_keep_the_blocks_filled() {
    let mut rng = Rng(77);
    let mut sorted = Sorted::<4>::default();
    let mut model = BTreeSet::new();
    for step in 0..60_000 {
        let row = row(&mut rng, 40_000);
        if model.insert(row) {
            sorted.change(&[(row, true)]);
        }
        if step > 40_000 {
            for _ in 0..3 {
                let from = [rng.next(40_000), 0, 0, 0];
                let Some(&row) = model.range(from..).next() else {
                    continue;
                };
                model.remove(&row);
                sorted.change(&[(row, false)]);
            }
        }
        if step % 20_000 == 0 || step == 59_999 {
            assert_same(&sorted, &model, &mut rng, &format!("step {step}"));
        }
    }
}

/// Rows of which very many fall between two others.
#[test]
fn many_rows_can_come_between_two() {
    let old: Vec<_> = (0..40_000_u32)
        .map(|at| [at / 20_000 * 2, at, 0, 0])
        .collect();
    for count in [4_095, 4_096, 4_097, 30_000] {
        for first in [0, 1, 2, 3] {
            let mut sorted = Sorted::new(old.len(), |at| old[at]);
            sorted.change_many(count, |at| ([first, 40_000 + at as u32, 0, 0], true));
            let mut model: BTreeSet<_> = old.iter().copied().collect();
            model.extend((0..count as u32).map(|at| [first, 40_000 + at, 0, 0]));
            assert_same(&sorted, &model, &mut Rng(9), &format!("{count} at {first}"));
            sorted.change_many(count, |at| ([first, 40_000 + at as u32, 0, 0], false));
            sorted.check();
            assert_eq!(all(&sorted), old);
        }
    }
}

#[test]
fn rows_with_a_value_are_taken_out() {
    let mut rng = Rng(21);
    for (count, spread) in [(0, 9), (1, 9), (500, 60), (40_000, 5_000)] {
        // The second column has 0 to 2, and few of the first blocks have a 2.
        let model: BTreeSet<_> = (0..count)
            .map(|_| row(&mut rng, spread))
            .filter(|row| row[1] != 2 || row[0] > spread / 2)
            .collect();
        let rows: Vec<_> = model.iter().copied().collect();
        for value in 0..4 {
            let mut sorted = Sorted::new(rows.len(), |at| rows[at]);
            sorted.take_out(1, value);
            let left = model.iter().filter(|row| row[1] != value).copied();
            assert_same(&sorted, &left.collect(), &mut rng, &format!("{value}"));
        }
    }
}

#[test]
fn a_finder_finds_the_first_row_wherever_it_was_before() {
    let mut rng = Rng(22);
    for count in [0, 1, 255, 256, 257, 40_000] {
        let model: BTreeSet<_> = (0..count).map(|_| row(&mut rng, 5_000)).collect();
        let rows: Vec<_> = model.iter().copied().collect();
        let sorted = Sorted::new(rows.len(), |at| rows[at]);
        let mut finder = sorted.finder();
        let mut probes: Vec<_> = (0..3_000).map(|_| row(&mut rng, 5_000)).collect();
        probes.extend(rows.iter().step_by(rows.len() / 1_000 + 1));
        for in_order in [false, true] {
            for probe in &probes {
                let prefix = &probe[..1 + rng.next(4) as usize];
                let mut from = [0; 4];
                from[..prefix.len()].copy_from_slice(prefix);
                let first = model.range(from..).next();
                let first = first.filter(|row| row.starts_with(prefix)).copied();
                assert_eq!(finder.first(prefix), first, "{in_order} {prefix:?}");
            }
            probes.sort_unstable();
        }
    }
}

#[test]
fn values_as_far_apart_as_they_get_come_back() {
    let rows = [
        [0, u32::MAX, 0, 0],
        [1, 0, u32::MAX, 1],
        [u32::MAX, 0, 0, u32::MAX],
        [u32::MAX, u32::MAX, u32::MAX, u32::MAX],
    ];
    let sorted = Sorted::new(rows.len(), |at| rows[at]);
    assert_eq!(all(&sorted), rows);
    for row in rows {
        assert!(sorted.contains(&row));
    }
    assert_eq!(sorted.span(&[u32::MAX]).rows, 2);
}
