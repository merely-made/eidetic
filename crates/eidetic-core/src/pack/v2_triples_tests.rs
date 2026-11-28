// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Declared-lens D35: a vocabulary body's set of schema triples. They round
//! trip byte-identically as a sorted set, a body without them keeps its
//! bytes, strict decoding refuses an empty set, an unsorted one and a
//! predicate other than `owl:equivalentProperty` or `rdfs:subPropertyOf`,
//! and the authored form writes them with CURIEs.

use cbor_core::Value;

use super::v2_body_tests::{array, body_error, field, header, tamper_body, vocabulary};
use super::*;

const REL: &str = "https://mere.computer/ns/rel#";
const CITO: &str = "http://purl.org/spar/cito/";

fn triple(subject: &str, predicate: &str, object: &str) -> Triple {
    Triple {
        subject: format!("{REL}{subject}"),
        predicate: predicate.to_string(),
        object: format!("{CITO}{object}"),
    }
}

fn triples() -> Vec<Triple> {
    vec![
        triple("summarizes", RDFS_SUB_PROPERTY_OF, "cites"),
        triple("cites", OWL_EQUIVALENT_PROPERTY, "cites"),
    ]
}

fn with_triples(triples: Option<Vec<Triple>>) -> PackHeader {
    let mut v = vocabulary();
    v.triples = triples;
    let mut h = header();
    h.body.insert(PackKind::Vocabulary, v.to_value().unwrap());
    h
}

/// The fixture's vocabulary body with `value` stored as its `triples`.
fn stored_triples(value: Value<'static>) -> Vec<u8> {
    tamper_body("vocabulary", |v| {
        v.insert(Value::from("triples"), value);
    })
}

fn triple_value(t: &Triple) -> Value<'static> {
    Value::map([
        ("object", t.object.clone()),
        ("predicate", t.predicate.clone()),
        ("subject", t.subject.clone()),
    ])
}

#[test]
fn triples_round_trip_as_a_sorted_set() {
    let bytes = with_triples(Some(triples())).to_canonical().unwrap();
    let decoded = PackHeader::from_canonical(&bytes).unwrap();
    assert_eq!(decoded.to_canonical().unwrap(), bytes);
    let mut sorted = triples();
    sorted.sort_by_key(|t| to_canonical(t).unwrap());
    assert_eq!(decoded.vocabulary().unwrap().unwrap().triples, Some(sorted));
    let mut reversed = triples();
    reversed.reverse();
    assert_eq!(
        with_triples(Some(reversed)).to_canonical().unwrap(),
        bytes,
        "set order does not move the bytes"
    );
}

#[test]
fn a_body_without_triples_keeps_its_bytes() {
    assert_eq!(
        with_triples(None).to_canonical().unwrap(),
        header().to_canonical().unwrap()
    );
    let body = to_canonical(&vocabulary()).unwrap();
    assert!(!body.windows(7).any(|w| w == b"triples"));
}

#[test]
fn each_triple_rule_is_refused() {
    let refuse = |triples: Vec<Triple>| {
        let mut v = vocabulary();
        v.triples = Some(triples);
        v.to_value().unwrap_err()
    };
    assert_eq!(refuse(vec![]), BodyError::EmptyTriples);
    let label = "http://www.w3.org/2000/01/rdf-schema#label";
    assert_eq!(
        refuse(vec![triple("cites", label, "cites")]),
        BodyError::TriplePredicate(label.into())
    );
    let mut doubled = triples();
    doubled.push(doubled[0].clone());
    assert!(matches!(refuse(doubled), BodyError::Set(_)));
    let mut bare = triple("cites", OWL_EQUIVALENT_PROPERTY, "cites");
    bare.subject = "cites".into();
    assert!(matches!(
        refuse(vec![bare]),
        BodyError::Iri {
            field: "triples.subject",
            ..
        }
    ));
}

#[test]
fn strict_decoding_refuses_malformed_triples() {
    let mut sorted = triples();
    sorted.sort_by_key(|t| to_canonical(t).unwrap());
    let good: Vec<Value<'static>> = sorted.iter().map(triple_value).collect();
    assert!(
        PackHeader::from_canonical(&stored_triples(Value::array(good.clone()))).is_ok(),
        "positive control: a sorted set decodes"
    );
    assert_eq!(
        body_error(&stored_triples(Value::array(Vec::<Value>::new()))),
        Some(BodyError::EmptyTriples)
    );
    let mut unsorted = good.clone();
    unsorted.reverse();
    assert_eq!(
        PackHeader::from_canonical(&stored_triples(Value::array(unsorted))),
        Err(HeaderError::Canonical(CanonicalError::NotCanonical))
    );
    let off_schema = triple("cites", "http://www.w3.org/2002/07/owl#sameAs", "cites");
    assert!(matches!(
        body_error(&stored_triples(Value::array([triple_value(&off_schema)]))),
        Some(BodyError::TriplePredicate(_))
    ));
    let extra = tamper_body("vocabulary", |v| {
        v.insert(Value::from("triples"), Value::array(good.clone()));
        let first = &mut array(field(v, "triples"))[0];
        if let Value::Map(m) = first {
            m.insert(Value::from("graph"), Value::from("urn:x"));
        }
    });
    assert!(matches!(body_error(&extra), Some(BodyError::Shape(_))));
}

#[test]
fn triples_validate_against_the_cddl() {
    let accepts = |bytes: &[u8]| cddl::validate_cbor_from_slice(PACK2_CDDL, bytes, None).is_ok();
    assert!(accepts(
        &with_triples(Some(triples())).to_canonical().unwrap()
    ));
    let off_schema = triple("cites", "http://www.w3.org/2002/07/owl#sameAs", "cites");
    assert!(!accepts(&stored_triples(Value::array([triple_value(
        &off_schema
    )]))));
    assert!(!accepts(&stored_triples(Value::array(Vec::<Value>::new()))));
}

#[cfg(feature = "pack-authoring")]
#[test]
fn the_authored_form_writes_triples_with_curies() {
    let text = |predicate: &str| {
        format!(
            r#"id = "https://example.org/packs/alignment"
version = "1.0.0"
kind = ["vocabulary"]
licence = "MIT"

[prefixes]
rel = "https://mere.computer/ns/rel#"
cito = "http://purl.org/spar/cito/"
owl = "http://www.w3.org/2002/07/owl#"
rdfs = "http://www.w3.org/2000/01/rdf-schema#"

[[vocabulary.triples]]
subject = "rel:cites"
predicate = "{predicate}"
object = "cito:cites"

[[vocabulary.triples]]
subject = "rel:summarizes"
predicate = "rdfs:subPropertyOf"
object = "cito:cites"
"#
        )
    };
    let (h, bytes) = compile_authored(&text("owl:equivalentProperty")).unwrap();
    assert_eq!(PackHeader::from_canonical(&bytes).unwrap(), h);
    let mut expected = triples();
    expected.sort_by_key(|t| to_canonical(t).unwrap());
    assert_eq!(h.vocabulary().unwrap().unwrap().triples, Some(expected));
    assert!(matches!(
        compile_authored(&text("owl:sameAs")),
        Err(AuthoredError::Body {
            error: BodyError::TriplePredicate(_),
            ..
        })
    ));
    assert!(matches!(
        compile_authored(&text("own:equivalentProperty")),
        Err(AuthoredError::UnknownPrefix {
            field: "triples.predicate",
            ..
        })
    ));
}
