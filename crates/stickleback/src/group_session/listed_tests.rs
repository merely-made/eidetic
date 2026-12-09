// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

use identity::{Ed25519Keypair, InMemoryProvider};

use super::*;
use crate::Writer;

const GROUP: GroupSessionId = GroupSessionId([0x51; 32]);
const PERSONA: [u8; 32] = [0x70; 32];

/// A device's author key, signing as custody would.
fn writer(seed: u8) -> Writer {
    let keypair = Ed25519Keypair::from_seed([seed; 32]);
    let public = keypair.public_key().to_bytes();
    Writer::elsewhere(public, PERSONA, move |bytes| {
        Ok(keypair.sign(bytes).to_bytes())
    })
}

fn reread(bundle: &GroupPrekeyBundle) -> Result<GroupPrekeyBundle, GroupSessionError> {
    GroupPrekeyBundle::from_bytes(&bundle.to_bytes().unwrap())
}

#[test]
fn an_attested_pre_key_keeps_its_bytes() {
    // The bundle as it was before a listed form existed.
    #[derive(Serialize)]
    struct Before {
        version: u16,
        group: GroupSessionId,
        recipient: GroupRecipientId,
        payload: Vec<u8>,
        attestation: DerivedKeyAttestation,
        identity_signature: Vec<u8>,
    }
    let identity = InMemoryProvider::from_seed([0xa1; 32]);
    let (session, bundle) = GroupSession::new(GROUP, &identity).unwrap();
    let before = Before {
        version: bundle.version,
        group: bundle.group,
        recipient: bundle.recipient,
        payload: bundle.payload.clone(),
        attestation: bundle.attestation.clone().unwrap(),
        identity_signature: bundle.identity_signature.clone(),
    };
    assert_eq!(bundle.version, 1);
    assert_eq!(bundle.to_bytes().unwrap(), encode_cbor(&before).unwrap());
    assert_eq!(reread(&bundle).unwrap(), bundle);
    assert_eq!(bundle.listed_seat().unwrap(), None);
    assert_eq!(bundle.personae_root().unwrap(), session.personae_root());
}

#[test]
fn a_listed_pre_key_names_its_writer_and_its_persona() {
    let desk = writer(0xd1);
    let (session, bundle) = GroupSession::new_listed(GROUP, &desk).unwrap();
    assert_eq!(session.personae_root(), PERSONA);
    let bundle = reread(&bundle).unwrap();
    assert_eq!(
        bundle.listed_seat().unwrap(),
        Some(ListedSeat {
            persona: PERSONA,
            author: desk.public_key(),
        })
    );
    assert!(matches!(
        bundle.personae_root(),
        Err(GroupSessionError::ListedPrekey)
    ));
    let restarted = GroupSession::from_bytes(&session.to_bytes().unwrap()).unwrap();
    assert_eq!(restarted.member(), session.member());
    assert_eq!(restarted.personae_root(), PERSONA);
}

#[test]
fn a_writer_that_cannot_sign_makes_no_seat() {
    let keypair = Ed25519Keypair::from_seed([0xd1; 32]);
    let locked = Writer::elsewhere(keypair.public_key().to_bytes(), PERSONA, |_| {
        Err("locked".into())
    });
    assert!(matches!(
        GroupSession::new_listed(GROUP, &locked),
        Err(GroupSessionError::Signing(_))
    ));
    let other = Ed25519Keypair::from_seed([0xd2; 32]);
    let wrong = Writer::elsewhere(keypair.public_key().to_bytes(), PERSONA, move |bytes| {
        Ok(other.sign(bytes).to_bytes())
    });
    assert!(matches!(
        GroupSession::new_listed(GROUP, &wrong),
        Err(GroupSessionError::Signing(_))
    ));
    let unnamed = Writer::in_process(&keypair);
    assert!(matches!(
        GroupSession::new_listed(GROUP, &unnamed),
        Err(GroupSessionError::WriterNamesNoPersona)
    ));
}

#[test]
fn a_listed_pre_key_cannot_be_relabelled() {
    let (_, bundle) = GroupSession::new_listed(GROUP, &writer(0xd1)).unwrap();
    let (other, _) = GroupSession::new_listed(GROUP, &writer(0xd2)).unwrap();

    let mut another_persona = bundle.clone();
    another_persona.persona = Some([0x71; 32]);
    let mut another_group = bundle.clone();
    another_group.group = GroupSessionId([0x52; 32]);
    let mut another_author = bundle.clone();
    another_author.author = Some(writer(0xd2).public_key());
    let mut unsigned = bundle.clone();
    unsigned.identity_signature.clear();
    for forged in [another_persona, another_group, another_author, unsigned] {
        assert!(matches!(
            reread(&forged),
            Err(GroupSessionError::InvalidSeatSignature)
        ));
    }
    let mut another_seat = bundle.clone();
    another_seat.recipient = other.member();
    assert!(matches!(
        reread(&another_seat),
        Err(GroupSessionError::PrekeyRecipientMismatch { .. })
    ));
}

#[test]
fn the_two_forms_do_not_mix() {
    let identity = InMemoryProvider::from_seed([0xa1; 32]);
    let (_, attested) = GroupSession::new(GROUP, &identity).unwrap();
    let (_, listed) = GroupSession::new_listed(GROUP, &writer(0xd1)).unwrap();

    // An attested pre-key with a persona or writer added would be a second
    // encoding of one signed bundle.
    let mut named = attested.clone();
    named.persona = Some(PERSONA);
    let mut authored = attested.clone();
    authored.author = Some(writer(0xd1).public_key());
    let mut proven = listed.clone();
    proven.attestation = attested.attestation.clone();
    let mut anonymous = listed.clone();
    anonymous.author = None;
    for mixed in [named, authored, proven, anonymous] {
        assert!(matches!(
            reread(&mixed),
            Err(GroupSessionError::InvalidPrekeyBindings)
        ));
    }
    let mut later = listed.clone();
    later.version = 3;
    assert!(matches!(
        reread(&later),
        Err(GroupSessionError::UnsupportedPrekeyVersion(3))
    ));
}

#[test]
fn a_listed_pre_key_registers_under_the_persona_the_directory_gave() {
    let (mut desk, desk_prekey) = GroupSession::new_listed(GROUP, &writer(0xd1)).unwrap();
    let (_, lap_prekey) = GroupSession::new_listed(GROUP, &writer(0xd2)).unwrap();
    let identity = InMemoryProvider::from_seed([0xa1; 32]);
    let (_, attested) = GroupSession::new(GROUP, &identity).unwrap();

    assert!(matches!(
        desk.register_prekey(&lap_prekey),
        Err(GroupSessionError::ListedPrekey)
    ));
    assert!(matches!(
        desk.register_listed_prekey(&lap_prekey, [0x71; 32]),
        Err(GroupSessionError::SeatPersonaMismatch { .. })
    ));
    assert!(matches!(
        desk.register_listed_prekey(&attested, PERSONA),
        Err(GroupSessionError::InvalidPrekeyBindings)
    ));
    assert_eq!(desk.recipients_for_root(PERSONA), vec![desk.member()]);

    desk.register_listed_prekey(&lap_prekey, PERSONA).unwrap();
    desk.register_listed_prekey(&lap_prekey, PERSONA).unwrap();
    desk.register_listed_prekey(&desk_prekey, PERSONA).unwrap();
    let mut seats = vec![desk.member(), lap_prekey.recipient];
    seats.sort();
    assert_eq!(desk.recipients_for_root(PERSONA), seats);
}

#[test]
fn two_listed_devices_of_one_persona_and_an_attested_one_share_a_group() {
    let (mut desk, desk_prekey) = GroupSession::new_listed(GROUP, &writer(0xd1)).unwrap();
    let (mut lap, lap_prekey) = GroupSession::new_listed(GROUP, &writer(0xd2)).unwrap();
    let identity = InMemoryProvider::from_seed([0xc3; 32]);
    let (mut guest, guest_prekey) = GroupSession::new(GROUP, &identity).unwrap();
    for session in [&mut desk, &mut lap, &mut guest] {
        session.register_listed_prekey(&desk_prekey, PERSONA).unwrap();
        session.register_listed_prekey(&lap_prekey, PERSONA).unwrap();
        session.register_prekey(&guest_prekey).unwrap();
    }

    let create = desk.create(&[lap.member(), guest.member()]).unwrap();
    lap.process(PERSONA, &create.control, create.direct_for(lap.member()))
        .unwrap();
    guest
        .process(PERSONA, &create.control, create.direct_for(guest.member()))
        .unwrap();
    let sealed = lap.seal_random(b"from the laptop").unwrap();
    assert_eq!(desk.open(&sealed).unwrap(), b"from the laptop");
    assert_eq!(guest.open(&sealed).unwrap(), b"from the laptop");

    // One root, two seated devices: the single answer has none to give.
    assert_eq!(desk.recipient_for_root(PERSONA), None);
    assert_eq!(desk.recipients_for_root(PERSONA).len(), 2);

    // A frame from a listed seat stands under its persona and no other root.
    let update = lap.update().unwrap();
    assert!(matches!(
        desk.process(
            guest.personae_root(),
            &update.control,
            update.direct_for(desk.member())
        ),
        Err(GroupSessionError::ControlAuthorRootMismatch { .. })
    ));
    desk.process(PERSONA, &update.control, update.direct_for(desk.member()))
        .unwrap();
    guest
        .process(PERSONA, &update.control, update.direct_for(guest.member()))
        .unwrap();
    let after = guest.seal_random(b"after the update").unwrap();
    assert_eq!(lap.open(&after).unwrap(), b"after the update");
    assert_eq!(desk.open(&after).unwrap(), b"after the update");
}
