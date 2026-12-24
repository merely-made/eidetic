use std::collections::{BTreeMap, BTreeSet, HashMap};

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

#[derive(Clone)]
pub struct Revision<L, S> {
    pub id: RevisionId,
    pub line: L,
    pub bases: Vec<RevisionId>,
    pub state: S,
}

#[derive(Clone)]
pub struct Accepted<L> {
    pub line: L,
    pub bases: Vec<RevisionId>,
    depth: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error(transparent)]
    Causal(#[from] CausalError),
    #[error("an accepted revision could not be read again: {0}")]
    Unreadable(String),
}

#[derive(Clone)]
pub struct DomainProjection<L, S> {
    pub revisions: BTreeMap<RevisionId, Revision<L, S>>,
    pub accepted: BTreeMap<RevisionId, Accepted<L>>,
    pub heads: BTreeMap<L, BTreeSet<RevisionId>>,
    pub rejected: BTreeMap<RevisionId, String>,
    pub pending: Vec<PendingCausalOperation>,
}

impl<L, S> Default for DomainProjection<L, S> {
    fn default() -> Self {
        Self {
            revisions: BTreeMap::new(),
            accepted: BTreeMap::new(),
            heads: BTreeMap::new(),
            rejected: BTreeMap::new(),
            pending: Vec::new(),
        }
    }
}

impl<L, S> DomainProjection<L, S> {
    pub fn shared_bases<'a>(
        &self,
        revisions: impl IntoIterator<Item = &'a RevisionId>,
    ) -> BTreeSet<RevisionId> {
        let mut histories = revisions.into_iter().map(|id| self.history([*id]));
        let Some(first) = histories.next() else {
            return BTreeSet::new();
        };
        let shared = histories.fold(first, |held, next| &held & &next);
        let older = self.history(shared.iter().flat_map(|id| self.bases(id)).copied());
        &shared - &older
    }

    fn bases(&self, id: &RevisionId) -> &[RevisionId] {
        self.accepted
            .get(id)
            .map_or(&[], |revision| &revision.bases)
    }

    fn history(&self, from: impl IntoIterator<Item = RevisionId>) -> BTreeSet<RevisionId> {
        let mut waiting: Vec<_> = from.into_iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(id) = waiting.pop() {
            if seen.insert(id) {
                waiting.extend(self.bases(&id));
            }
        }
        seen
    }
}

const SPACING: u64 = 8;

fn used(uses: &mut HashMap<RevisionId, usize>, base: RevisionId) -> bool {
    let left = uses.get(&base).map_or(0, |left| left - 1);
    if left == 0 {
        uses.remove(&base);
    } else {
        uses.insert(base, left);
    }
    left == 0
}

fn is_kept(depth: u64, latest: u64) -> bool {
    let age = latest.saturating_sub(depth);
    let mut step = 1;
    while depth.is_multiple_of(step) {
        if age < step * 3 {
            return true;
        }
        step *= SPACING;
        if step > latest {
            break;
        }
    }
    false
}

impl<L: Clone + Ord, S> DomainProjection<L, S> {
    pub fn extend<G, A>(
        &mut self,
        grammar: &G,
        entries: &[CausalEntry<A>],
        mut decode: impl FnMut(usize) -> Result<LineEdit<L, G::Event>, String>,
    ) -> Result<(), DomainError>
    where
        G: DomainGrammar<Line = L, State = S>,
        A: Ord + Clone,
    {
        let ordered = causal_projection(entries)?;
        self.pending = ordered.pending;
        let mut fresh = Vec::new();
        let mut uses = HashMap::<RevisionId, usize>::new();
        for index in ordered.order {
            let id = entries[index].operation;
            if self.accepted.contains_key(&id) || self.rejected.contains_key(&id) {
                continue;
            }
            match decode(index) {
                Ok(edit) => {
                    for base in &edit.bases {
                        *uses.entry(*base).or_default() += 1;
                    }
                    fresh.push((id, edit));
                }
                Err(reason) => {
                    self.rejected.insert(id, reason);
                }
            }
        }
        let history = CausalIndex::new(entries);
        for (id, edit) in fresh {
            let named = edit.bases.clone();
            match self.follows(&history, id, &edit) {
                Ok(()) => {
                    for base in &named {
                        self.recall(grammar, entries, &mut decode, *base)?;
                    }
                    self.advance(grammar, id, edit);
                }
                Err(reason) => {
                    self.rejected.insert(id, reason);
                }
            }
            for base in named {
                used(&mut uses, base);
            }
            self.thin(|id| uses.contains_key(id));
        }
        let apart = self.heads.values().filter(|heads| heads.len() > 1);
        let shared: BTreeSet<_> = apart.flat_map(|heads| self.shared_bases(heads)).collect();
        for id in &shared {
            self.recall(grammar, entries, &mut decode, *id)?;
        }
        self.thin(|id| shared.contains(id));
        Ok(())
    }

    fn follows<A: Ord + Clone, E>(
        &self,
        history: &CausalIndex<'_, A>,
        id: RevisionId,
        edit: &LineEdit<L, E>,
    ) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for base in &edit.bases {
            if !seen.insert(base) || !history.happens_before(*base, id) {
                return Err("line basis is repeated or outside the observed history".into());
            }
            if !self.accepted.contains_key(base) {
                return Err("line basis was rejected".into());
            }
        }
        Ok(())
    }

    fn advance<G>(&mut self, grammar: &G, id: RevisionId, edit: LineEdit<L, G::Event>)
    where
        G: DomainGrammar<Line = L, State = S>,
    {
        let bases: Vec<_> = edit
            .bases
            .iter()
            .map(|base| &self.revisions[base])
            .collect();
        let state = match grammar.apply(&edit.line, &bases, &edit.event) {
            Ok(state) => state,
            Err(reason) => {
                self.rejected.insert(id, reason);
                return;
            }
        };
        let depths = edit.bases.iter().map(|base| self.accepted[base].depth);
        let depth = depths.max().map_or(0, |depth| depth + 1);
        let heads = self.heads.entry(edit.line.clone()).or_default();
        for base in &edit.bases {
            heads.remove(base);
        }
        heads.insert(id);
        self.accepted.insert(
            id,
            Accepted {
                line: edit.line.clone(),
                bases: edit.bases.clone(),
                depth,
            },
        );
        self.revisions.insert(
            id,
            Revision {
                id,
                line: edit.line,
                bases: edit.bases,
                state,
            },
        );
    }

    fn thin(&mut self, needed: impl Fn(&RevisionId) -> bool) {
        let (heads, accepted) = (&self.heads, &self.accepted);
        let latest: BTreeMap<&L, u64> = heads
            .iter()
            .filter_map(|(line, heads)| {
                let depths = heads.iter().map(|head| accepted[head].depth);
                Some((line, depths.max()?))
            })
            .collect();
        self.revisions.retain(|id, held| {
            needed(id)
                || heads[&held.line].contains(id)
                || is_kept(accepted[id].depth, latest[&held.line])
        });
    }

    fn recall<G, A>(
        &mut self,
        grammar: &G,
        entries: &[CausalEntry<A>],
        decode: &mut impl FnMut(usize) -> Result<LineEdit<L, G::Event>, String>,
        wanted: RevisionId,
    ) -> Result<(), DomainError>
    where
        G: DomainGrammar<Line = L, State = S>,
    {
        if self.revisions.contains_key(&wanted) {
            return Ok(());
        }
        let mut waiting = vec![wanted];
        let mut steps = BTreeSet::new();
        let mut uses = HashMap::<RevisionId, usize>::new();
        while let Some(id) = waiting.pop() {
            if self.revisions.contains_key(&id) || !steps.insert((self.accepted[&id].depth, id)) {
                continue;
            }
            for base in self.bases(&id) {
                *uses.entry(*base).or_default() += 1;
                waiting.push(*base);
            }
        }
        let missing: BTreeSet<_> = steps.iter().map(|(_, id)| *id).collect();
        let at: HashMap<_, _> = entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| missing.contains(&entry.operation))
            .map(|(index, entry)| (entry.operation, index))
            .collect();
        let mut made = HashMap::<RevisionId, Revision<L, S>>::new();
        for (_, id) in steps {
            let index = at.get(&id).ok_or_else(|| {
                DomainError::Unreadable("its operation is no longer in the log".into())
            })?;
            let edit = decode(*index).map_err(DomainError::Unreadable)?;
            let bases: Vec<_> = edit
                .bases
                .iter()
                .map(|base| made.get(base).unwrap_or_else(|| &self.revisions[base]))
                .collect();
            let state = grammar
                .apply(&edit.line, &bases, &edit.event)
                .map_err(DomainError::Unreadable)?;
            for base in &edit.bases {
                if used(&mut uses, *base) {
                    made.remove(base);
                }
            }
            made.insert(
                id,
                Revision {
                    id,
                    line: edit.line,
                    bases: edit.bases,
                    state,
                },
            );
        }
        self.revisions.extend(made);
        Ok(())
    }
}

pub fn fold_domain<G: DomainGrammar, L: Ord + Clone>(
    grammar: &G,
    entries: &[CausalEntry<L>],
    decode: impl FnMut(usize) -> Result<LineEdit<G::Line, G::Event>, String>,
) -> Result<DomainProjection<G::Line, G::State>, DomainError> {
    let mut view = DomainProjection::default();
    view.extend(grammar, entries, decode)?;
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

    #[test]
    fn concurrent_revisions_share_their_latest_common_versions() {
        let history: [(u8, &[u8]); 9] = [
            (1, &[]),
            (2, &[1]),
            (3, &[2]),
            (4, &[2]),
            (5, &[4]),
            (6, &[3, 4]),
            (7, &[3, 4]),
            (8, &[7]),
            (9, &[]),
        ];
        let entries: Vec<_> = history
            .iter()
            .map(|(id, parents)| CausalEntry {
                operation: [*id; 32],
                author: [*id; 32],
                log_id: 0,
                seq_num: 0,
                backlink: None,
                parents: parents.iter().map(|n| [*n; 32]).collect(),
            })
            .collect();
        let view = fold_domain(&Counter, &entries, |i| {
            Ok(LineEdit {
                line: 1,
                bases: entries[i].parents.clone(),
                event: 1,
            })
        })
        .unwrap();
        let shared = |of: &[u8]| -> Vec<u8> {
            let ids: Vec<_> = of.iter().map(|n| [*n; 32]).collect();
            view.shared_bases(&ids).iter().map(|id| id[0]).collect()
        };
        assert_eq!(shared(&[3, 5]), [2]);
        assert_eq!(shared(&[3, 4, 5]), [2]);
        assert_eq!(shared(&[4, 5]), [4]);
        assert_eq!(shared(&[6, 8]), [3, 4], "two merges of the same pair");
        assert_eq!(shared(&[5, 5]), [5]);
        assert_eq!(shared(&[5, 9]), [0u8; 0]);
        assert_eq!(shared(&[]), [0u8; 0]);
    }

    struct Tally(std::cell::Cell<usize>);
    impl DomainGrammar for Tally {
        type Line = u8;
        type Event = u32;
        type State = BTreeSet<u32>;
        fn apply(
            &self,
            _: &u8,
            bases: &[&Revision<u8, BTreeSet<u32>>],
            change: &u32,
        ) -> Result<BTreeSet<u32>, String> {
            self.0.set(self.0.get() + 1);
            let mut held: BTreeSet<_> = bases.iter().flat_map(|b| b.state.clone()).collect();
            held.insert(*change);
            Ok(held)
        }
    }

    fn numbered(n: u32) -> RevisionId {
        let mut id = [0; 32];
        id[..4].copy_from_slice(&n.to_be_bytes());
        id
    }

    fn chain(edits: &[(u32, &[u32])]) -> Vec<CausalEntry<u8>> {
        let entry = |(n, bases): &(u32, &[u32])| CausalEntry {
            operation: numbered(*n),
            author: numbered(*n),
            log_id: 0,
            seq_num: 0,
            backlink: None,
            parents: bases.iter().map(|base| numbered(*base)).collect(),
        };
        edits.iter().map(entry).collect()
    }

    fn take(
        view: &mut DomainProjection<u8, BTreeSet<u32>>,
        tally: &Tally,
        entries: &[CausalEntry<u8>],
    ) -> usize {
        let before = tally.0.get();
        view.extend(tally, entries, |i| {
            let operation = &entries[i].operation;
            Ok(LineEdit {
                line: 1,
                bases: entries[i].parents.clone(),
                event: u32::from_be_bytes(operation[..4].try_into().unwrap()),
            })
        })
        .unwrap();
        tally.0.get() - before
    }

    #[test]
    fn a_long_history_keeps_few_states_and_folds_each_new_edit_once() {
        let bases: Vec<[u32; 1]> = (0..5_000).map(|n| [n]).collect();
        let mut edits: Vec<(u32, &[u32])> = vec![(1, &[])];
        edits.extend(bases[1..].iter().map(|base| (base[0] + 1, base.as_slice())));
        let tally = Tally(Default::default());
        let mut view = DomainProjection::default();
        let all = chain(&edits);
        assert_eq!(take(&mut view, &tally, &all[..4_990]), 4_990);
        for upto in 4_991..=5_000 {
            assert_eq!(take(&mut view, &tally, &all[..upto]), 1);
        }
        assert_eq!(take(&mut view, &tally, &all), 0);
        assert_eq!(view.accepted.len(), 5_000);
        assert!(view.revisions.len() <= 16, "{}", view.revisions.len());
        assert_eq!(view.revisions[&numbered(5_000)].state.len(), 5_000);

        edits.push((6_000, &[4_900]));
        let replayed = take(&mut view, &tally, &chain(&edits));
        assert!(replayed <= 130, "{replayed}");
        assert_eq!(view.heads[&1].len(), 2);
        assert_eq!(view.revisions[&numbered(6_000)].state.len(), 4_901);
        assert_eq!(view.revisions[&numbered(4_900)].state.len(), 4_900);

        edits.push((6_001, &[5_000, 6_000]));
        assert_eq!(take(&mut view, &tally, &chain(&edits)), 1);
        assert_eq!(view.heads[&1], BTreeSet::from([numbered(6_001)]));
        assert_eq!(view.revisions[&numbered(6_001)].state.len(), 5_002);
        assert!(!view.revisions.contains_key(&numbered(4_900)));
    }

    #[test]
    fn arrival_order_does_not_change_the_outcome() {
        let edits: [(u32, &[u32]); 9] = [
            (1, &[]),
            (2, &[1]),
            (3, &[2]),
            (4, &[2]),
            (5, &[4]),
            (6, &[3, 5]),
            (7, &[3]),
            (8, &[7, 6]),
            (9, &[5]),
        ];
        let tally = Tally(Default::default());
        let mut whole = DomainProjection::default();
        take(&mut whole, &tally, &chain(&edits));
        for turn in 0..edits.len() {
            let mut view = DomainProjection::default();
            let mut seen = Vec::new();
            for at in 0..edits.len() {
                seen.push(edits[(at * 4 + turn) % edits.len()]);
                take(&mut view, &tally, &chain(&seen));
            }
            assert_eq!(view.heads, whole.heads);
            assert_eq!(view.accepted.len(), whole.accepted.len());
            assert!(view.pending.is_empty() && view.rejected.is_empty());
            for head in &whole.heads[&1] {
                assert_eq!(view.revisions[head].state, whole.revisions[head].state);
            }
        }
    }
}
