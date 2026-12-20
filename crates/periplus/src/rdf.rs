use std::collections::BTreeMap;
use std::fmt::Display;

use crate::{Addressed, Graph, Identified, Labeled, NodeKey, Predicated};
use serde_json::{Map, Value, json};

pub const SCHEMA_NAME: &str = "https://schema.org/name";
pub const SCHEMA_KEYWORDS: &str = "https://schema.org/keywords";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Term {
    Iri(String),
    Literal {
        value: String,
        datatype: Option<String>,
        lang: Option<String>,
    },
}

impl Term {
    fn plain(value: &str) -> Self {
        Term::Literal {
            value: value.to_string(),
            datatype: None,
            lang: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quad {
    pub subject: String,
    pub predicate: String,
    pub object: Term,
}

fn subject_iri<N>(node: &N) -> String
where
    N: Identified + Addressed,
    N::Id: Display,
{
    match node.primary_address() {
        Some(address) => address.as_str().to_string(),
        None => format!("urn:chart:{}", node.id()),
    }
}

fn statements<N, E>(graph: &Graph<N, E>, key: NodeKey) -> (String, Vec<(String, Term)>)
where
    N: Identified + Addressed + Labeled,
    N::Id: Display,
    E: Predicated,
{
    let node = graph.node(key).expect("valid key");
    let subject = subject_iri(node);
    let mut out = Vec::new();

    if let Some(title) = node.title() {
        out.push((SCHEMA_NAME.to_string(), Term::plain(title)));
    }
    for tag in node.tags() {
        out.push((SCHEMA_KEYWORDS.to_string(), Term::plain(&tag)));
    }
    for (_, target, edge) in graph.out_edges(key) {
        if let Some(predicate) = edge.predicate() {
            let object = subject_iri(graph.node(target).expect("valid target"));
            out.push((predicate.to_string(), Term::Iri(object)));
        }
    }

    (subject, out)
}

pub fn to_quads<N, E>(graph: &Graph<N, E>) -> Vec<Quad>
where
    N: Identified + Addressed + Labeled,
    N::Id: Display,
    E: Predicated,
{
    let keys: Vec<NodeKey> = graph.nodes().map(|(key, _)| key).collect();
    let mut quads = Vec::new();
    for key in keys {
        let (subject, node_statements) = statements(graph, key);
        for (predicate, object) in node_statements {
            quads.push(Quad {
                subject: subject.clone(),
                predicate,
                object,
            });
        }
    }
    quads
}

pub fn to_jsonld<N, E>(graph: &Graph<N, E>) -> Value
where
    N: Identified + Addressed + Labeled,
    N::Id: Display,
    E: Predicated,
{
    let keys: Vec<NodeKey> = graph.nodes().map(|(key, _)| key).collect();
    let mut array = Vec::new();
    for key in keys {
        let (subject, node_statements) = statements(graph, key);
        let mut object = Map::new();
        object.insert("@id".to_string(), Value::String(subject));

        let mut by_predicate: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for (predicate, term) in node_statements {
            let entry = match term {
                Term::Iri(iri) => json!({ "@id": iri }),
                Term::Literal {
                    value,
                    datatype,
                    lang,
                } => {
                    let mut literal = Map::new();
                    literal.insert("@value".to_string(), Value::String(value));
                    if let Some(lang) = lang {
                        literal.insert("@language".to_string(), Value::String(lang));
                    } else if let Some(datatype) = datatype {
                        literal.insert("@type".to_string(), Value::String(datatype));
                    }
                    Value::Object(literal)
                },
            };
            by_predicate.entry(predicate).or_default().push(entry);
        }
        for (predicate, values) in by_predicate {
            object.insert(predicate, Value::Array(values));
        }
        array.push(Value::Object(object));
    }
    Value::Array(array)
}

pub fn to_nquads<N, E>(graph: &Graph<N, E>) -> String
where
    N: Identified + Addressed + Labeled,
    N::Id: Display,
    E: Predicated,
{
    let mut lines: Vec<String> = to_quads(graph)
        .iter()
        .map(|quad| {
            format!(
                "{} {} {} .",
                angle(&quad.subject),
                angle(&quad.predicate),
                object_nq(&quad.object)
            )
        })
        .collect();
    lines.sort();
    lines.join("\n")
}

fn angle(iri: &str) -> String {
    format!("<{iri}>")
}

fn object_nq(term: &Term) -> String {
    match term {
        Term::Iri(iri) => angle(iri),
        Term::Literal {
            value,
            datatype,
            lang,
        } => {
            let escaped = value
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "\\r");
            let mut out = format!("\"{escaped}\"");
            if let Some(lang) = lang {
                out.push_str(&format!("@{lang}"));
            } else if let Some(datatype) = datatype {
                out.push_str(&format!("^^{}", angle(datatype)));
            }
            out
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Container, Graph, Recognized, Relation, RelationClass};

    fn seed() -> Graph<Container, Relation> {
        let mut graph = Graph::new();
        let a = graph.insert(
            Container::new("a")
                .with_address("https://a.example/")
                .with_title("Paper A")
                .with_tag("research"),
        );
        let b = graph.insert(Container::new("b").with_address("https://b.example/"));
        let c = graph.insert(Container::new("c"));
        graph.connect(
            a,
            b,
            Relation::new(RelationClass::recognized(Recognized::Cites)),
        );
        graph.connect(a, c, Relation::new(RelationClass::app("woodshed", 0)));
        graph
    }

    #[test]
    fn semantic_edges_project_and_literals_come_from_labels() {
        let quads = to_quads(&seed());
        assert!(quads.contains(&Quad {
            subject: "https://a.example/".into(),
            predicate: "urn:chart:rel:cites".into(),
            object: Term::Iri("https://b.example/".into()),
        }));
        assert!(quads.contains(&Quad {
            subject: "https://a.example/".into(),
            predicate: SCHEMA_NAME.into(),
            object: Term::plain("Paper A"),
        }));
        assert!(quads.contains(&Quad {
            subject: "https://a.example/".into(),
            predicate: SCHEMA_KEYWORDS.into(),
            object: Term::plain("research"),
        }));
    }

    #[test]
    fn app_private_edges_do_not_project() {
        let quads = to_quads(&seed());
        assert!(
            !quads
                .iter()
                .any(|q| matches!(&q.object, Term::Iri(iri) if iri == "urn:chart:c")),
            "app-family edges stay out of RDF"
        );
    }

    #[test]
    fn a_node_without_an_address_skolemizes() {
        let json = to_jsonld(&seed());
        let ids: Vec<&str> = json
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|obj| obj["@id"].as_str())
            .collect();
        assert!(
            ids.contains(&"urn:chart:c"),
            "c has no address, so a urn: id"
        );
        assert!(ids.contains(&"https://a.example/"));
    }

    #[test]
    fn jsonld_shapes_the_expanded_form() {
        let json = to_jsonld(&seed());
        let a = json
            .as_array()
            .unwrap()
            .iter()
            .find(|obj| obj["@id"] == json!("https://a.example/"))
            .expect("node a");
        assert_eq!(
            a["https://schema.org/name"],
            json!([{ "@value": "Paper A" }])
        );
        assert_eq!(
            a["urn:chart:rel:cites"],
            json!([{ "@id": "https://b.example/" }])
        );
    }

    #[test]
    fn nquads_escapes_multiline_labels_without_creating_extra_triples() {
        let mut graph = Graph::<Container, Relation>::new();
        graph.insert(Container::new("label").with_title("first\r\nsecond\"\\last"));
        assert_eq!(
            to_nquads(&graph),
            r#"<urn:chart:label> <https://schema.org/name> "first\r\nsecond\"\\last" ."#
        );
    }

    #[test]
    fn nquads_emits_the_cites_triple() {
        let doc = to_nquads(&seed());
        assert!(doc.contains("<https://a.example/> <urn:chart:rel:cites> <https://b.example/> ."));
        assert!(
            doc.contains("<https://a.example/> <https://schema.org/name> \"Paper A\" ."),
            "got: {doc}"
        );
    }
}
