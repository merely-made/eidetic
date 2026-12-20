use std::collections::{BTreeMap, HashMap};

use muniment::{Backend, Codec, SlotStore, StoreError};
use muniment::{Journal, LogId, Provenance, Seq};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::assertion::{AssertionBasis, AssertionRecord, AssertionSpan, AssertionWithdrawal};
use crate::caps::Identified;
use crate::commit::{Author, Batch, EditSpec};
use crate::edit::{DerivationRecord, EdgeId, GraphEdit, WriterId};
use crate::facet::{AcceptAll, FacetId, FacetStore};
use crate::graph::{EdgeKey, Graph, NodeKey};

pub struct GraphLog<N: Identified, E> {
    pub(crate) graph: Graph<N, E>,
    pub(crate) log: Journal<Batch<N, E>>,
    pub(crate) by_edge_id: HashMap<EdgeId, EdgeKey>,
    pub(crate) by_edge_key: HashMap<EdgeKey, EdgeId>,
    pub(crate) derivations: HashMap<N::Id, Vec<DerivationRecord<N::Id>>>,
    pub(crate) facets: FacetStore<N::Id>,
    pub(crate) assertions: BTreeMap<EdgeId, AssertionRecord<N::Id, E>>,
    pub(crate) writer: WriterId,
    pub(crate) next_edge: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(bound(
    serialize = "N: Identified + Serialize, N::Id: Serialize, E: Serialize",
    deserialize = "N: Identified + Deserialize<'de>, N::Id: Deserialize<'de>, E: Deserialize<'de>"
))]
struct Snapshot<N: Identified, E> {
    nodes: Vec<N>,
    edges: Vec<(EdgeId, N::Id, N::Id, E)>,
    derivations: Vec<(N::Id, DerivationRecord<N::Id>)>,
    #[serde(default)]
    facets: FacetStore<N::Id>,
    #[serde(default)]
    writer: WriterId,
    next_edge: u64,
    at_seq: u64,
    #[serde(default)]
    assertions: Option<Vec<AssertionRecord<N::Id, E>>>,
    #[serde(default)]
    journal_digest: Option<String>,
}

impl<N: Identified, E> Default for GraphLog<N, E> {
    fn default() -> Self {
        Self {
            graph: Graph::new(),
            log: Journal::new(),
            by_edge_id: HashMap::new(),
            by_edge_key: HashMap::new(),
            derivations: HashMap::new(),
            facets: FacetStore::new(),
            assertions: BTreeMap::new(),
            writer: WriterId::LOCAL,
            next_edge: 0,
        }
    }
}

impl<N: Identified, E> GraphLog<N, E> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_id(id: LogId) -> Self {
        let mut this = Self::new();
        this.log = Journal::with_id(id);
        this
    }

    pub fn for_writer(mut self, writer: WriterId) -> Self {
        self.writer = writer;
        self.next_edge = self
            .log
            .entries()
            .iter()
            .flat_map(|batch| batch.edits.iter())
            .filter_map(|edit| match edit {
                GraphEdit::Connect { id, .. } | GraphEdit::Assert { id, .. }
                    if id.writer == writer =>
                {
                    Some(id.counter.saturating_add(1))
                }
                _ => None,
            })
            .max()
            .unwrap_or(0);
        self
    }

    pub fn writer(&self) -> WriterId {
        self.writer
    }

    pub fn graph(&self) -> &Graph<N, E> {
        &self.graph
    }

    pub fn log(&self) -> &Journal<Batch<N, E>> {
        &self.log
    }

    pub fn revision(&self) -> u64 {
        self.log.len() as u64
    }

    pub fn edge_key(&self, id: EdgeId) -> Option<EdgeKey> {
        self.by_edge_id.get(&id).copied()
    }

    pub fn id(&self) -> Option<&LogId> {
        self.log.id()
    }

    pub fn provenance(&self) -> Option<&Provenance> {
        self.log.provenance()
    }

    pub fn derivations(&self, node: &N::Id) -> &[DerivationRecord<N::Id>] {
        self.derivations.get(node).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn facets(&self) -> &FacetStore<N::Id> {
        &self.facets
    }

    pub fn assertion(&self, id: EdgeId) -> Option<&AssertionRecord<N::Id, E>> {
        self.assertions.get(&id)
    }

    pub fn assertions(&self) -> impl Iterator<Item = &AssertionRecord<N::Id, E>> {
        self.assertions.values()
    }
}

impl<N, E> GraphLog<N, E>
where
    N: Identified + Clone + Serialize + DeserializeOwned,
    N::Id: Serialize + DeserializeOwned,
    E: Clone + Serialize + DeserializeOwned,
{
    async fn load_log<B: Backend, C: Codec>(
        slots: &SlotStore<B, C>,
        key: &str,
    ) -> Result<Journal<Batch<N, E>>, StoreError> {
        match Journal::load(slots, key).await {
            Ok(log) => Ok(log),
            Err(StoreError::Codec(_)) => {
                let legacy: Journal<GraphEdit<N, E>> = Journal::load(slots, key).await?;
                Ok(crate::commit::migrate_pre_gate(legacy))
            }
            Err(other) => Err(other),
        }
    }

    pub async fn save_log<B: Backend, C: Codec>(
        &self,
        slots: &SlotStore<B, C>,
        key: &str,
    ) -> Result<(), StoreError> {
        self.log.save(slots, key).await
    }

    pub async fn snapshot<B: Backend, C: Codec>(
        &self,
        slots: &SlotStore<B, C>,
        key: &str,
    ) -> Result<(), StoreError> {
        let nodes: Vec<N> = self.graph.nodes().map(|(_, node)| node.clone()).collect();
        let keys: Vec<NodeKey> = self.graph.nodes().map(|(key, _)| key).collect();
        let mut edges = Vec::new();
        for key in keys {
            let from_id = self.graph.node(key).expect("node present").id().clone();
            for (edge_key, target, edge) in self.graph.out_edges(key) {
                if let Some(&edge_id) = self.by_edge_key.get(&edge_key) {
                    let to_id = self
                        .graph
                        .node(target)
                        .expect("target present")
                        .id()
                        .clone();
                    edges.push((edge_id, from_id.clone(), to_id, edge.clone()));
                }
            }
        }
        let derivations: Vec<(N::Id, DerivationRecord<N::Id>)> = self
            .derivations
            .iter()
            .flat_map(|(node, records)| {
                records
                    .iter()
                    .map(move |record| (node.clone(), record.clone()))
            })
            .collect();
        let snapshot = Snapshot {
            nodes,
            edges,
            derivations,
            facets: self.facets.clone(),
            writer: self.writer,
            next_edge: self.next_edge,
            assertions: Some(self.assertions.values().cloned().collect()),
            at_seq: self.log.len() as u64,
            journal_digest: self
                .log
                .prefix_digest(self.log.len())?
                .map(|digest| digest.to_hex()),
        };
        slots.save(key, &snapshot).await
    }

    pub async fn load_full<B: Backend, C: Codec>(
        slots: &SlotStore<B, C>,
        log_key: &str,
    ) -> Result<Self, StoreError> {
        let log = Self::load_log(slots, log_key).await?;
        Ok(Self::replay(log))
    }

    pub async fn load_full_for_writer<B: Backend, C: Codec>(
        slots: &SlotStore<B, C>,
        log_key: &str,
        writer: WriterId,
    ) -> Result<Self, StoreError> {
        let log = Self::load_log(slots, log_key).await?;
        Ok(Self::replay_for_writer(log, writer))
    }

    fn summarizes_prefix_of(
        snapshot: &Snapshot<N, E>,
        log: &Journal<Batch<N, E>>,
    ) -> Result<bool, StoreError> {
        let Some(stored) = snapshot.journal_digest.as_deref() else {
            return Ok(false);
        };
        let prefix = usize::try_from(snapshot.at_seq)
            .ok()
            .and_then(|at| log.prefix_digest(at).transpose())
            .transpose()?;
        Ok(prefix.is_some_and(|prefix| prefix.to_hex() == stored))
    }

    pub async fn load_checkpointed<B: Backend, C: Codec>(
        slots: &SlotStore<B, C>,
        log_key: &str,
        snap_key: &str,
    ) -> Result<Self, StoreError> {
        let snapshot: Option<Snapshot<N, E>> = slots.load(snap_key).await?;
        let log = Self::load_log(slots, log_key).await?;
        let (mut this, tail_start) = match snapshot {
            Some(snapshot) if snapshot.assertions.is_none() => {
                if snapshot.at_seq > log.len() as u64 {
                    return Err(StoreError::Codec(format!(
                        "legacy snapshot sequence {} exceeds journal length {}",
                        snapshot.at_seq,
                        log.len()
                    )));
                }
                return Ok(Self::replay_for_writer(log, snapshot.writer));
            }
            Some(snapshot) if !Self::summarizes_prefix_of(&snapshot, &log)? => {
                return Ok(Self::replay_for_writer(log, snapshot.writer));
            }
            Some(snapshot) => Self::from_snapshot(snapshot)?,
            None => (Self::new(), 0),
        };
        if tail_start > log.len() as u64 {
            return Err(StoreError::Codec(format!(
                "snapshot sequence {tail_start} exceeds journal length {}",
                log.len()
            )));
        }
        for batch in log.from(Seq(tail_start)) {
            this.apply_batch(batch);
        }
        this.log = log;
        Ok(this)
    }
}

#[cfg(test)]
mod tests;

mod materialize;
