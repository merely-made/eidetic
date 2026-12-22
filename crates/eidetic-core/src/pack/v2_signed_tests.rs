use std::collections::BTreeMap;

use identity::Ed25519Keypair;

use super::*;
use crate::schema::Hash;

const BYTES: &[u8] = b"component";

fn header() -> PackHeader {
    let mut header = PackHeader::participant(
        "https://example.test/packs/fixture",
        "1.0.0",
        "MIT",
        "Fixture",
    );
    header.scopes = vec!["power:navigate".into()];
    header.parts = vec![Part::of(
        "fixture.wasm",
        WASM_COMPONENT,
        "application/wasm",
        BYTES,
    )];
    header
}

fn key(seed: u8) -> Ed25519Keypair {
    Ed25519Keypair::from_seed([seed; 32])
}

fn fields(bytes: &[u8]) -> BTreeMap<String, BodyValue> {
    let BodyValue::Map(fields) = from_canonical(bytes).unwrap() else {
        panic!("a map")
    };
    fields
}

fn reopen(fields: BTreeMap<String, BodyValue>) -> SignedPackError {
    SignedPack::open(&to_canonical(&BodyValue::Map(fields)).unwrap()).unwrap_err()
}

fn text(value: &str) -> BodyValue {
    BodyValue::Text(value.into())
}

#[test]
fn a_sealed_participant_opens_with_its_signer_label_and_parts() {
    let pack = SignedPack::open(&SignedPack::seal(&header(), &key(7)).unwrap()).unwrap();
    assert_eq!(pack.header, header());
    assert_eq!(pack.signer, key(7).public_key());
    assert_eq!(pack.signer_hex().len(), 64);
    assert_eq!(pack.label(), "Fixture");
    assert!(pack.header.parts[0].holds(BYTES));
    assert!(!pack.header.parts[0].holds(b"componenT"));
}

#[test]
fn the_address_is_the_packs_digest_whoever_signs() {
    let sealed = [key(7), key(8)].map(|k| SignedPack::seal(&header(), &k).unwrap());
    assert_ne!(sealed[0], sealed[1]);
    let expected = Hash::of(&header().to_canonical().unwrap());
    for bytes in &sealed {
        assert_eq!(SignedPack::open(bytes).unwrap().address, expected);
    }
}

#[test]
fn a_changed_pack_or_carrier_is_refused() {
    let good = fields(&SignedPack::seal(&header(), &key(7)).unwrap());
    let mut widened = header();
    widened.scopes.push("wallet/".into());
    let with = |name: &str, value: BodyValue| {
        let mut changed = good.clone();
        changed.insert(name.into(), value);
        reopen(changed)
    };
    assert_eq!(
        with("pack", BodyValue::Bytes(widened.to_canonical().unwrap())),
        SignedPackError::Signature(Verdict::Broken(Broken::Signature)),
    );
    assert_eq!(
        with("signatures", BodyValue::Array(vec![])),
        SignedPackError::Signature(Verdict::Unsigned),
    );
    assert_eq!(
        with("format", text("mere.signed-pack/2")),
        SignedPackError::Format
    );
    assert_eq!(with("level", text("trusted")), SignedPackError::Format);
    let other = fields(&SignedPack::seal(&header(), &key(8)).unwrap());
    let (BodyValue::Array(a), BodyValue::Array(b)) = (&good["signatures"], &other["signatures"])
    else {
        panic!("arrays")
    };
    assert!(matches!(
        with("signatures", BodyValue::Array([a.clone(), b.clone()].concat())),
        SignedPackError::Signature(Verdict::Trusted(signers)) if signers.len() == 2
    ));
    assert!(matches!(
        SignedPack::open(br#"{"manifest":{},"trust":{}}"#),
        Err(SignedPackError::Carrier(_))
    ));
}

#[test]
fn the_browser_readers_vector_is_what_we_seal() {
    let sealed: String = SignedPack::seal(&header(), &key(7))
        .unwrap()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(sealed, include_str!("signed-pack-1.hex").trim());
}

#[test]
fn the_cddl_describes_the_file() {
    let sealed = SignedPack::seal(&header(), &key(7)).unwrap();
    let root = format!("root = signed-pack\n{PACK2_CDDL}");
    cddl::validate_cbor_from_slice(&root, &sealed, None).unwrap();
}
