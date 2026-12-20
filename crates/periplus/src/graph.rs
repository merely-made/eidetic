use std::collections::HashMap;

use petgraph::Direction;
use petgraph::stable_graph::{EdgeIndex, NodeIndex, StableGraph};
use petgraph::visit::{EdgeRef, IntoNodeReferences};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::caps::{Classified, Identified, Labeled};
use crate::taxonomy::RelationClass;

pub type NodeKey = NodeIndex;

pub type EdgeKey = EdgeIndex;

pub struct Graph<N: Identified, E> {
    inner: StableGraph<N, E>,
    by_id: HashMap<N::Id, NodeKey>,
}

impl<N: Identified, E> Default for Graph<N, E> {
    fn default() -> Self {
        Self {
            inner: StableGraph::default(),
            by_id: HashMap::new(),
        }
    }
}

impl<N: Identified + Clone, E: Clone> Clone for Graph<N, E> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            by_id: self.by_id.clone(),
        }
    }
}

impl<N: Identified, E> Graph<N, E> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, node: N) -> NodeKey {
        let id = node.id().clone();
        if let Some(&key) = self.by_id.get(&id) {
            if let Some(slot) = self.inner.node_weight_mut(key) {
                *slot = node;
            }
            key
        } else {
            let key = self.inner.add_node(node);
            self.by_id.insert(id, key);
            key
        }
    }

    pub fn node(&self, key: NodeKey) -> Option<&N> {
        self.inner.node_weight(key)
    }

    pub fn node_mut(&mut self, key: NodeKey) -> Option<&mut N> {
        self.inner.node_weight_mut(key)
    }

    pub fn key_of(&self, id: &N::Id) -> Option<NodeKey> {
        self.by_id.get(id).copied()
    }

    pub fn get(&self, id: &N::Id) -> Option<&N> {
        self.key_of(id).and_then(|key| self.node(key))
    }

    pub fn remove(&mut self, key: NodeKey) -> Option<N> {
        let removed = self.inner.remove_node(key);
        if let Some(node) = &removed {
            self.by_id.remove(node.id());
        }
        removed
    }

    pub fn connect(&mut self, from: NodeKey, to: NodeKey, edge: E) -> EdgeKey {
        self.inner.add_edge(from, to, edge)
    }

    pub fn edge(&self, key: EdgeKey) -> Option<&E> {
        self.inner.edge_weight(key)
    }

    pub fn edge_mut(&mut self, key: EdgeKey) -> Option<&mut E> {
        self.inner.edge_weight_mut(key)
    }

    pub fn disconnect(&mut self, key: EdgeKey) -> Option<E> {
        self.inner.remove_edge(key)
    }

    pub fn node_count(&self) -> usize {
        self.inner.node_count()
    }

    pub fn edge_count(&self) -> usize {
        self.inner.edge_count()
    }

    pub fn nodes<'a>(&'a self) -> impl Iterator<Item = (NodeKey, &'a N)> + 'a {
        self.inner.node_references()
    }

    pub fn out_neighbors<'a>(&'a self, key: NodeKey) -> impl Iterator<Item = NodeKey> + 'a {
        self.inner.neighbors_directed(key, Direction::Outgoing)
    }

    pub fn neighbors_undirected<'a>(&'a self, key: NodeKey) -> impl Iterator<Item = NodeKey> + 'a {
        self.inner.neighbors_undirected(key)
    }

    pub fn out_edges<'a>(
        &'a self,
        key: NodeKey,
    ) -> impl Iterator<Item = (EdgeKey, NodeKey, &'a E)> + 'a {
        self.inner
            .edges_directed(key, Direction::Outgoing)
            .map(|edge| (edge.id(), edge.target(), edge.weight()))
    }

    pub fn filter_nodes<'a, P>(&'a self, mut pred: P) -> impl Iterator<Item = (NodeKey, &'a N)> + 'a
    where
        P: FnMut(&N) -> bool + 'a,
    {
        self.nodes().filter(move |(_, node)| pred(node))
    }

    pub fn incident_edges(&self, key: NodeKey) -> Vec<EdgeKey> {
        let mut edges: Vec<EdgeKey> = self
            .inner
            .edges_directed(key, Direction::Outgoing)
            .chain(self.inner.edges_directed(key, Direction::Incoming))
            .map(|edge| edge.id())
            .collect();
        edges.sort();
        edges.dedup();
        edges
    }

    pub fn contains_node(&self, key: NodeKey) -> bool {
        self.inner.contains_node(key)
    }

    pub fn node_weights_mut(&mut self) -> impl Iterator<Item = &mut N> {
        self.inner.node_weights_mut()
    }

    pub fn inner(&self) -> &StableGraph<N, E> {
        &self.inner
    }
}

impl<N: Identified + Labeled, E> Graph<N, E> {
    pub fn nodes_tagged<'a>(&'a self, tag: &'a str) -> impl Iterator<Item = (NodeKey, &'a N)> + 'a {
        self.filter_nodes(move |node| node.tags().iter().any(|t| t == tag))
    }
}

impl<N: Identified, E: Classified> Graph<N, E> {
    pub fn out_edges_of_class<'a>(
        &'a self,
        key: NodeKey,
        class: &'a RelationClass,
    ) -> impl Iterator<Item = (EdgeKey, NodeKey)> + 'a {
        self.out_edges(key)
            .filter(move |(_, _, edge)| &edge.class() == class)
            .map(|(edge, target, _)| (edge, target))
    }
}

impl<N, E> Serialize for Graph<N, E>
where
    N: Identified + Serialize,
    E: Serialize,
{
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.inner.serialize(serializer)
    }
}

impl<'de, N, E> Deserialize<'de> for Graph<N, E>
where
    N: Identified + Deserialize<'de>,
    E: Deserialize<'de>,
{
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let inner = StableGraph::<N, E>::deserialize(deserializer)?;
        let mut by_id = HashMap::new();
        for key in inner.node_indices() {
            if let Some(node) = inner.node_weight(key) {
                if by_id.insert(node.id().clone(), key).is_some() {
                    return Err(serde::de::Error::custom("duplicate stable node identity"));
                }
            }
        }
        Ok(Self { inner, by_id })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::caps::Predicated;
    use crate::container::{Container, Relation};
    use crate::taxonomy::{Recognized, RelationClass};

    fn seed() -> Graph<Container, Relation> {
        let mut g = Graph::new();
        let a = g.insert(
            Container::new("a")
                .with_address("https://a.test/")
                .with_title("Article A")
                .with_tag("research"),
        );
        let b = g.insert(
            Container::new("b")
                .with_title("Article B")
                .with_tag("research"),
        );
        let c = g.insert(Container::new("c").with_tag("aside"));
        g.connect(
            a,
            b,
            Relation::new(RelationClass::recognized(Recognized::Cites)),
        );
        g.connect(a, c, Relation::new(RelationClass::app("mere", 1)));
        g
    }

    #[test]
    fn builds_and_counts() {
        let g = seed();
        assert_eq!(g.node_count(), 3);
        assert_eq!(g.edge_count(), 2);
    }

    #[test]
    fn lookup_by_identity() {
        let g = seed();
        let key = g.key_of(&"a".to_string()).expect("a present");
        assert_eq!(g.node(key).unwrap().title(), Some("Article A"));
        assert!(g.get(&"missing".to_string()).is_none());
    }

    #[test]
    fn insert_upserts_on_identity() {
        let mut g = seed();
        let before = g.node_count();
        let key = g.insert(Container::new("a").with_title("Renamed A"));
        assert_eq!(g.node_count(), before, "same id does not add a node");
        assert_eq!(g.node(key).unwrap().title(), Some("Renamed A"));
    }

    #[test]
    fn query_neighbors_and_out_edges() {
        let g = seed();
        let a = g.key_of(&"a".to_string()).unwrap();
        assert_eq!(g.out_neighbors(a).count(), 2);
        let cites: Vec<_> = g
            .out_edges_of_class(a, &RelationClass::recognized(Recognized::Cites))
            .collect();
        assert_eq!(cites.len(), 1, "one cites edge from a");
        let (edge, target) = cites[0];
        assert_eq!(g.node(target).unwrap().id, "b");
        assert_eq!(
            g.edge(edge).unwrap().predicate(),
            Some("urn:chart:rel:cites")
        );
    }

    #[test]
    fn filter_by_tag_via_labeled_capability() {
        let g = seed();
        let mut tagged: Vec<_> = g
            .nodes_tagged("research")
            .map(|(_, n)| n.id.clone())
            .collect();
        tagged.sort();
        assert_eq!(tagged, vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn remove_drops_node_and_deindexes() {
        let mut g = seed();
        let a = g.key_of(&"a".to_string()).unwrap();
        g.remove(a);
        assert_eq!(g.node_count(), 2);
        assert!(g.get(&"a".to_string()).is_none(), "identity index updated");
    }

    #[test]
    fn deserialization_refuses_duplicate_stable_node_identities() {
        let mut inner = StableGraph::<Container, Relation>::new();
        let first = inner.add_node(Container::new("same").with_title("first"));
        let second = inner.add_node(Container::new("same").with_title("second"));
        inner.add_edge(
            first,
            second,
            Relation::new(RelationClass::recognized(Recognized::Cites)),
        );
        let encoded = serde_json::to_string(&inner).unwrap();
        let result = serde_json::from_str::<Graph<Container, Relation>>(&encoded);
        assert!(
            matches!(result, Err(error) if error.to_string().contains("duplicate stable node identity"))
        );
    }

    #[test]
    fn serde_round_trip_rebuilds_the_id_index() {
        let g = seed();
        let json = serde_json::to_string(&g).unwrap();
        let back: Graph<Container, Relation> = serde_json::from_str(&json).unwrap();
        assert_eq!(back.node_count(), 3);
        assert_eq!(back.edge_count(), 2);
        let a = back
            .get(&"a".to_string())
            .expect("a found by id after load");
        assert_eq!(a.title(), Some("Article A"));
    }
}
