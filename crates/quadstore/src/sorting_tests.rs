use std::sync::atomic::{AtomicUsize, Ordering};

use crate::sorting::Sorting;
use crate::tests::Rng;
use crate::{Quad, QuadIndexBuilder, QuadMeta, TermId};

fn rows(rng: &mut Rng, count: u32) -> Vec<[u32; 4]> {
    // Few values, more than one pass sorts by, the highest there are, and only one.
    let spread = [7, 5_000, u32::MAX][rng.next(3) as usize];
    let lowest = [0, u32::MAX - 9][rng.next(2) as usize];
    let row = |_| {
        [
            rng.next(spread),
            lowest + rng.next(9),
            rng.next(3_000) << 11,
            5,
        ]
    };
    (0..count).map(row).collect()
}

#[test]
fn rows_get_the_order_that_comparing_them_gives() {
    let mut rng = Rng(5);
    for count in [0, 1, 49, 50, 51, 1_000, 20_000] {
        for _ in 0..6 {
            let mut sorting = Sorting::new(rows(&mut rng, count));
            let mut expected = sorting.rows.clone();
            let all = [[0, 1, 2, 3], [2, 0, 1, 3], [3, 1, 2, 0]];
            for (columns, sorted) in all.into_iter().zip([0, 3, 2]) {
                expected.sort_by_key(|row| columns.map(|column| row[column]));
                sorting
                    .by(&columns, sorted, &|| false)
                    .expect("nothing stops it");
                assert_eq!(sorting.rows, expected, "{count} rows by {columns:?}");
            }
        }
    }
}

#[test]
fn a_builder_gives_up_wherever_it_is_told_to() {
    let mut rng = Rng(6);
    let mut builder = || {
        let mut builder = QuadIndexBuilder::default();
        for at in 0..300 {
            let mut id = |most| TermId::from_u32(1 + rng.next(most)).expect("an id");
            let mut quad = Quad::in_default_graph(id(90), id(5), id(90));
            if at % 3 != 0 {
                quad.graph = id(4);
            }
            builder.push(&quad, &QuadMeta::HELD);
        }
        assert_eq!(builder.len(), 300);
        builder
    };
    let asked = AtomicUsize::new(0);
    let index = builder().finish_unless(&|| {
        asked.fetch_add(1, Ordering::Relaxed);
        false
    });
    assert!(index.is_some());
    let times = asked.into_inner();
    assert!(times > 100, "asked {times} times");
    for most in 0..times {
        let asked = AtomicUsize::new(0);
        let stop = || asked.fetch_add(1, Ordering::Relaxed) == most;
        assert!(
            builder().finish_unless(&stop).is_none(),
            "{most} of {times}"
        );
    }
}
