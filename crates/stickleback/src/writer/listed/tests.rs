// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use std::convert::Infallible;

use identity::Ed25519Keypair;
use insigne::document::Role;
use insigne::document::device::DeviceDocument;
use insigne::document::persona::PersonaDocument;
use p2panda_core::{Body, Header, SigningKey};
use serde::{Deserialize, Serialize};

use super::*;

const TAG_A: &str = "aaaaaaaaaaaaaaaa";
const TAG_B: &str = "bbbbbbbbbbbbbbbb";
const CREATED: &str = "2026-12-08T00:00:00Z";
const LATER: &str = "2026-12-09T00:00:00Z";

fn key(seed: u8) -> Ed25519Keypair {
    Ed25519Keypair::from_seed([seed; 32])
}

fn public(seed: u8) -> [u8; 32] {
    key(seed).public_key().to_bytes()
}

fn signer(key: &Ed25519Keypair) -> impl FnOnce(&[u8; 64]) -> Result<[u8; 64], Infallible> + '_ {
    |hash_data| Ok(key.sign(hash_data).to_bytes())
}

fn text(object: serde_json::Map<String, serde_json::Value>) -> String {
    serde_json::Value::Object(object).to_string()
}

fn listing(master: u8, devices: &[(&str, u8)]) -> PersonaDocument {
    let mut document = PersonaDocument::new(public(master));
    for (tag, seed) in devices {
        document = document.with_device(tag, public(*seed)).unwrap();
    }
    document
}

/// Persona `master` with one device per `(tag, document key, labels)`, each
/// label listing an author key, all signed at `created`.
fn held(
    directory: &mut Directory,
    (master, created): (u8, &str),
    devices: &[(&str, u8, &[(&str, u8)])],
) {
    let tags: Vec<_> = devices.iter().map(|(tag, key, _)| (*tag, *key)).collect();
    let listing = listing(master, &tags);
    let signed = listing.clone().sign(created, signer(&key(master)));
    directory.take_persona(&text(signed.unwrap())).unwrap();
    for (tag, document_key, labels) in devices {
        let mut document = DeviceDocument::new(&listing, tag).unwrap();
        for (label, author) in *labels {
            document = document
                .with_key(Role::Author, label, public(*author))
                .unwrap();
        }
        let signed = document.sign(created, signer(&key(*document_key)));
        directory.take_device(&text(signed.unwrap())).unwrap();
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Ext {
    persona: Option<[u8; 32]>,
}

impl NamesPersona for Ext {
    fn persona_key(&self) -> Option<[u8; 32]> {
        self.persona
    }
}

fn operation(writer: u8, persona: Option<u8>) -> Operation<Ext> {
    let persona = persona.map(public);
    let header = Header::builder()
        .body(b"body")
        .build(&SigningKey::from_bytes(&[writer; 32]), Ext { persona });
    Operation {
        hash: header.hash(),
        header,
        body: Some(Body::from_bytes(b"body")),
    }
}

#[test]
fn a_writer_binds_to_the_persona_its_operation_names_and_no_other() {
    let mut directory = Directory::new();
    // Before any document, the writer is not yet listed: it waits.
    assert_eq!(
        operation_writer(&directory, &operation(10, Some(1))),
        Err(WriterUnlisted::NotYet)
    );

    held(
        &mut directory,
        (1, CREATED),
        &[(TAG_A, 2, &[("mesh", 10)]), (TAG_B, 3, &[("mesh", 20)])],
    );
    for (writer, tag) in [(10, TAG_A), (20, TAG_B)] {
        let listed = operation_writer(&directory, &operation(writer, Some(1))).unwrap();
        assert_eq!(listed.master, public(1));
        assert_eq!(listed.persona, insigne::persona_uuid(&public(1)));
        assert_eq!((listed.tag.as_str(), listed.label.as_str()), (tag, "mesh"));
    }

    // A writer the persona does not list waits; a header naming nobody
    // binds to nobody.
    assert_eq!(
        operation_writer(&directory, &operation(30, Some(1))),
        Err(WriterUnlisted::NotYet)
    );
    assert_eq!(
        operation_writer(&directory, &operation(10, None)),
        Err(WriterUnlisted::Unnamed)
    );

    // Naming another persona than the one that lists the writer: the
    // lister is not the one named, whether or not the named one is held.
    assert_eq!(
        operation_writer(&directory, &operation(10, Some(5))),
        Err(WriterUnlisted::ByAnother)
    );
    held(&mut directory, (5, CREATED), &[(TAG_A, 6, &[("mesh", 30)])]);
    assert_eq!(
        operation_writer(&directory, &operation(10, Some(5))),
        Err(WriterUnlisted::ByAnother)
    );

    // A second persona listing the same key does not take it from the
    // first (D46): named, each still answers.
    held(
        &mut directory,
        (5, LATER),
        &[(TAG_A, 6, &[("mesh", 30), ("borrowed", 10)])],
    );
    let own = listed_writer(&directory, &public(1), &public(10)).unwrap();
    assert_eq!(own.tag, TAG_A);
    let also = listed_writer(&directory, &public(5), &public(10)).unwrap();
    assert_eq!(also.label, "borrowed");
}

#[test]
fn a_writer_one_persona_lists_twice_binds_to_neither_place() {
    let mut directory = Directory::new();
    held(
        &mut directory,
        (1, CREATED),
        &[(TAG_A, 2, &[("mesh", 10)]), (TAG_B, 3, &[("mesh", 10)])],
    );
    assert_eq!(
        listed_writer(&directory, &public(1), &public(10)),
        Err(WriterUnlisted::Contested)
    );
}

/// The two signed texts of persona `master` with one device: `tag`, its
/// document key, and one author key under `label`.
fn presented(master: u8, tag: &str, document_key: u8, label: &str, author: u8) -> (String, String) {
    let listing = listing(master, &[(tag, document_key)]);
    let persona = listing.clone().sign(CREATED, signer(&key(master)));
    let device = DeviceDocument::new(&listing, tag)
        .unwrap()
        .with_key(Role::Author, label, public(author))
        .unwrap()
        .sign(CREATED, signer(&key(document_key)));
    (text(persona.unwrap()), text(device.unwrap()))
}

#[test]
fn a_presentation_stands_only_for_its_own_author_and_persona() {
    let (persona, device) = presented(1, TAG_A, 2, "mesh", 10);
    let listed = presents(public(10), Some(public(1)), &persona, &device).unwrap();
    assert_eq!(listed.master, public(1));
    assert_eq!((listed.tag.as_str(), listed.label.as_str()), (TAG_A, "mesh"));

    // No persona named, another persona named, another author's operation.
    assert_eq!(
        presents(public(10), None, &persona, &device),
        Err(PresentationFault::Unnamed)
    );
    assert_eq!(
        presents(public(10), Some(public(5)), &persona, &device),
        Err(PresentationFault::OtherPersona)
    );
    assert_eq!(
        presents(public(30), Some(public(1)), &persona, &device),
        Err(PresentationFault::AuthorUnlisted)
    );

    // A device document of another persona does not stand under this one,
    // and a document that is not one does not verify.
    let (_, other_device) = presented(5, TAG_A, 6, "mesh", 10);
    assert_eq!(
        presents(public(10), Some(public(1)), &persona, &other_device),
        Err(PresentationFault::Unverified)
    );
    assert_eq!(
        presents(public(10), Some(public(1)), "{}", &device),
        Err(PresentationFault::Unverified)
    );
    assert_eq!(PresentationFault::Unverified.code(), "invalid-device-documents");
}
