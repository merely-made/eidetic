use std::collections::HashMap;

use hodograph::{EntryPrivacy, Stemma, VisitId};

use super::{
    BrowserEncounter, BrowserEncounterLedger, BrowserEncounterRef, BrowserParent,
    BrowserSourceScope, browser_transition,
};

pub struct BrowserEncounters {
    memory: Stemma<String, String, BrowserSourceScope, BrowserEncounter>,
    known: HashMap<BrowserEncounterRef, VisitId>,
    pending: Vec<BrowserEncounter>,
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
        Self {
            memory,
            known,
            pending: ledger.pending,
        }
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
            None => self
                .pending
                .iter()
                .find(|visit| &visit.identity == identity),
        }
    }

    pub fn receive(&mut self, visit: BrowserEncounter, limit: usize) -> Result<bool, &'static str> {
        let new = admissible(&visit, self.encounter(&visit.identity), self.len(), limit)?;
        if new {
            self.pending.push(visit);
        }
        Ok(new)
    }

    pub fn resolve(&mut self) -> Vec<BrowserEncounter> {
        let mut admitted = Vec::new();
        loop {
            let before = admitted.len();
            for visit in std::mem::take(&mut self.pending) {
                match self.parent_of(&visit) {
                    Some(parent) => {
                        self.admit(&visit, parent);
                        admitted.push(visit);
                    }
                    None => self.pending.push(visit),
                }
            }
            if admitted.len() == before {
                return admitted;
            }
        }
    }

    fn parent_of(&self, visit: &BrowserEncounter) -> Option<Option<VisitId>> {
        match &visit.parent {
            BrowserParent::Visit { visit_id } | BrowserParent::OutsideRange { visit_id } => {
                let parent = BrowserEncounterRef {
                    scope: visit.identity.scope.clone(),
                    visit_id: visit_id.clone(),
                };
                self.known.get(&parent).copied().map(Some)
            }
            _ => Some(None),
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
