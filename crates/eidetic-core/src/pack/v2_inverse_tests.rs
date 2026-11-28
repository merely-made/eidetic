// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Declared-lens D29 and D33: a term row's optional, language-tagged inverse
//! and short labels. They round trip byte-identically, decode strictly, leave
//! a row without them byte-for-byte as before, and refuse a malformed
//! language tag.

use std::collections::BTreeMap;

use cbor_core::Value;

use super::v2_body_tests::{Map, array, body_error, field, header, map, tamper_body, vocabulary};
use super::*;

fn cited_by() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("en".to_string(), "Cited by".to_string()),
        ("fr".to_string(), "Cité par".to_string()),
    ])
}

/// The header fixture with the inverse labels on the `cites` row.
fn with_inverse() -> PackHeader {
    let mut v = vocabulary();
    v.terms[0].inverse_labels = Some(cited_by());
    let mut h = header();
    h.body.insert(PackKind::Vocabulary, v.to_value().unwrap());
    h
}

/// The `cites` row in a tampered vocabulary body.
fn cites_row(v: &mut Map) -> &mut Map {
    let terms = array(field(v, "terms"));
    let at = terms
        .iter()
        .position(|t| match t {
            Value::Map(m) => m
                .get(&Value::from("iri"))
                .is_some_and(|i| i == &Value::from("https://mere.computer/ns/rel#cites")),
            _ => false,
        })
        .unwrap();
    map(&mut terms[at])
}

fn set_inverse(value: Value<'static>) -> Vec<u8> {
    set_labels("inverse-labels", value)
}

/// The fixture with `field` set to `value` on the `cites` row, as stored bytes.
fn set_labels(field_name: &str, value: Value<'static>) -> Vec<u8> {
    tamper_body("vocabulary", |v| {
        cites_row(v).insert(Value::from(field_name.to_string()), value);
        // A row's bytes change, so the term set is put back in order.
        array(field(v, "terms")).sort_by_key(Value::encode);
    })
}

#[test]
fn inverse_labels_round_trip_byte_identical() {
    let bytes = with_inverse().to_canonical().unwrap();
    let decoded = PackHeader::from_canonical(&bytes).unwrap();
    assert_eq!(decoded.to_canonical().unwrap(), bytes);
    let row = decoded
        .vocabulary()
        .unwrap()
        .unwrap()
        .terms
        .into_iter()
        .find(|t| t.iri.ends_with("#cites"))
        .unwrap();
    assert_eq!(row.inverse_labels, Some(cited_by()));
    assert_ne!(
        bytes,
        header().to_canonical().unwrap(),
        "the inverse is in the bytes"
    );
}

#[test]
fn an_absent_inverse_leaves_the_bytes_unchanged() {
    let before = header().to_canonical().unwrap();
    let mut v = vocabulary();
    v.terms[0].inverse_labels = Some(cited_by());
    v.terms[0].inverse_labels = None;
    let mut h = header();
    h.body.insert(PackKind::Vocabulary, v.to_value().unwrap());
    assert_eq!(h.to_canonical().unwrap(), before);
    let row = to_canonical(&vocabulary().terms[0]).unwrap();
    assert!(
        !row.windows(14).any(|w| w == b"inverse-labels"),
        "no key is written for an absent inverse"
    );
}

#[test]
fn strict_decoding_refuses_malformed_inverse_labels() {
    assert!(
        PackHeader::from_canonical(&set_inverse(Value::map([("en", "Cited by")]))).is_ok(),
        "positive control: a well-formed inverse decodes"
    );
    assert_eq!(
        body_error(&set_inverse(Value::map(()))),
        Some(BodyError::EmptyLabels {
            term: "https://mere.computer/ns/rel#cites".into(),
            field: "inverse-labels",
        }),
        "an empty inverse map"
    );
    assert!(
        matches!(
            body_error(&set_inverse(Value::from("Cited by"))),
            Some(BodyError::Shape(_))
        ),
        "a bare string where a language map belongs"
    );
    assert!(
        matches!(
            body_error(&set_inverse(Value::map([("en", 3)]))),
            Some(BodyError::Shape(_))
        ),
        "a label that is not text"
    );
    assert!(
        matches!(
            body_error(&set_inverse(Value::map([("en_GB", "Cited by")]))),
            Some(BodyError::LanguageTag(_))
        ),
        "a malformed tag in stored bytes"
    );
}

#[test]
fn a_malformed_language_tag_is_refused() {
    for tag in ["en_GB", "", "1en", "en-", "toolongtag"] {
        let mut v = vocabulary();
        v.terms[0].inverse_labels = Some(BTreeMap::from([(tag.to_string(), "x".to_string())]));
        assert_eq!(
            v.to_value().unwrap_err(),
            BodyError::LanguageTag(tag.to_string()),
            "{tag:?}"
        );
    }
    let mut v = vocabulary();
    v.terms[0].inverse_labels = Some(BTreeMap::from([("en-GB".into(), "Cited by".into())]));
    assert!(v.to_value().is_ok(), "positive control: en-GB");
}

#[test]
fn inverse_labels_validate_against_the_cddl() {
    let accepts = |bytes: &[u8]| cddl::validate_cbor_from_slice(PACK2_CDDL, bytes, None).is_ok();
    assert!(accepts(&with_inverse().to_canonical().unwrap()));
    assert!(
        !accepts(&set_inverse(Value::map(()))),
        "an empty inverse map"
    );
    assert!(
        !accepts(&set_inverse(Value::from("Cited by"))),
        "a bare string"
    );
}

#[cfg(feature = "pack-authoring")]
#[test]
fn the_authored_form_carries_inverse_labels() {
    let text = |inverse: &str| {
        format!(
            r#"id = "https://example.org/packs/p"
version = "1.0.0"
kind = ["vocabulary"]
licence = "MIT"

[prefixes]
rel = "https://mere.computer/ns/rel#"

[[vocabulary.terms]]
iri = "rel:cites"
kind = "predicate"
labels = {{ en = "Cites" }}
{inverse}
"#
        )
    };
    let row = |text: &str| {
        let (h, bytes) = compile_authored(text).unwrap();
        assert_eq!(PackHeader::from_canonical(&bytes).unwrap(), h);
        h.vocabulary().unwrap().unwrap().terms.remove(0)
    };
    let present = row(&text(r#"inverse-labels = { en = "Cited by" }"#));
    assert_eq!(
        present.inverse_labels,
        Some(BTreeMap::from([("en".into(), "Cited by".into())]))
    );
    assert_eq!(row(&text("")).inverse_labels, None);
    assert!(matches!(
        compile_authored(&text(r#"inverse-labels = { en_GB = "Cited by" }"#)),
        Err(AuthoredError::Body {
            error: BodyError::LanguageTag(_),
            ..
        })
    ));
    assert!(matches!(
        compile_authored(&text("inverse-labels = {}")),
        Err(AuthoredError::Body {
            error: BodyError::EmptyLabels { .. },
            ..
        })
    ));
}

fn cites_short() -> BTreeMap<String, String> {
    BTreeMap::from([("en".to_string(), "Cites".to_string())])
}

#[test]
fn short_labels_round_trip_and_an_absent_one_leaves_the_bytes() {
    let before = header().to_canonical().unwrap();
    let mut v = vocabulary();
    v.terms[0].short_labels = Some(cites_short());
    let mut h = header();
    h.body.insert(PackKind::Vocabulary, v.to_value().unwrap());
    let bytes = h.to_canonical().unwrap();
    assert_ne!(bytes, before, "the short label is in the bytes");
    let decoded = PackHeader::from_canonical(&bytes).unwrap();
    assert_eq!(decoded.to_canonical().unwrap(), bytes);
    let row = decoded
        .vocabulary()
        .unwrap()
        .unwrap()
        .terms
        .into_iter()
        .find(|t| t.iri.ends_with("#cites"))
        .unwrap();
    assert_eq!(row.short_labels, Some(cites_short()));
    v.terms[0].short_labels = None;
    h.body.insert(PackKind::Vocabulary, v.to_value().unwrap());
    assert_eq!(h.to_canonical().unwrap(), before);
    let row = to_canonical(&vocabulary().terms[0]).unwrap();
    assert!(!row.windows(12).any(|w| w == b"short-labels"));
}

#[test]
fn strict_decoding_refuses_malformed_short_labels() {
    let short = |value| set_labels("short-labels", value);
    assert!(
        PackHeader::from_canonical(&short(Value::map([("en", "Cites")]))).is_ok(),
        "positive control"
    );
    assert_eq!(
        body_error(&short(Value::map(()))),
        Some(BodyError::EmptyLabels {
            term: "https://mere.computer/ns/rel#cites".into(),
            field: "short-labels",
        })
    );
    assert!(matches!(
        body_error(&short(Value::from("Cites"))),
        Some(BodyError::Shape(_))
    ));
    assert!(matches!(
        body_error(&short(Value::map([("en_GB", "Cites")]))),
        Some(BodyError::LanguageTag(_))
    ));
    let accepts = |bytes: &[u8]| cddl::validate_cbor_from_slice(PACK2_CDDL, bytes, None).is_ok();
    assert!(accepts(&short(Value::map([("en", "Cites")]))));
    assert!(
        !accepts(&short(Value::map(()))),
        "an empty short-labels map"
    );
}

#[cfg(feature = "pack-authoring")]
#[test]
fn the_authored_form_carries_short_labels() {
    let text = r#"id = "https://example.org/packs/p"
version = "1.0.0"
kind = ["vocabulary"]
licence = "MIT"

[[vocabulary.terms]]
iri = "https://mere.computer/ns/rel#cites"
kind = "predicate"
labels = { en = "Cites" }
inverse-labels = { en = "Cited by" }
short-labels = { en = "Cites" }
"#;
    let (h, _) = compile_authored(text).unwrap();
    let row = h.vocabulary().unwrap().unwrap().terms.remove(0);
    assert_eq!(row.short_labels, Some(cites_short()));
    assert!(matches!(
        compile_authored(&text.replace("short-labels = { en = \"Cites\" }", "short-labels = {}")),
        Err(AuthoredError::Body {
            error: BodyError::EmptyLabels {
                field: "short-labels",
                ..
            },
            ..
        })
    ));
}
