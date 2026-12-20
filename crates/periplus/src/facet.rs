use std::collections::BTreeMap;
use std::fmt;
use std::hash::Hash;
use std::sync::Arc;

use rpds::HashTrieMapSync;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FacetId(pub String);

impl FacetId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FacetError {
    pub facet: FacetId,
    pub reason: String,
}

impl fmt::Display for FacetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "facet `{}` invalid: {}", self.facet.0, self.reason)
    }
}

impl std::error::Error for FacetError {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpiringFacet<T> {
    pub value: T,
    pub expires_at_revision: u64,
}

impl<T> ExpiringFacet<T> {
    pub fn new(value: T, expires_at_revision: u64) -> Self {
        Self {
            value,
            expires_at_revision,
        }
    }

    pub fn is_live_at(&self, revision: u64) -> bool {
        revision < self.expires_at_revision
    }

    pub fn value_at(&self, revision: u64) -> Option<&T> {
        self.is_live_at(revision).then_some(&self.value)
    }

    pub fn into_value_at(self, revision: u64) -> Option<T> {
        self.is_live_at(revision).then_some(self.value)
    }
}

pub trait FacetValidator {
    fn validate(&self, facet_id: &FacetId, value: &Value) -> Result<(), FacetError>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AcceptAll;

impl FacetValidator for AcceptAll {
    fn validate(&self, _facet_id: &FacetId, _value: &Value) -> Result<(), FacetError> {
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NodeFacets {
    #[serde(flatten)]
    facets: BTreeMap<FacetId, Value>,
}

impl NodeFacets {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, facet_id: &FacetId) -> Option<&Value> {
        self.facets.get(facet_id)
    }

    pub fn has(&self, facet_id: &FacetId) -> bool {
        self.facets.contains_key(facet_id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&FacetId, &Value)> {
        self.facets.iter()
    }

    pub fn len(&self) -> usize {
        self.facets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.facets.is_empty()
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(bound(
    serialize = "Id: Ord + Hash + Serialize",
    deserialize = "Id: Ord + Hash + Deserialize<'de>"
))]
pub struct FacetStore<Id: Ord + Hash> {
    #[serde(with = "shared_entries")]
    nodes: Nodes<Id>,
}

type Nodes<Id> = HashTrieMapSync<Id, Arc<NodeFacets>>;

fn in_order<Id: Ord + Hash>(nodes: &Nodes<Id>) -> Vec<(&Id, &Arc<NodeFacets>)> {
    let mut sorted: Vec<_> = nodes.iter().collect();
    sorted.sort_unstable_by_key(|(id, _)| *id);
    sorted
}

mod shared_entries {
    use super::{BTreeMap, Hash, NodeFacets, Nodes, in_order};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::sync::Arc;

    pub(super) fn serialize<Id: Ord + Hash + Serialize, S: Serializer>(
        nodes: &Nodes<Id>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_map(in_order(nodes).into_iter().map(|(id, f)| (id, &**f)))
    }

    pub(super) fn deserialize<'de, Id: Ord + Hash + Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Nodes<Id>, D::Error> {
        let nodes = BTreeMap::<Id, NodeFacets>::deserialize(deserializer)?;
        Ok(nodes.into_iter().map(|(id, f)| (id, Arc::new(f))).collect())
    }
}

impl<Id: Ord + Hash + fmt::Debug> fmt::Debug for FacetStore<Id> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        struct Map<'a, Id: Ord + Hash>(&'a Nodes<Id>);
        impl<Id: Ord + Hash + fmt::Debug> fmt::Debug for Map<'_, Id> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_map().entries(in_order(self.0)).finish()
            }
        }
        f.debug_struct("FacetStore")
            .field("nodes", &Map(&self.nodes))
            .finish()
    }
}

impl<Id: Ord + Hash> Default for FacetStore<Id> {
    fn default() -> Self {
        Self {
            nodes: Nodes::default(),
        }
    }
}

impl<Id: Ord + Hash + Clone> FacetStore<Id> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(
        &mut self,
        node: Id,
        facet_id: FacetId,
        value: Value,
        validator: &impl FacetValidator,
    ) -> Result<(), FacetError> {
        validator.validate(&facet_id, &value)?;
        match self.nodes.get_mut(&node) {
            Some(facets) => drop(Arc::make_mut(facets).facets.insert(facet_id, value)),
            None => {
                let facets = NodeFacets {
                    facets: BTreeMap::from([(facet_id, value)]),
                };
                self.nodes.insert_mut(node, Arc::new(facets));
            },
        }
        Ok(())
    }

    fn node_mut(&mut self, node: &Id) -> &mut NodeFacets {
        let facets = self.nodes.get_mut(node).expect("a held node");
        Arc::make_mut(facets)
    }

    pub fn get(&self, node: &Id, facet_id: &FacetId) -> Option<&Value> {
        self.nodes.get(node)?.facets.get(facet_id)
    }

    pub fn facets_of(&self, node: &Id) -> Option<&NodeFacets> {
        self.nodes.get(node).map(|facets| &**facets)
    }

    pub fn remove(&mut self, node: &Id, facet_id: &FacetId) -> Option<Value> {
        if !self.nodes.get(node)?.has(facet_id) {
            return None;
        }
        let facets = self.node_mut(node);
        let removed = facets.facets.remove(facet_id);
        if facets.is_empty() {
            self.nodes.remove_mut(node);
        }
        removed
    }

    pub fn remove_node(&mut self, node: &Id) -> Option<NodeFacets> {
        let removed = self.nodes.get(node).cloned()?;
        self.nodes.remove_mut(node);
        Some(Arc::unwrap_or_clone(removed))
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.values().all(|facets| facets.is_empty())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Id, &NodeFacets)> {
        in_order(&self.nodes).into_iter().map(|(id, facets)| (id, &**facets))
    }

    pub fn unshared_nodes<'a>(&'a self, other: &'a Self) -> Vec<&'a Id> {
        if self.nodes.ptr_eq(&other.nodes) {
            return Vec::new();
        }
        let differs = |(id, x): (&'a Id, &Arc<NodeFacets>)| {
            other.nodes.get(id).is_none_or(|y| !Arc::ptr_eq(x, y)).then_some(id)
        };
        let mut unshared: Vec<&Id> = self.nodes.iter().filter_map(differs).collect();
        unshared.extend(other.nodes.keys().filter(|id| !self.nodes.contains_key(*id)));
        unshared.sort_unstable();
        unshared
    }

    pub fn overlay(&mut self, other: Self) {
        for (node, facets) in other.nodes.iter() {
            if !self.nodes.contains_key(node) {
                self.nodes.insert_mut(node.clone(), Arc::clone(facets));
                continue;
            }
            let incoming = facets.facets.clone();
            self.node_mut(node).facets.extend(incoming);
        }
    }
}

impl<Id> FacetStore<Id>
where
    Id: Ord + Hash + Clone + Serialize + serde::de::DeserializeOwned,
{
    pub async fn save<B, C>(
        &self,
        slots: &muniment::SlotStore<B, C>,
        key: &str,
    ) -> Result<(), muniment::StoreError>
    where
        B: muniment::Backend,
        C: muniment::Codec,
    {
        slots.save(key, self).await
    }

    pub async fn load<B, C>(
        slots: &muniment::SlotStore<B, C>,
        key: &str,
    ) -> Result<Self, muniment::StoreError>
    where
        B: muniment::Backend,
        C: muniment::Codec,
    {
        Ok(slots.load(key).await?.unwrap_or_default())
    }
}

#[cfg(test)]
#[path = "facet_vectors.rs"]
mod vectors;

#[cfg(test)]
#[path = "facet_sharing_tests.rs"]
mod sharing_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use muniment::{JsonSlots, MemoryBackend};
    use serde_json::json;

    struct RejectFacet(&'static str);
    impl FacetValidator for RejectFacet {
        fn validate(&self, facet_id: &FacetId, _value: &Value) -> Result<(), FacetError> {
            if facet_id.as_str() == self.0 {
                Err(FacetError {
                    facet: facet_id.clone(),
                    reason: "rejected by test validator".into(),
                })
            } else {
                Ok(())
            }
        }
    }

    fn viewer() -> FacetId {
        FacetId::new("web.viewer")
    }

    #[test]
    fn expiring_facets_are_live_before_the_revision_boundary_only() {
        let envelope = ExpiringFacet::new(json!({ "level": 7 }), 12);
        assert_eq!(envelope.value_at(11), Some(&json!({ "level": 7 })));
        assert_eq!(envelope.value_at(12), None);
        assert_eq!(envelope.value_at(13), None);

        let wire = serde_json::to_value(&envelope).unwrap();
        let restored: ExpiringFacet<Value> = serde_json::from_value(wire).unwrap();
        assert_eq!(restored, envelope);
    }

    #[test]
    fn a_facet_sets_and_reads_back() {
        let mut store: FacetStore<String> = FacetStore::new();
        store
            .set(
                "n1".into(),
                viewer(),
                json!({ "mode": "reader" }),
                &AcceptAll,
            )
            .unwrap();
        assert_eq!(
            store.get(&"n1".to_string(), &viewer()),
            Some(&json!({ "mode": "reader" }))
        );
        assert!(
            store.facets_of(&"n2".to_string()).is_none(),
            "other nodes have none"
        );
    }

    #[test]
    fn the_validator_seam_refuses_and_stores_nothing() {
        let mut store: FacetStore<String> = FacetStore::new();
        let err = store
            .set(
                "n1".into(),
                viewer(),
                json!(true),
                &RejectFacet("web.viewer"),
            )
            .unwrap_err();
        assert_eq!(err.facet, viewer());
        assert!(
            store.get(&"n1".to_string(), &viewer()).is_none(),
            "rejected: nothing stored"
        );
        store
            .set(
                "n1".into(),
                FacetId::new("note.pin"),
                json!(1),
                &RejectFacet("web.viewer"),
            )
            .unwrap();
        assert!(
            store
                .get(&"n1".to_string(), &FacetId::new("note.pin"))
                .is_some()
        );
    }

    #[test]
    fn removing_a_facet_prunes_an_emptied_node() {
        let mut store: FacetStore<String> = FacetStore::new();
        store
            .set("n1".into(), viewer(), json!("x"), &AcceptAll)
            .unwrap();
        assert_eq!(store.remove(&"n1".to_string(), &viewer()), Some(json!("x")));
        assert!(
            store.facets_of(&"n1".to_string()).is_none(),
            "emptied node dropped"
        );
    }

    #[test]
    fn overlay_replaces_matching_values_and_preserves_foreign_facets() {
        let node = "n1".to_string();
        let mut base: FacetStore<String> = FacetStore::new();
        base.set(
            node.clone(),
            FacetId::new("visit.history"),
            json!({"last": 1}),
            &AcceptAll,
        )
        .unwrap();
        base.set(
            node.clone(),
            FacetId::new("foreign.keep"),
            json!(true),
            &AcceptAll,
        )
        .unwrap();

        let mut sidecar: FacetStore<String> = FacetStore::new();
        sidecar
            .set(
                node.clone(),
                FacetId::new("visit.history"),
                json!({"last": 2}),
                &AcceptAll,
            )
            .unwrap();
        sidecar
            .set(
                node.clone(),
                FacetId::new("web.viewer"),
                json!("reader"),
                &AcceptAll,
            )
            .unwrap();

        base.overlay(sidecar);

        assert_eq!(
            base.get(&node, &FacetId::new("visit.history")),
            Some(&json!({"last": 2}))
        );
        assert_eq!(
            base.get(&node, &FacetId::new("foreign.keep")),
            Some(&json!(true))
        );
        assert_eq!(
            base.get(&node, &FacetId::new("web.viewer")),
            Some(&json!("reader"))
        );
    }

    #[test]
    fn an_unknown_facet_id_survives_a_round_trip() {
        pollster::block_on(async {
            let slots = JsonSlots::new(MemoryBackend::new());
            let mut store: FacetStore<String> = FacetStore::new();
            let foreign = FacetId::new("some-other-app.exotic");
            store
                .set(
                    "n1".into(),
                    foreign.clone(),
                    json!({ "k": [1, 2, 3] }),
                    &AcceptAll,
                )
                .unwrap();
            store
                .set("n1".into(), viewer(), json!("reader"), &AcceptAll)
                .unwrap();
            store.save(&slots, "facets").await.unwrap();

            let restored = FacetStore::<String>::load(&slots, "facets").await.unwrap();
            assert_eq!(restored, store, "the whole store round-trips");
            assert_eq!(
                restored.get(&"n1".to_string(), &foreign),
                Some(&json!({ "k": [1, 2, 3] })),
                "the unknown facet is preserved untouched"
            );
        });
    }

    #[test]
    fn absent_slot_loads_an_empty_store() {
        pollster::block_on(async {
            let slots = JsonSlots::new(MemoryBackend::new());
            let store = FacetStore::<String>::load(&slots, "never-saved")
                .await
                .unwrap();
            assert!(store.is_empty());
        });
    }
}
