use muniment::LogId;
use muniment::{Backend, Codec, SlotStore, StoreError, WriteOp};

use crate::caps::{GraphBearing, Identified};
use crate::commit::{Author, CommitError, Committed, EditSpec};
use crate::spine::GraphLog;

pub fn log_slot(id: &LogId) -> String {
    format!("nested/{}/log", id.as_str())
}

pub fn snap_slot(id: &LogId) -> String {
    format!("nested/{}/snap", id.as_str())
}

pub fn archived_log_slot(id: &LogId) -> String {
    format!("archive/nested/{}/log", id.as_str())
}

pub fn archived_snap_slot(id: &LogId) -> String {
    format!("archive/nested/{}/snap", id.as_str())
}

pub async fn archive_nested<B: Backend>(backend: &B, id: &LogId) -> Result<bool, StoreError> {
    let Some(log_bytes) = backend.get(&log_slot(id)).await? else {
        return Ok(false);
    };
    let mut ops = vec![
        WriteOp::Put {
            key: archived_log_slot(id),
            value: log_bytes,
        },
        WriteOp::Delete { key: log_slot(id) },
    ];
    if let Some(snap_bytes) = backend.get(&snap_slot(id)).await? {
        ops.push(WriteOp::Put {
            key: archived_snap_slot(id),
            value: snap_bytes,
        });
        ops.push(WriteOp::Delete { key: snap_slot(id) });
    }
    backend.apply(&ops).await?;
    Ok(true)
}

impl<N: Identified + GraphBearing, E> GraphLog<N, E> {
    pub fn nested_of(&self, id: &N::Id) -> Option<LogId> {
        let key = self.graph().key_of(id)?;
        self.graph().node(key)?.nested().cloned()
    }

    pub fn live_nested(&self) -> Vec<LogId> {
        self.graph()
            .nodes()
            .filter_map(|(_, node)| node.nested().cloned())
            .collect()
    }

    fn borne_by_another(&self, id: &N::Id, nested: &LogId) -> bool {
        self.graph()
            .nodes()
            .any(|(_, node)| node.nested() == Some(nested) && node.id() != id)
    }
}

impl<N, E> GraphLog<N, E>
where
    N: Identified + GraphBearing + Clone,
    E: Clone,
{
    pub fn commit_bearing_batch(
        &mut self,
        author: Author,
        expected: u64,
        specs: Vec<EditSpec<N, E>>,
    ) -> Result<Committed, CommitError<N::Id>> {
        if let Some(own) = self.id().cloned() {
            for spec in &specs {
                if let EditSpec::InsertNode(node) = spec
                    && node.nested() == Some(&own)
                {
                    return Err(CommitError::SelfBearing(own));
                }
            }
        }
        self.commit_batch(author, expected, specs)
    }

    pub async fn remove_bearing_node<B: Backend, C: Codec>(
        &mut self,
        slots: &SlotStore<B, C>,
        author: &Author,
        id: &N::Id,
    ) -> Result<Option<LogId>, StoreError> {
        let nested = self
            .nested_of(id)
            .filter(|nested_id| !self.borne_by_another(id, nested_id));
        if let Some(nested_id) = &nested {
            archive_nested(slots.backend(), nested_id).await?;
        }
        self.remove_node(author, id);
        Ok(nested)
    }

    pub async fn recover_archived_bearings<B: Backend, C: Codec>(
        &mut self,
        slots: &SlotStore<B, C>,
        author: &Author,
    ) -> Result<Vec<LogId>, StoreError> {
        let bearings: Vec<(N::Id, LogId)> = self
            .graph()
            .nodes()
            .filter_map(|(_, node)| node.nested().map(|nid| (node.id().clone(), nid.clone())))
            .collect();
        let mut recovered = Vec::new();
        for (node_id, nested_id) in bearings {
            let live = slots.backend().get(&log_slot(&nested_id)).await?.is_some();
            let archived = slots
                .backend()
                .get(&archived_log_slot(&nested_id))
                .await?
                .is_some();
            if !live && archived {
                self.remove_node(author, &node_id);
                recovered.push(nested_id);
            }
        }
        Ok(recovered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::{Container, Relation};
    use crate::graph::{Graph, NodeKey};
    use crate::taxonomy::{Recognized, RelationClass};
    use muniment::{JsonSlots, MemoryBackend};

    fn fingerprint(graph: &Graph<Container, Relation>) -> (Vec<String>, Vec<(String, String)>) {
        let mut nodes: Vec<String> = graph.nodes().map(|(_, n)| n.id.clone()).collect();
        nodes.sort();
        let keys: Vec<NodeKey> = graph.nodes().map(|(k, _)| k).collect();
        let mut edges = Vec::new();
        for key in keys {
            let from = graph.node(key).unwrap().id.clone();
            for (_, target, _) in graph.out_edges(key) {
                edges.push((from.clone(), graph.node(target).unwrap().id.clone()));
            }
        }
        edges.sort();
        (nodes, edges)
    }

    fn cites() -> Relation {
        Relation::new(RelationClass::recognized(Recognized::Cites))
    }

    fn keeper() -> Author {
        Author::new("keeper")
    }

    #[test]
    fn bearing_node_round_trips_persist_and_replay() {
        pollster::block_on(async {
            let slots = JsonSlots::new(MemoryBackend::new());

            let nid = LogId::new("servitor.trail");
            let mut nested = GraphLog::<Container, Relation>::with_id(nid.clone());
            nested.insert_node(&keeper(), Container::new("grant"));
            nested.insert_node(&keeper(), Container::new("cursor"));
            nested.connect(
                &keeper(),
                &"grant".to_string(),
                &"cursor".to_string(),
                cites(),
            );
            nested.save_log(&slots, &log_slot(&nid)).await.unwrap();

            let mut parent = GraphLog::<Container, Relation>::new();
            parent.insert_node(
                &keeper(),
                Container::new("servitor").with_nested(nid.clone()),
            );
            parent.save_log(&slots, "parent/log").await.unwrap();

            let parent_back = GraphLog::<Container, Relation>::load_full(&slots, "parent/log")
                .await
                .unwrap();
            let followed = parent_back
                .nested_of(&"servitor".to_string())
                .expect("the bearing survived replay");
            assert_eq!(followed, nid);
            let nested_back =
                GraphLog::<Container, Relation>::load_full(&slots, &log_slot(&followed))
                    .await
                    .unwrap();
            assert_eq!(
                fingerprint(nested_back.graph()),
                fingerprint(nested.graph())
            );
            assert_eq!(nested_back.id(), Some(&nid), "identity survives the trip");
            assert_eq!(parent_back.live_nested(), vec![nid]);
        });
    }

    #[test]
    fn removing_a_bearing_node_archives_never_orphans() {
        pollster::block_on(async {
            let slots = JsonSlots::new(MemoryBackend::new());

            let nid = LogId::new("servitor.trail");
            let mut nested = GraphLog::<Container, Relation>::with_id(nid.clone());
            nested.insert_node(&keeper(), Container::new("grant"));
            nested.save_log(&slots, &log_slot(&nid)).await.unwrap();
            nested.snapshot(&slots, &snap_slot(&nid)).await.unwrap();

            let mut parent = GraphLog::<Container, Relation>::new();
            parent.insert_node(
                &keeper(),
                Container::new("servitor").with_nested(nid.clone()),
            );
            parent.insert_node(&keeper(), Container::new("plain"));

            let archived = parent
                .remove_bearing_node(&slots, &keeper(), &"servitor".to_string())
                .await
                .unwrap();
            assert_eq!(archived, Some(nid.clone()));

            assert!(
                slots.keys("nested/").await.unwrap().is_empty(),
                "no live slots remain"
            );
            let mut moved = slots.keys("archive/nested/").await.unwrap();
            moved.sort();
            assert_eq!(
                moved,
                vec![archived_log_slot(&nid), archived_snap_slot(&nid)]
            );

            let archived_back =
                GraphLog::<Container, Relation>::load_full(&slots, &archived_log_slot(&nid))
                    .await
                    .unwrap();
            assert_eq!(archived_back.graph().node_count(), 1);

            let replayed = GraphLog::replay(parent.log().clone());
            assert_eq!(replayed.graph().node_count(), 1);
            assert!(replayed.live_nested().is_empty());

            let none = parent
                .remove_bearing_node(&slots, &keeper(), &"plain".to_string())
                .await
                .unwrap();
            assert_eq!(none, None);
            assert_eq!(parent.graph().node_count(), 0);
        });
    }

    #[test]
    fn a_node_cannot_bear_the_graph_it_lives_in() {
        let own = LogId::new("parent");
        let mut parent = GraphLog::<Container, Relation>::with_id(own.clone());
        let err = parent
            .commit_bearing_batch(
                keeper(),
                parent.revision(),
                vec![EditSpec::InsertNode(
                    Container::new("ouroboros").with_nested(own.clone()),
                )],
            )
            .unwrap_err();
        assert_eq!(err, CommitError::SelfBearing(own));
        assert_eq!(parent.graph().node_count(), 0, "nothing applied");

        let ok = parent.commit_bearing_batch(
            keeper(),
            parent.revision(),
            vec![EditSpec::InsertNode(
                Container::new("servitor").with_nested(LogId::new("other")),
            )],
        );
        assert!(ok.is_ok());
    }

    #[test]
    fn a_crash_between_archive_and_parent_save_recovers_idempotently() {
        pollster::block_on(async {
            let slots = JsonSlots::new(MemoryBackend::new());

            let nid = LogId::new("servitor.trail");
            let mut nested = GraphLog::<Container, Relation>::with_id(nid.clone());
            nested.insert_node(&keeper(), Container::new("grant"));
            nested.save_log(&slots, &log_slot(&nid)).await.unwrap();

            let mut parent = GraphLog::<Container, Relation>::new();
            parent.insert_node(
                &keeper(),
                Container::new("servitor").with_nested(nid.clone()),
            );
            parent.save_log(&slots, "parent/log").await.unwrap();

            archive_nested(slots.backend(), &nid).await.unwrap();

            let mut reloaded = GraphLog::<Container, Relation>::load_full(&slots, "parent/log")
                .await
                .unwrap();
            assert_eq!(
                reloaded.live_nested(),
                vec![nid.clone()],
                "the stale bearing survived"
            );

            let recovered = reloaded
                .recover_archived_bearings(&slots, &keeper())
                .await
                .unwrap();
            assert_eq!(
                recovered,
                vec![nid.clone()],
                "recovery completed the removal"
            );
            assert!(reloaded.live_nested().is_empty());
            reloaded.save_log(&slots, "parent/log").await.unwrap();

            let again = reloaded
                .recover_archived_bearings(&slots, &keeper())
                .await
                .unwrap();
            assert!(again.is_empty());

            let healthy = LogId::new("servitor.healthy");
            let mut h = GraphLog::<Container, Relation>::with_id(healthy.clone());
            h.insert_node(&keeper(), Container::new("grant"));
            h.save_log(&slots, &log_slot(&healthy)).await.unwrap();
            reloaded.insert_node(&keeper(), Container::new("s2").with_nested(healthy.clone()));
            let untouched = reloaded
                .recover_archived_bearings(&slots, &keeper())
                .await
                .unwrap();
            assert!(untouched.is_empty());
            assert_eq!(reloaded.live_nested(), vec![healthy]);
        });
    }

    async fn two_bearers_of_one_graph(
        slots: &SlotStore<MemoryBackend, muniment::JsonCodec>,
        nid: &LogId,
    ) -> GraphLog<Container, Relation> {
        let mut nested = GraphLog::<Container, Relation>::with_id(nid.clone());
        nested.insert_node(&keeper(), Container::new("content"));
        nested.save_log(slots, &log_slot(nid)).await.unwrap();
        let mut parent = GraphLog::<Container, Relation>::new();
        parent.insert_node(&keeper(), Container::new("first").with_nested(nid.clone()));
        parent.insert_node(&keeper(), Container::new("second").with_nested(nid.clone()));
        parent
    }

    #[test]
    fn removing_one_bearer_leaves_a_shared_nested_graph_live_for_the_others() {
        pollster::block_on(async {
            let slots = JsonSlots::new(MemoryBackend::new());
            let nid = LogId::new("shared-child");
            let mut parent = two_bearers_of_one_graph(&slots, &nid).await;

            let archived = parent
                .remove_bearing_node(&slots, &keeper(), &"first".to_string())
                .await
                .unwrap();

            assert_eq!(archived, None, "another bearer still needs it");
            assert!(parent.graph().get(&"first".to_string()).is_none());
            assert!(parent.graph().get(&"second".to_string()).is_some());
            assert_eq!(slots.keys("nested/").await.unwrap(), vec![log_slot(&nid)]);
            assert!(slots.keys("archive/nested/").await.unwrap().is_empty());

            let recovered = parent
                .recover_archived_bearings(&slots, &keeper())
                .await
                .unwrap();
            assert!(recovered.is_empty(), "the other bearer is not pending removal");
            assert!(parent.graph().get(&"second".to_string()).is_some());
        });
    }

    #[test]
    fn the_last_bearer_to_leave_archives_a_shared_nested_graph() {
        pollster::block_on(async {
            let slots = JsonSlots::new(MemoryBackend::new());
            let nid = LogId::new("shared-child");
            let mut parent = two_bearers_of_one_graph(&slots, &nid).await;

            parent
                .remove_bearing_node(&slots, &keeper(), &"first".to_string())
                .await
                .unwrap();
            let archived = parent
                .remove_bearing_node(&slots, &keeper(), &"second".to_string())
                .await
                .unwrap();

            assert_eq!(archived, Some(nid.clone()));
            assert!(slots.keys("nested/").await.unwrap().is_empty());
            assert_eq!(
                slots.keys("archive/nested/").await.unwrap(),
                vec![archived_log_slot(&nid)]
            );
        });
    }

    #[test]
    fn pre_nesting_containers_still_deserialize() {
        let old =
            r#"{"id":"a","addresses":[],"content":null,"media_type":null,"title":null,"tags":[]}"#;
        let container: Container = serde_json::from_str(old).unwrap();
        assert!(container.nested.is_none(), "absent field defaults to None");
    }
}
