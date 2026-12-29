use super::*;

fn install(before: &SourceSnapshot, edits: Vec<TextEdit>) -> CommittedEdit {
    let proposal = before.propose(edits).unwrap();
    let candidate = proposal
        .application(before.stamp(), before.source())
        .unwrap();
    proposal
        .committed(SourceSnapshot::capture(
            candidate.receipt.result,
            &candidate.text,
        ))
        .unwrap()
}

#[test]
fn explicit_refresh_checks_each_step_preserves_original_and_maps_utf8() {
    let original = SourceSnapshot::capture(stamp(), "ab雪cd");
    let pending = original.propose(vec![edit(2, 5, "rain")]).unwrap();
    let first = install(
        &original,
        vec![edit(0, 1, "😀"), edit(2, 2, "["), edit(5, 5, "]")],
    );
    let last = install(first.after(), vec![edit(4, 5, "")]);
    let current = last.after().clone();
    assert_eq!(
        pending.application(current.stamp(), current.source()),
        Err(EditError::StaleRevision)
    );
    assert!(
        pending
            .refresh(std::slice::from_ref(&last), &current)
            .is_err()
    );
    let history = [first, last];
    let new = pending.refresh(&history, &current).unwrap();
    assert_eq!(pending.preview(), "abraincd");
    assert_eq!(new.preview(), "😀[rain]cd");
    assert_eq!(new.base(), current.stamp());
    let mut other = current.stamp().clone();
    other.instance += 1;
    for wrong in [
        SourceSnapshot::capture(other, current.source()),
        SourceSnapshot::capture(current.stamp().clone(), "wrong"),
    ] {
        assert!(pending.refresh(&history, &wrong).is_err());
    }
}

#[test]
fn cannot_recover_continuity_from_undo_an_insert_tie_or_a_wrong_after_image() {
    let original = SourceSnapshot::capture(stamp(), "abc");
    let pending = original.propose(vec![edit(1, 2, "!")]).unwrap();
    let first = install(&original, vec![edit(1, 2, "x")]);
    let last = install(first.after(), vec![edit(1, 2, "b")]);
    let current = last.after().clone();
    assert_eq!(
        pending.refresh(&[first, last], &current).unwrap_err(),
        RefreshError::Touched
    );
    let insertion = original.propose(vec![edit(1, 1, "!")]).unwrap();
    let tie = install(&original, vec![edit(1, 1, "?")]);
    assert_eq!(
        insertion
            .refresh(std::slice::from_ref(&tie), tie.after())
            .unwrap_err(),
        RefreshError::Touched
    );
    assert_eq!(
        insertion.committed(tie.after().clone()).unwrap_err(),
        EditError::SourceChanged
    );
}
