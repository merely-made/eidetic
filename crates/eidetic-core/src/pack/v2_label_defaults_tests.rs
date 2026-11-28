// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Declared-lens D39: a vocabulary body's label defaults, the text a term
//! that declares no labels takes. They round trip byte-identically, a body
//! without them keeps its bytes, and strict decoding refuses an empty map, a
//! defaults record with no map and a malformed language tag.

use std::collections::BTreeMap;

use cbor_core::Value;

use super::v2_body_tests::{body_error, header, tamper_body, vocabulary};
use super::*;

fn en(text: &str) -> Option<BTreeMap<String, String>> {
    Some(BTreeMap::from([("en".to_string(), text.to_string())]))
}

fn fallback() -> LabelDefaults {
    LabelDefaults {
        labels: en("Relation to"),
        inverse_labels: en("Relation from"),
        short_labels: en("Predicate"),
    }
}

fn with_defaults(defaults: Option<LabelDefaults>) -> PackHeader {
    let mut v = vocabulary();
    v.label_defaults = defaults;
    let mut h = header();
    h.body.insert(PackKind::Vocabulary, v.to_value().unwrap());
    h
}

fn stored(value: Value<'static>) -> Vec<u8> {
    tamper_body("vocabulary", |v| {
        v.insert(Value::from("label-defaults"), value);
    })
}

#[test]
fn label_defaults_round_trip_and_an_absent_one_leaves_the_bytes() {
    let bytes = with_defaults(Some(fallback())).to_canonical().unwrap();
    let decoded = PackHeader::from_canonical(&bytes).unwrap();
    assert_eq!(decoded.to_canonical().unwrap(), bytes);
    assert_eq!(
        decoded.vocabulary().unwrap().unwrap().label_defaults,
        Some(fallback())
    );
    let before = header().to_canonical().unwrap();
    assert_ne!(bytes, before);
    assert_eq!(with_defaults(None).to_canonical().unwrap(), before);
    let body = to_canonical(&vocabulary()).unwrap();
    assert!(!body.windows(14).any(|w| w == b"label-defaults"));
}

#[test]
fn each_label_defaults_rule_is_refused() {
    let refuse = |d: LabelDefaults| {
        let mut v = vocabulary();
        v.label_defaults = Some(d);
        v.to_value().unwrap_err()
    };
    assert_eq!(
        refuse(LabelDefaults::default()),
        BodyError::EmptyLabelDefaults
    );
    let mut empty = fallback();
    empty.inverse_labels = Some(BTreeMap::new());
    assert_eq!(
        refuse(empty),
        BodyError::EmptyLabels {
            term: "label-defaults".into(),
            field: "inverse-labels",
        }
    );
    let mut tagged = fallback();
    tagged.short_labels = Some(BTreeMap::from([("en_GB".into(), "Predicate".into())]));
    assert_eq!(refuse(tagged), BodyError::LanguageTag("en_GB".into()));
    // One map alone is a record.
    let mut v = vocabulary();
    v.label_defaults = Some(LabelDefaults {
        labels: en("Relation to"),
        ..LabelDefaults::default()
    });
    assert!(v.to_value().is_ok(), "positive control");
}

#[test]
fn strict_decoding_refuses_malformed_label_defaults() {
    assert!(
        PackHeader::from_canonical(&stored(Value::map([(
            "labels",
            Value::map([("en", "Relation to")])
        )])))
        .is_ok(),
        "positive control"
    );
    assert_eq!(
        body_error(&stored(Value::map(()))),
        Some(BodyError::EmptyLabelDefaults)
    );
    assert!(matches!(
        body_error(&stored(Value::map([("labels", "Relation to")]))),
        Some(BodyError::Shape(_))
    ));
    assert!(matches!(
        body_error(&stored(Value::map([("label", Value::map([("en", "x")]))]))),
        Some(BodyError::Shape(_))
    ));
    let accepts = |bytes: &[u8]| cddl::validate_cbor_from_slice(PACK2_CDDL, bytes, None).is_ok();
    assert!(accepts(
        &with_defaults(Some(fallback())).to_canonical().unwrap()
    ));
    assert!(!accepts(&stored(Value::map([("labels", Value::map(()))]))));
}

#[cfg(feature = "pack-authoring")]
#[test]
fn the_authored_form_carries_label_defaults() {
    let text = r#"id = "https://example.org/packs/p"
version = "1.0.0"
kind = ["vocabulary"]
licence = "MIT"

[vocabulary.label-defaults]
labels = { en = "Relation to" }
inverse-labels = { en = "Relation from" }
short-labels = { en = "Predicate" }
"#;
    let (h, bytes) = compile_authored(text).unwrap();
    assert_eq!(PackHeader::from_canonical(&bytes).unwrap(), h);
    assert_eq!(
        h.vocabulary().unwrap().unwrap().label_defaults,
        Some(fallback())
    );
}
