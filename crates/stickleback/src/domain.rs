use std::collections::{BTreeMap, BTreeSet};

use crate::{CausalEntry, CausalError, CausalIndex, PendingCausalOperation, causal_projection};

pub type RevisionId = [u8; 32];

pub trait DomainGrammar {
    type Line: Clone + Ord;
    type Event;
    type State;

    fn apply(
        &self,
        line: &Self::Line,
        bases: &[&Revision<Self::Line, Self::State>],
        event: &Self::Event,
    ) -> Result<Self::State, String>;
}

pub struct LineEdit<L, E> {
    pub line: L,
    pub bases: Vec<RevisionId>,
    pub event: E,
}

pub struct Revision<L, S> {
    pub id: RevisionId,
    pub line: L,
    pub state: S,
}

pub struct DomainProjection<L, S> {
    pub revisions: BTreeMap<RevisionId, Revision<L, S>>,
    pub heads: BTreeMap<L, BTreeSet<RevisionId>>,
    pub rejected: BTreeMap<RevisionId, String>,
    pub pending: Vec<PendingCausalOperation>,
}

pub fn fold_domain<G: DomainGrammar, L: Ord + Clone>(
    grammar: &G,
    entries: &[CausalEntry<L>],
    mut decode: impl FnMut(usize) -> Result<LineEdit<G::Line, G::Event>, String>,
) -> Result<DomainProjection<G::Line, G::State>, CausalError> {
    let ordered = causal_projection(entries)?;
    let history = CausalIndex::new(entries);
    let mut view = DomainProjection {
        revisions: BTreeMap::new(),
        heads: BTreeMap::new(),
        rejected: BTreeMap::new(),
        pending: ordered.pending,
    };
    for index in ordered.order {
        let id = entries[index].operation;
        let result = decode(index).and_then(|edit| {
            let mut seen = BTreeSet::new();
            let bases = edit
                .bases
                .iter()
                .map(|base| {
                    if !seen.insert(base) || !history.happens_before(*base, id) {
                        return Err(
                            "line basis is repeated or outside the observed history".to_owned()
                        );
                    }
                    view.revisions
                        .get(base)
                        .ok_or_else(|| "line basis was rejected".to_owned())
                })
                .collect::<Result<Vec<_>, _>>()?;
            let state = grammar.apply(&edit.line, &bases, &edit.event)?;
            let heads = view.heads.entry(edit.line.clone()).or_default();
            for base in &edit.bases {
                heads.remove(base);
            }
            heads.insert(id);
            view.revisions.insert(
                id,
                Revision {
                    id,
                    line: edit.line,
                    state,
                },
            );
            Ok(())
        });
        if let Err(reason) = result {
            view.rejected.insert(id, reason);
        }
    }
    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Counter;
    impl DomainGrammar for Counter {
        type Line = u8;
        type Event = i8;
        type State = i8;
        fn apply(&self, _: &u8, bases: &[&Revision<u8, i8>], change: &i8) -> Result<i8, String> {
            let value = bases.iter().map(|b| b.state).max().unwrap_or_default() + change;
            if value < 0 {
                return Err("negative value".into());
            }
            Ok(value)
        }
    }

    #[test]
    fn siblings_remain_visible_until_resolved_and_missing_history_waits() {
        let entry = |id: u8, parents: &[u8]| CausalEntry {
            operation: [id; 32],
            author: [id; 32],
            log_id: 0,
            seq_num: 0,
            backlink: None,
            parents: parents.iter().map(|n| [*n; 32]).collect(),
        };
        let edits = [
            entry(4, &[2, 3]),
            entry(2, &[1]),
            entry(1, &[]),
            entry(3, &[1]),
            entry(5, &[4]),
            entry(6, &[7]),
        ];
        let fold = |entries: &[CausalEntry<u8>]| {
            fold_domain(&Counter, entries, |i| {
                let op = &entries[i];
                Ok(LineEdit {
                    line: 1,
                    bases: op.parents.clone(),
                    event: if op.operation == [5; 32] { -100 } else { 1 },
                })
            })
            .unwrap()
        };
        let branches = fold(&edits[1..4]);
        assert_eq!(branches.heads[&1], BTreeSet::from([[2; 32], [3; 32]]));
        let resolved = fold(&edits);
        assert_eq!(resolved.heads[&1], BTreeSet::from([[4; 32]]));
        assert_eq!(resolved.revisions[&[4; 32]].state, 3);
        assert_eq!(resolved.rejected[&[5; 32]], "negative value");
        assert_eq!(resolved.pending[0].missing, vec![[7; 32]]);
    }
}
