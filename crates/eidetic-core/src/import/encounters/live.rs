use std::collections::{HashMap, HashSet};

use hodograph::{EntryPrivacy, Stemma, VisitId};

use super::{
    BrowserEncounter, BrowserEncounterLedger, BrowserEncounterRef, BrowserParent,
    BrowserSourceScope, browser_transition,
};

pub struct BrowserEncounters {
    memory: Stemma<String, String, BrowserSourceScope, BrowserEncounter>,
    known: HashMap<BrowserEncounterRef, VisitId>,
    pending: Vec<BrowserEncounter>,
    waiting: HashMap<BrowserEncounterRef, usize>,
    awaited: HashSet<BrowserEncounterRef>,
    tried: usize,
}

impl Default for BrowserEncounters {
    fn default() -> Self {
        Self::from_ledger(BrowserEncounterLedger::default())
    }
}

pub(super) fn admissible(
    visit: &BrowserEncounter,
    existing: Option<&BrowserEncounter>,
    held: usize,
    limit: usize,
) -> Result<bool, &'static str> {
    if !visit.identity.scope.is_valid()
        || visit.identity.visit_id.trim().is_empty()
        || visit.identity.visit_id.len() > 256
    {
        return Err("invalid browser encounter identity");
    }
    if let Some(existing) = existing {
        return if existing.same_source_facts(visit) {
            Ok(false)
        } else {
            Err("conflicting browser encounter source facts")
        };
    }
    if held >= limit {
        return Err("browser encounter capacity reached");
    }
    Ok(true)
}

impl BrowserEncounters {
    pub fn from_ledger(ledger: BrowserEncounterLedger) -> Self {
        let memory = Stemma::from_snapshot(ledger.snapshot);
        let known = memory
            .visits()
            .map(|(id, visit)| (visit.context.identity.clone(), id))
            .collect();
        let mut live = Self {
            memory,
            known,
            pending: Vec::with_capacity(ledger.pending.len()),
            waiting: HashMap::with_capacity(ledger.pending.len()),
            awaited: HashSet::new(),
            tried: 0,
        };
        for visit in ledger.pending {
            live.hold(visit);
        }
        live
    }

    pub fn to_ledger(&self) -> BrowserEncounterLedger {
        BrowserEncounterLedger {
            snapshot: self.memory.to_snapshot(),
            pending: self.pending.clone(),
        }
    }

    pub fn len(&self) -> usize {
        self.known.len() + self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn encounter(&self, identity: &BrowserEncounterRef) -> Option<&BrowserEncounter> {
        match self.known.get(identity) {
            Some(id) => self.memory.visit(*id).map(|visit| &visit.context),
            None => self.waiting.get(identity).map(|at| &self.pending[*at]),
        }
    }

    fn hold(&mut self, visit: BrowserEncounter) {
        self.waiting
            .entry(visit.identity.clone())
            .or_insert(self.pending.len());
        self.pending.push(visit);
    }

    pub fn receive(&mut self, visit: BrowserEncounter, limit: usize) -> Result<bool, &'static str> {
        let new = admissible(&visit, self.encounter(&visit.identity), self.len(), limit)?;
        if new {
            self.hold(visit);
        }
        Ok(new)
    }

    pub fn resolve(&mut self) -> Vec<BrowserEncounter> {
        let mut admitted = Vec::new();
        loop {
            let before = admitted.len();
            self.admit_from(self.tried, &mut admitted);
            self.tried = 0;
            if !admitted[before..]
                .iter()
                .any(|visit| self.awaited.contains(&visit.identity))
            {
                self.tried = self.pending.len();
                return admitted;
            }
            self.awaited.clear();
        }
    }

    fn admit_from(&mut self, start: usize, admitted: &mut Vec<BrowserEncounter>) {
        let untried = self.pending.split_off(start);
        for visit in &untried {
            self.waiting.remove(&visit.identity);
        }
        for visit in untried {
            let parent = match parent_ref(&visit) {
                None => None,
                Some(parent) => match self.known.get(&parent) {
                    Some(id) => Some(*id),
                    None => {
                        self.awaited.insert(parent);
                        self.hold(visit);
                        continue;
                    }
                },
            };
            self.admit(&visit, parent);
            admitted.push(visit);
        }
    }

    fn admit(&mut self, visit: &BrowserEncounter, parent: Option<VisitId>) {
        let owner = self.memory.ensure_owner(visit.identity.scope.clone(), None);
        let entry = self.memory.resolve_or_create_entry(
            visit.url.clone(),
            visit.url.clone(),
            visit.at_ms,
            EntryPrivacy::LocalOnly,
        );
        let id = self
            .memory
            .admit_visit(
                owner,
                entry,
                parent,
                visit.clone(),
                browser_transition(&visit.raw_transition),
                visit.at_ms,
            )
            .expect("resolved browser owner, entry and parent");
        self.known.insert(visit.identity.clone(), id);
    }
}

fn parent_ref(visit: &BrowserEncounter) -> Option<BrowserEncounterRef> {
    match &visit.parent {
        BrowserParent::Visit { visit_id } | BrowserParent::OutsideRange { visit_id } => {
            Some(BrowserEncounterRef {
                scope: visit.identity.scope.clone(),
                visit_id: visit_id.clone(),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
