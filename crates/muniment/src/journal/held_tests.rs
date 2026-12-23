use super::super::{Journal, Seq};

fn log(entries: std::ops::Range<u32>) -> Journal<u32> {
    let mut log = Journal::new();
    for entry in entries {
        log.append(entry);
    }
    log
}

#[test]
fn a_clone_and_its_source_diverge_without_seeing_each_other() {
    let mut source = log(0..3);
    let mut draft = source.clone();
    assert_eq!(draft.append(10), Seq(3));
    assert_eq!(source.append(20), Seq(3));
    source.append(21);
    assert_eq!(draft.entries(), &[0, 1, 2, 10]);
    assert_eq!(source.entries(), &[0, 1, 2, 20, 21]);
    assert_eq!(draft.get(Seq(3)), Some(&10));
    assert_eq!(draft.get(Seq(4)), None);
    assert_eq!(source.from(Seq(2)), &[2, 20, 21]);
    assert_eq!(source.from(Seq(4)), &[21]);
    assert_eq!(source.range(Seq(1), Seq(3)), &[1, 2]);
    assert_eq!(source.replay(0, |sum, entry| sum + entry), 44);
    assert_ne!(source, draft);
}

#[test]
fn a_draft_that_replaces_its_source_settles_into_one_run() {
    let mut kept = log(0..3);
    for next in 3..6 {
        let mut draft = kept.clone();
        draft.append(next);
        kept = draft;
        kept.settle();
    }
    assert_eq!(kept, log(0..6));
    let clone = kept.clone();
    assert!(std::ptr::eq(clone.entries(), kept.entries()));
}

#[cfg(feature = "json")]
#[test]
fn an_unsettled_draft_is_written_as_the_same_journal() {
    let source = log(0..3);
    let mut draft = source.clone();
    draft.append(3);
    let written = serde_json::to_string(&draft).unwrap();
    assert_eq!(written, serde_json::to_string(&log(0..4)).unwrap());
    assert_eq!(
        serde_json::from_str::<Journal<u32>>(&written).unwrap(),
        draft
    );
}
