use std::convert::Infallible;

use identity::Ed25519Keypair;
use insigne::document::Role;
use insigne::document::device::DeviceDocument;
use insigne::document::persona::PersonaDocument;
use insigne::document::root::{RootRecord, SignedRoot};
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

    assert_eq!(
        operation_writer(&directory, &operation(30, Some(1))),
        Err(WriterUnlisted::NotYet)
    );
    assert_eq!(
        operation_writer(&directory, &operation(10, None)),
        Err(WriterUnlisted::Unnamed)
    );

    assert_eq!(
        operation_writer(&directory, &operation(10, Some(5))),
        Err(WriterUnlisted::ByAnother)
    );
    held(&mut directory, (5, CREATED), &[(TAG_A, 6, &[("mesh", 30)])]);
    assert_eq!(
        operation_writer(&directory, &operation(10, Some(5))),
        Err(WriterUnlisted::ByAnother)
    );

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

fn under(root: u8, recorded: &str, devices: &[(&str, u8)]) -> PersonaDocument {
    let record = RootRecord::new(public(1), public(root)).unwrap();
    let record = text(record.sign(recorded, signer(&key(1))).unwrap());
    let mut document = PersonaDocument::under(&SignedRoot::parse(&record).unwrap());
    for (tag, seed) in devices {
        document = document.with_device(tag, public(*seed)).unwrap();
    }
    document
}

#[test]
fn a_writer_binds_to_a_persona_whose_root_is_another_key_until_it_is_replaced() {
    let stolen = under(30, CREATED, &[(TAG_A, 2)]);
    let persona = text(stolen.clone().sign(CREATED, signer(&key(30))).unwrap());
    let device = DeviceDocument::new(&stolen, TAG_A)
        .and_then(|device| device.with_key(Role::Author, "mesh", public(10)))
        .unwrap();
    let device = text(device.sign(CREATED, signer(&key(2))).unwrap());

    let listed = presents(public(10), Some(public(1)), &persona, &device).unwrap();
    assert_eq!(listed.master, public(1));
    assert_eq!(
        presents(public(10), Some(public(30)), &persona, &device),
        Err(PresentationFault::OtherPersona)
    );

    let mut directory = Directory::new();
    directory.take_persona(&persona).unwrap();
    directory.take_device(&device).unwrap();
    assert_eq!(operation_writer(&directory, &operation(10, Some(1))), Ok(listed));
    let restored = under(31, LATER, &[]).sign(LATER, signer(&key(31))).unwrap();
    directory.take_persona(&text(restored)).unwrap();
    assert_eq!(
        operation_writer(&directory, &operation(10, Some(1))),
        Err(WriterUnlisted::NotYet)
    );
    assert!(directory.take_persona(&persona).is_err());
}
