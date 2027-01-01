//! Dependency review for a single invocation. Only the router holds the
//! captured operations, revisions, owner identities and confirmed values.
use crate::authoring::{Outcome, Rejection};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default)]
pub struct Ports {
    pub writable: bool,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub input: u32,
    pub producer: u32,
    pub output: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub slot: u32,
    pub requires: Vec<u32>,
    pub bindings: Vec<Binding>,
}

#[derive(Debug)]
pub struct Output<V> {
    pub kind: String,
    pub value: V,
}

pub trait JointOwner {
    type Receipt;
    type Value;

    /// Read-only preflight on the frozen batch. Recheck even if the same
    /// owner ran earlier. Missing results are still symbolic at this point.
    ///
    /// # Errors
    /// Reject stale, invalid or unauthorized operations.
    fn check(&self, step: &Step) -> Result<(), Rejection<String>>;

    /// Extract evidence only from the producing operation's own receipt.
    fn resolve(
        &self,
        step: &Step,
        receipt: &Self::Receipt,
        output: u32,
    ) -> Option<Output<Self::Value>>;

    /// Validate actual input values, authority and base again inside the
    /// owner transaction. Return Applied/Durable only on full confirmation.
    fn submit(&mut self, step: &Step, inputs: &[Self::Value]) -> Outcome<Self::Receipt, String>;
}

#[derive(Debug, PartialEq, Eq)]
pub struct Report<R> {
    pub slot: u32,
    pub selected: bool,
    pub outcome: Outcome<R, String>,
    /// A write may have succeeded while its promised evidence is absent.
    pub issue: Option<String>,
}

/// Consumed on dispatch. A refusal or pending receipt never restarts a prefix.
#[derive(Debug)]
pub struct Plan {
    steps: Vec<Step>,
    index: BTreeMap<u32, usize>,
    ordered: Vec<u32>,
    kinds: Vec<Vec<String>>,
}

fn unique(items: &[u32]) -> Result<BTreeSet<u32>, String> {
    let set: BTreeSet<_> = items.iter().copied().collect();
    if set.len() != items.len() {
        return Err("duplicate authoring slot".into());
    }
    Ok(set)
}

impl Plan {
    /// Validate the entire returned graph before presenting any group.
    ///
    /// # Errors
    /// Reject invalid grants, dependencies or type declarations.
    pub fn new(ports: &[Ports], mut steps: Vec<Step>) -> Result<Self, String> {
        let mut index = BTreeMap::new();
        let mut kinds = Vec::new();
        for (i, step) in steps.iter_mut().enumerate() {
            let slot = step.slot;
            let target = ports.get(slot as usize).ok_or("unknown authoring slot")?;
            if !target.writable || index.insert(slot, i).is_some() {
                return Err("duplicate or read-only authoring target".into());
            }
            let requires = unique(&step.requires)?;
            if step.bindings.len() != target.inputs.len() {
                return Err("missing or extra result binding".into());
            }
            step.bindings.sort_by_key(|b| b.input);
            for (input, b) in step.bindings.iter().enumerate() {
                if input != b.input as usize || !requires.contains(&b.producer) {
                    return Err("unbound input or missing prerequisite".into());
                }
                let kind = ports
                    .get(b.producer as usize)
                    .and_then(|p| p.outputs.get(b.output as usize))
                    .ok_or("undeclared result")?;
                if kind.trim().is_empty() || kind != &target.inputs[input] {
                    return Err("incompatible result type".into());
                }
            }
            kinds.push(target.inputs.clone());
        }
        // Stable topological sort, preserving proposal order among ready steps.
        let mut pending = Vec::new();
        let mut followers = vec![Vec::new(); steps.len()];
        let mut ready = BTreeSet::new();
        for (i, step) in steps.iter().enumerate() {
            for slot in &step.requires {
                followers[*index.get(slot).ok_or("missing prerequisite")?].push(i);
            }
            pending.push(step.requires.len());
            if step.requires.is_empty() {
                ready.insert(i);
            }
        }
        let mut ordered = Vec::new();
        while let Some(i) = ready.pop_first() {
            ordered.push(steps[i].slot);
            for &next in &followers[i] {
                pending[next] -= 1;
                if pending[next] == 0 {
                    ready.insert(next);
                }
            }
        }
        if ordered.len() != steps.len() {
            return Err("cyclic authoring dependencies".into());
        }
        Ok(Self {
            steps,
            index,
            ordered,
            kinds,
        })
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// Return the order that will be used; never implicitly opt a user in.
    ///
    /// # Errors
    /// Reject unknown, duplicate and non-closed selections.
    pub fn selection(&self, selected: &[u32]) -> Result<Vec<u32>, String> {
        let chosen = unique(selected)?;
        for slot in &chosen {
            let step = &self.steps[*self.index.get(slot).ok_or("unknown selected slot")?];
            if !step.requires.iter().all(|p| chosen.contains(p)) {
                return Err("select prerequisites or remove dependent edits".into());
            }
        }
        Ok(self
            .ordered
            .iter()
            .copied()
            .filter(|s| chosen.contains(s))
            .collect())
    }

    /// # Errors
    /// Reject an invalid selection. Owner failures are per-step outcomes.
    pub fn run<O: JointOwner>(
        self,
        selected: &[u32],
        owner: &mut O,
    ) -> Result<Vec<Report<O::Receipt>>, String> {
        let order = self.selection(selected)?;
        let mut reports: Vec<_> = self
            .steps
            .iter()
            .map(|step| Report {
                slot: step.slot,
                selected: false,
                outcome: Outcome::Unattempted,
                issue: None,
            })
            .collect();
        // Collect exactly the bindings needed by accepted consumers. Verify
        // the output as soon as the producer finishes, before unrelated writes.
        let mut needed: Vec<Vec<(usize, usize, u32)>> = vec![vec![]; self.steps.len()];
        let mut inputs: Vec<BTreeMap<usize, O::Value>> =
            self.steps.iter().map(|_| BTreeMap::new()).collect();
        let mut failed = false;
        for &slot in &order {
            let i = self.index[&slot];
            reports[i].selected = true;
            for b in &self.steps[i].bindings {
                needed[self.index[&b.producer]].push((i, b.input as usize, b.output));
            }
            if let Err(reason) = owner.check(&self.steps[i]) {
                reports[i].outcome = reason.into();
                failed = true;
            }
        }
        if failed {
            return Ok(reports);
        }
        for slot in order {
            let i = self.index[&slot];
            let step = &self.steps[i];
            let values: Vec<_> = std::mem::take(&mut inputs[i]).into_values().collect();
            let report = &mut reports[i];
            report.outcome = match owner.check(step) {
                Err(reason) => reason.into(),
                Ok(()) => owner.submit(step, &values),
            };
            let (Outcome::Applied(receipt) | Outcome::Durable(receipt)) = &report.outcome else {
                break;
            };
            for &(consumer, input, output) in &needed[i] {
                match owner.resolve(step, receipt, output) {
                    Some(value) if value.kind == self.kinds[consumer][input] => {
                        inputs[consumer].insert(input, value.value);
                    }
                    _ => {
                        report.issue =
                            Some(format!("missing or invalid confirmed result {output}"));
                        return Ok(reports);
                    }
                }
            }
        }
        Ok(reports)
    }
}

#[cfg(test)]
mod tests;
