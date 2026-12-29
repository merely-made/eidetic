use super::*;
use crate::{grant::*, parts::*};

const LIMITS: Limits = Limits {
    windows: 2,
    read_bytes: 20,
    operations: 4,
    write_bytes: 9,
};
const SNOW: Span = Span {
    window: 0,
    start: 0,
    end: 3,
};

fn grant() -> Grant {
    Grant::open(
        SourceSnapshot::capture(stamp(), "hidden:雪 x"),
        Access::Selected(vec![7..10, 11..12]),
        LIMITS,
    )
    .unwrap()
}

fn submit(ops: Vec<Operation>) -> Result<Proposal, Denied> {
    let g = grant();
    let id = g.invocation();
    g.propose(id, ops)
}

fn commit(ops: Vec<Operation>) -> CommittedEdit {
    let p = submit(ops).unwrap();
    let app = p.application(&stamp(), "hidden:雪 x").unwrap();
    p.committed(SourceSnapshot::capture(app.receipt.result, &app.text))
        .unwrap()
}

#[test]
fn isolated_windows_and_checked_relative_boundaries() {
    let first = grant();
    assert_eq!(first.windows().collect::<Vec<_>>(), ["雪", "x"]);
    assert_eq!(
        grant().propose(first.invocation(), vec![]).unwrap_err(),
        Denied::Expired
    );
    for span in [
        Span { end: 4, ..SNOW },
        Span { window: 2, ..SNOW },
        Span { end: 2, ..SNOW },
        Span {
            end: u64::MAX,
            ..SNOW
        },
    ] {
        assert_eq!(
            submit(vec![Operation::Replace(span, ".".into())]).unwrap_err(),
            Denied::Outside
        );
    }
    assert_eq!(
        submit(vec![Operation::Replace(SNOW, "0123456789".into())]).unwrap_err(),
        Denied::Budget
    );
    assert_eq!(
        submit(vec![Operation::Replace(SNOW, "sun".into())])
            .unwrap()
            .preview(),
        "hidden:sun x"
    );
    let base = SourceSnapshot::capture(stamp(), "hidden:雪 x");
    assert!(
        Grant::open(
            base.clone(),
            Access::WholeDocument,
            Limits {
                read_bytes: 3,
                ..LIMITS
            }
        )
        .is_err()
    );
    assert!(Grant::open(base.clone(), Access::Selected(vec![0..4, 3..7]), LIMITS).is_err());
    assert_eq!(
        Grant::open(base, Access::WholeDocument, LIMITS)
            .unwrap()
            .windows()
            .next(),
        Some("hidden:雪 x")
    );
}

#[test]
fn verified_moves_keep_identity_and_copies_never_steal_it() {
    let moved = commit(vec![Operation::Move(SNOW, 1, 1)]);
    assert_eq!(moved.after().source(), "hidden: x雪");
    assert_eq!(moved.track(7..10).original, Continuity::Moved(9..12));
    let copied = commit(vec![
        Operation::Copy(SNOW, 1, 1),
        Operation::Replace(SNOW, "sun".into()),
    ]);
    let surviving = copied.track(7..10);
    assert_eq!(surviving.original, Continuity::Detached);
    assert_eq!(surviving.copies.len(), 1);
    assert_eq!(surviving.copies[0], 12..15);
    assert_eq!(copied.track(11..12).original, Continuity::Untouched(11..12));
    let pin = Pin {
        edition: 1,
        selector: 7..10,
    };
    let part = Part {
        id: 1,
        original: pin.clone(),
        reason: Retention::Reference,
        derived_from: None,
    };
    assert!(part.derive(1, pin.clone(), Retention::Keep).is_none());
    let derived = part
        .derive(
            2,
            Pin {
                edition: 2,
                selector: 12..15,
            },
            Retention::Named("snow".into()),
        )
        .unwrap();
    assert_eq!(derived.derived_from, Some(1));
    assert_eq!(part.original, pin);
}

#[test]
fn refreshing_a_copy_also_checks_its_read_dependency() {
    let p = submit(vec![Operation::Copy(SNOW, 1, 1)]).unwrap();
    let touched = commit(vec![Operation::Replace(SNOW, "sun".into())]);
    assert_eq!(
        p.refresh(std::slice::from_ref(&touched), touched.after())
            .unwrap_err(),
        RefreshError::Touched
    );
}
