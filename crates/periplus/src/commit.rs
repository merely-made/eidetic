use std::collections::HashSet;

use muniment::{Journal, LogId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::assertion::AssertionBasis;
use crate::caps::Identified;
use crate::edit::{DerivationRecord, EdgeId, GraphEdit};
use crate::facet::FacetId;
use crate::spine::GraphLog;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Author(pub String);

impl Author {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn pre_gate() -> Self {
        Self("pre-gate".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BatchId(pub u64);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(bound(
    serialize = "N: Identified + Serialize, N::Id: Serialize, E: Serialize",
    deserialize = "N: Identified + Deserialize<'de>, N::Id: Deserialize<'de>, E: Deserialize<'de>"
))]
pub struct Batch<N: Identified, E> {
    pub author: Author,
    pub edits: Vec<GraphEdit<N, E>>,
}

#[derive(Clone, Debug)]
pub enum EditSpec<N: Identified, E> {
    InsertNode(N),
    RemoveNode(N::Id),
    Connect {
        from: N::Id,
        to: N::Id,
        edge: E,
    },
    Assert {
        from: N::Id,
        to: N::Id,
        edge: E,
        asserter: Option<Author>,
        at_ms: Option<u64>,
        basis: AssertionBasis,
    },
    ConfirmAssertion {
        id: EdgeId,
        at_ms: Option<u64>,
    },
    WithdrawAssertion {
        id: EdgeId,
        at_ms: Option<u64>,
    },
    Disconnect(EdgeId),
    Derive {
        node: N::Id,
        from: DerivationRecord<N::Id>,
    },
    SetFacet {
        node: N::Id,
        facet: FacetId,
        value: Value,
    },
    RemoveFacet {
        node: N::Id,
        facet: FacetId,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommitError<Id> {
    RevisionConflict {
        current: u64,
    },
    UnknownNode(Id),
    UnknownEdge(EdgeId),
    UnknownAssertion(EdgeId),
    AssertionAlreadyWithdrawn(EdgeId),
    SelfBearing(LogId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Committed {
    pub batch: BatchId,
    pub edges: Vec<EdgeId>,
}

impl<N, E> GraphLog<N, E>
where
    N: Identified + Clone,
    E: Clone,
{
    pub fn commit_batch(
        &mut self,
        author: Author,
        expected: u64,
        specs: Vec<EditSpec<N, E>>,
    ) -> Result<Committed, CommitError<N::Id>> {
        let current = self.revision();
        if expected != current {
            return Err(CommitError::RevisionConflict { current });
        }

        let mut added: HashSet<N::Id> = HashSet::new();
        let mut removed: HashSet<N::Id> = HashSet::new();
        let mut dropped_edges: HashSet<EdgeId> = HashSet::new();
        let mut withdrawn_assertions: HashSet<EdgeId> = HashSet::new();
        let present =
            |id: &N::Id, added: &HashSet<N::Id>, removed: &HashSet<N::Id>, this: &Self| {
                !removed.contains(id) && (added.contains(id) || this.graph().key_of(id).is_some())
            };
        for spec in &specs {
            match spec {
                EditSpec::InsertNode(node) => {
                    removed.remove(node.id());
                    added.insert(node.id().clone());
                }
                EditSpec::RemoveNode(id) => {
                    if !present(id, &added, &removed, self) {
                        return Err(CommitError::UnknownNode(id.clone()));
                    }
                    if let Some(key) = self.graph().key_of(id) {
                        for edge_key in self.graph().incident_edges(key) {
                            if let Some(edge_id) = self.by_edge_key.get(&edge_key) {
                                dropped_edges.insert(*edge_id);
                                withdrawn_assertions.insert(*edge_id);
                            }
                        }
                    }
                    added.remove(id);
                    removed.insert(id.clone());
                }
                EditSpec::Connect { from, to, .. } => {
                    if !present(from, &added, &removed, self) {
                        return Err(CommitError::UnknownNode(from.clone()));
                    }
                    if !present(to, &added, &removed, self) {
                        return Err(CommitError::UnknownNode(to.clone()));
                    }
                }
                EditSpec::Assert { from, to, .. } => {
                    if !present(from, &added, &removed, self) {
                        return Err(CommitError::UnknownNode(from.clone()));
                    }
                    if !present(to, &added, &removed, self) {
                        return Err(CommitError::UnknownNode(to.clone()));
                    }
                }
                EditSpec::ConfirmAssertion { id, .. } => {
                    if withdrawn_assertions.contains(id) || dropped_edges.contains(id) {
                        return Err(CommitError::AssertionAlreadyWithdrawn(*id));
                    }
                    let record = self
                        .assertion(*id)
                        .ok_or(CommitError::UnknownAssertion(*id))?;
                    if !record.is_held()
                        || !present(&record.from, &added, &removed, self)
                        || !present(&record.to, &added, &removed, self)
                    {
                        return Err(CommitError::AssertionAlreadyWithdrawn(*id));
                    }
                }
                EditSpec::WithdrawAssertion { id, .. } => {
                    if withdrawn_assertions.contains(id) || dropped_edges.contains(id) {
                        return Err(CommitError::AssertionAlreadyWithdrawn(*id));
                    }
                    let record = self
                        .assertion(*id)
                        .ok_or(CommitError::UnknownAssertion(*id))?;
                    if !record.is_held()
                        || !present(&record.from, &added, &removed, self)
                        || !present(&record.to, &added, &removed, self)
                    {
                        return Err(CommitError::AssertionAlreadyWithdrawn(*id));
                    }
                    withdrawn_assertions.insert(*id);
                    dropped_edges.insert(*id);
                }
                EditSpec::Disconnect(id) => {
                    if dropped_edges.contains(id) || self.edge_key(*id).is_none() {
                        return Err(CommitError::UnknownEdge(*id));
                    }
                    dropped_edges.insert(*id);
                }
                EditSpec::Derive { node, .. } => {
                    if !present(node, &added, &removed, self) {
                        return Err(CommitError::UnknownNode(node.clone()));
                    }
                }
                EditSpec::SetFacet { node, .. } | EditSpec::RemoveFacet { node, .. } => {
                    if !present(node, &added, &removed, self) {
                        return Err(CommitError::UnknownNode(node.clone()));
                    }
                }
            }
        }

        let mut edits = Vec::with_capacity(specs.len());
        let mut minted = Vec::new();
        for spec in specs {
            edits.push(match spec {
                EditSpec::InsertNode(node) => GraphEdit::InsertNode(node),
                EditSpec::RemoveNode(id) => GraphEdit::RemoveNode(id),
                EditSpec::Connect { from, to, edge } => {
                    let id = EdgeId::new(self.writer, self.next_edge);
                    self.next_edge += 1;
                    minted.push(id);
                    GraphEdit::Connect { id, from, to, edge }
                }
                EditSpec::Assert {
                    from,
                    to,
                    edge,
                    asserter,
                    at_ms,
                    basis,
                } => {
                    let id = EdgeId::new(self.writer, self.next_edge);
                    self.next_edge += 1;
                    minted.push(id);
                    GraphEdit::Assert {
                        id,
                        from,
                        to,
                        edge,
                        asserter,
                        at_ms,
                        basis,
                    }
                }
                EditSpec::ConfirmAssertion { id, at_ms } => {
                    GraphEdit::ConfirmAssertion { id, at_ms }
                }
                EditSpec::WithdrawAssertion { id, at_ms } => {
                    GraphEdit::WithdrawAssertion { id, at_ms }
                }
                EditSpec::Disconnect(id) => GraphEdit::Disconnect(id),
                EditSpec::Derive { node, from } => GraphEdit::Derive { node, from },
                EditSpec::SetFacet { node, facet, value } => {
                    GraphEdit::SetFacet { node, facet, value }
                }
                EditSpec::RemoveFacet { node, facet } => GraphEdit::RemoveFacet { node, facet },
            });
        }

        let batch = Batch { author, edits };
        self.apply_batch(&batch);
        let seq = self.log.append(batch);
        Ok(Committed {
            batch: BatchId(seq.index() as u64),
            edges: minted,
        })
    }
}

pub fn migrate_pre_gate<N, E>(legacy: Journal<GraphEdit<N, E>>) -> Journal<Batch<N, E>>
where
    N: Identified + Clone,
    E: Clone,
{
    let mut log = match legacy.id() {
        Some(id) => Journal::with_id(id.clone()),
        None => Journal::new(),
    };
    for edit in legacy.entries() {
        log.append(Batch {
            author: Author::pre_gate(),
            edits: vec![edit.clone()],
        });
    }
    log
}

#[cfg(test)]
mod tests;
