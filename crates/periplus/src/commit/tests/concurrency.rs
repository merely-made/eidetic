use super::*;

#[test]
fn two_offline_writers_mint_distinct_edge_ids() {
    let alice = Author::new("alice");
    let bob = Author::new("bob");

    let mut a = GraphLog::<Container, Relation>::new().for_writer(writer(0xa1));
    a.insert_node(&alice, Container::new("a"));
    a.insert_node(&alice, Container::new("b"));
    let a_edge = a
        .connect(&alice, &"a".to_string(), &"b".to_string(), cites())
        .expect("alice connects her own pair");

    let mut b = GraphLog::<Container, Relation>::new().for_writer(writer(0xb2));
    b.insert_node(&bob, Container::new("c"));
    b.insert_node(&bob, Container::new("d"));
    let b_edge = b
        .connect(&bob, &"c".to_string(), &"d".to_string(), cites())
        .expect("bob connects his own pair");

    assert_ne!(
        a_edge, b_edge,
        "distinct replicas mint distinct ids for distinct edges"
    );
    assert_eq!(
        a_edge.counter, b_edge.counter,
        "the counters still collide; the writer half is what separates them"
    );
}

#[test]
fn a_merged_journal_addresses_both_writers_edges() {
    let alice = Author::new("alice");
    let bob = Author::new("bob");

    let mut a = GraphLog::<Container, Relation>::new().for_writer(writer(0xa1));
    a.insert_node(&alice, Container::new("a"));
    a.insert_node(&alice, Container::new("b"));
    let a_edge = a
        .connect(&alice, &"a".to_string(), &"b".to_string(), cites())
        .expect("alice connects");

    let mut b = GraphLog::<Container, Relation>::new().for_writer(writer(0xb2));
    b.insert_node(&bob, Container::new("c"));
    b.insert_node(&bob, Container::new("d"));
    let b_edge = b
        .connect(&bob, &"c".to_string(), &"d".to_string(), cites())
        .expect("bob connects");

    let mut merged = Journal::new();
    for batch in a.log().entries().iter().chain(b.log().entries()) {
        merged.append(batch.clone());
    }
    let merged = GraphLog::<Container, Relation>::replay(merged);

    assert_eq!(
        merged.graph().edge_count(),
        2,
        "both edges survive the merge"
    );
    let a_key = merged
        .edge_key(a_edge)
        .expect("alice's edge is addressable");
    let b_key = merged.edge_key(b_edge).expect("bob's edge is addressable");
    assert_ne!(a_key, b_key, "each id names a different edge");
}

#[test]
fn replaying_a_peers_edits_does_not_advance_our_counter() {
    let alice = Author::new("alice");
    let bob = Author::new("bob");

    let mut b = GraphLog::<Container, Relation>::new().for_writer(writer(0xb2));
    b.insert_node(&bob, Container::new("c"));
    b.insert_node(&bob, Container::new("d"));
    for _ in 0..5 {
        b.connect(&bob, &"c".to_string(), &"d".to_string(), cites())
            .expect("bob connects repeatedly");
    }

    let mut merged = Journal::new();
    for batch in b.log().entries() {
        merged.append(batch.clone());
    }
    let mut a = GraphLog::<Container, Relation>::replay(merged).for_writer(writer(0xa1));
    a.insert_node(&alice, Container::new("a"));
    a.insert_node(&alice, Container::new("b"));
    let a_edge = a
        .connect(&alice, &"a".to_string(), &"b".to_string(), cites())
        .expect("alice connects");

    assert_eq!(
        a_edge,
        EdgeId::new(writer(0xa1), 0),
        "alice starts her own range at zero, undisturbed by bob's five edges"
    );
}

fn merge(
    first: &GraphLog<Container, Relation>,
    second: &GraphLog<Container, Relation>,
) -> GraphLog<Container, Relation> {
    let mut merged = Journal::new();
    for batch in first.log().entries().iter().chain(second.log().entries()) {
        merged.append(batch.clone());
    }
    GraphLog::replay(merged)
}

fn merge_divergent(
    base: &GraphLog<Container, Relation>,
    first: &GraphLog<Container, Relation>,
    second: &GraphLog<Container, Relation>,
) -> GraphLog<Container, Relation> {
    let shared = base.log().entries().len();
    let mut merged = Journal::new();
    for batch in base
        .log()
        .entries()
        .iter()
        .chain(first.log().entries().iter().skip(shared))
        .chain(second.log().entries().iter().skip(shared))
    {
        merged.append(batch.clone());
    }
    GraphLog::replay(merged)
}

#[test]
fn remove_wins_over_a_concurrent_connect_in_either_order() {
    let alice = Author::new("alice");
    let bob = Author::new("bob");

    let mut base = GraphLog::<Container, Relation>::new();
    base.insert_node(&alice, Container::new("a"));
    base.insert_node(&alice, Container::new("b"));

    let mut remover = GraphLog::replay(base.log().clone()).for_writer(writer(0xa1));
    remover.remove_node(&alice, &"a".to_string());

    let mut connector = GraphLog::replay(base.log().clone()).for_writer(writer(0xb2));
    connector
        .connect(&bob, &"a".to_string(), &"b".to_string(), cites())
        .expect("bob connects before he learns of the removal");

    for (label, merged) in [
        (
            "remove then connect",
            merge_divergent(&base, &remover, &connector),
        ),
        (
            "connect then remove",
            merge_divergent(&base, &connector, &remover),
        ),
    ] {
        assert!(
            merged.graph().key_of(&"a".to_string()).is_none(),
            "{label}: the removed node stays removed"
        );
        assert_eq!(
            merged.graph().edge_count(),
            0,
            "{label}: the concurrent edge does not survive the removal"
        );
    }
}

#[test]
fn concurrent_node_edits_are_whole_node_last_writer_wins() {
    let alice = Author::new("alice");
    let bob = Author::new("bob");

    let mut a = GraphLog::<Container, Relation>::new().for_writer(writer(0xa1));
    a.insert_node(&alice, Container::new("n").with_title("alice's title"));

    let mut b = GraphLog::<Container, Relation>::new().for_writer(writer(0xb2));
    b.insert_node(&bob, Container::new("n").with_tag("bob-only-tag"));

    let merged = merge(&a, &b);
    let node = merged
        .graph()
        .node(merged.graph().key_of(&"n".to_string()).expect("node n"))
        .expect("node payload");

    assert!(
        node.tags.iter().any(|t| t == "bob-only-tag"),
        "the last writer's payload survives"
    );
    assert_eq!(
        node.title, "",
        "the earlier writer's title is DISCARDED, not merged: whole-node LWW"
    );
}

#[test]
fn concurrent_edits_to_different_facets_both_survive() {
    let alice = Author::new("alice");
    let bob = Author::new("bob");
    let node = "n".to_string();
    let title = FacetId::new("content.title");
    let pinned = FacetId::new("arrangement.pin");

    let mut base = GraphLog::<Container, Relation>::new();
    base.insert_node(&alice, Container::new(node.clone()));
    let mut a = GraphLog::replay(base.log().clone()).for_writer(writer(0xa1));
    let mut b = GraphLog::replay(base.log().clone()).for_writer(writer(0xb2));
    assert!(a.set_facet(&alice, &node, title.clone(), json!("Alice")));
    assert!(b.set_facet(&bob, &node, pinned.clone(), json!(true)));

    for merged in [
        merge_divergent(&base, &a, &b),
        merge_divergent(&base, &b, &a),
    ] {
        assert_eq!(merged.facets().get(&node, &title), Some(&json!("Alice")));
        assert_eq!(merged.facets().get(&node, &pinned), Some(&json!(true)));
    }
}

#[test]
fn node_removal_suppresses_a_concurrent_facet_edit_in_either_order() {
    let alice = Author::new("alice");
    let bob = Author::new("bob");
    let node = "n".to_string();
    let title = FacetId::new("content.title");

    let mut base = GraphLog::<Container, Relation>::new();
    base.insert_node(&alice, Container::new(node.clone()));
    let mut remover = GraphLog::replay(base.log().clone()).for_writer(writer(0xa1));
    remover.remove_node(&alice, &node);
    let mut editor = GraphLog::replay(base.log().clone()).for_writer(writer(0xb2));
    assert!(editor.set_facet(&bob, &node, title.clone(), json!("gone")));

    for merged in [
        merge_divergent(&base, &remover, &editor),
        merge_divergent(&base, &editor, &remover),
    ] {
        assert!(merged.graph().key_of(&node).is_none());
        assert!(merged.facets().get(&node, &title).is_none());
    }
}

#[test]
fn a_concurrent_insert_that_sorts_later_resurrects_a_removed_node() {
    let alice = Author::new("alice");
    let bob = Author::new("bob");

    let mut remover = GraphLog::<Container, Relation>::new().for_writer(writer(0xa1));
    remover.insert_node(&alice, Container::new("a"));
    remover.remove_node(&alice, &"a".to_string());

    let mut editor = GraphLog::<Container, Relation>::new().for_writer(writer(0xb2));
    editor.insert_node(&bob, Container::new("a").with_title("still editing"));

    assert!(
        merge(&remover, &editor)
            .graph()
            .key_of(&"a".to_string())
            .is_some(),
        "insert sorted last: the node is back (current behavior, decision open)"
    );
    assert!(
        merge(&editor, &remover)
            .graph()
            .key_of(&"a".to_string())
            .is_none(),
        "remove sorted last: the node is gone"
    );
}

#[test]
fn a_legacy_bare_counter_deserializes_as_a_local_id() {
    let legacy: EdgeId = serde_json::from_str("7").expect("bare counter still reads");
    assert_eq!(legacy, EdgeId::local(7));
    assert!(legacy.writer.is_local());

    let current: EdgeId =
        serde_json::from_str(&serde_json::to_string(&EdgeId::new(writer(0xa1), 3)).unwrap())
            .expect("current form round-trips");
    assert_eq!(current, EdgeId::new(writer(0xa1), 3));
}
