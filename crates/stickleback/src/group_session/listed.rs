// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A listed device's seat in a group (persona document D77, D83).
//!
//! The seat is made as an attested one is. Its pre-key carries no
//! attestation: the device's writer, the author key its device document
//! lists, signs the seat and the persona it names, and the caller's
//! directory says whether that persona lists that author.

use super::*;
use crate::{SigningRefusal, Writer};

const GROUP_PREKEY_SEAT_DOMAIN: &[u8] = b"stickleback/group-prekey-seat/v1";

/// What a listed pre-key claims, once its writer's signature has verified.
/// Whether `persona` lists `author` is the caller's directory's to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListedSeat {
    /// The persona master key the seat names.
    pub persona: [u8; 32],
    /// The writer key that signed the seat.
    pub author: [u8; 32],
}

impl GroupPrekeyBundle {
    /// The seat a listed pre-key claims; `None` for an attested one.
    ///
    /// # Errors
    ///
    /// The bundle does not decode, or its writer did not sign it.
    pub fn listed_seat(&self) -> Result<Option<ListedSeat>, GroupSessionError> {
        if self.version != GROUP_PREKEY_LISTED_VERSION {
            return Ok(None);
        }
        let (_, persona) = self.decode_bundle()?;
        let author = self.author.ok_or(GroupSessionError::InvalidPrekeyBindings)?;
        Ok(Some(ListedSeat { persona, author }))
    }

    /// The persona a listed pre-key names, proven only as far as its
    /// writer having signed it.
    pub(super) fn verify_seat(&self) -> Result<[u8; 32], GroupSessionError> {
        let (Some(persona), Some(author), None) = (self.persona, self.author, &self.attestation)
        else {
            return Err(GroupSessionError::InvalidPrekeyBindings);
        };
        let signature: [u8; 64] = self
            .identity_signature
            .as_slice()
            .try_into()
            .map_err(|_| GroupSessionError::InvalidSeatSignature)?;
        let key = Ed25519PublicKey::from_bytes(&author)
            .map_err(|_| GroupSessionError::InvalidSeatSignature)?;
        let message = self.seat_signing_bytes(persona, author);
        if !key.verify(&message, &Ed25519Signature::from_bytes(&signature)) {
            return Err(GroupSessionError::InvalidSeatSignature);
        }
        Ok(persona)
    }

    fn seat_signing_bytes(&self, persona: [u8; 32], author: [u8; 32]) -> Vec<u8> {
        let mut message = Vec::with_capacity(
            GROUP_PREKEY_SEAT_DOMAIN.len() + 2 + 32 * 4 + 8 + self.payload.len(),
        );
        message.extend_from_slice(GROUP_PREKEY_SEAT_DOMAIN);
        message.extend_from_slice(&self.version.to_le_bytes());
        message.extend_from_slice(&self.group.0);
        message.extend_from_slice(&self.recipient.0);
        message.extend_from_slice(&persona);
        message.extend_from_slice(&author);
        message.extend_from_slice(&(self.payload.len() as u64).to_le_bytes());
        message.extend_from_slice(&self.payload);
        message
    }
}

impl GroupSession {
    /// Prepare a listed device's recipient and pre-key, the seat signed by
    /// `writer`, which names its persona.
    ///
    /// # Errors
    ///
    /// The writer names no persona, its signer refused, or the engine failed.
    pub fn new_listed(
        group: GroupSessionId,
        writer: &Writer,
    ) -> Result<(Self, GroupPrekeyBundle), GroupSessionError> {
        let persona = writer.persona().ok_or(GroupSessionError::WriterNamesNoPersona)?;
        let rng = Rng::default();
        let identity_secret = SecretKey::from_rng(&rng)
            .map_err(|error| GroupSessionError::Engine(error.to_string()))?;
        Self::seated(group, &identity_secret, &rng, |bundle| {
            let author = writer.public_key();
            bundle.version = GROUP_PREKEY_LISTED_VERSION;
            bundle.persona = Some(persona);
            bundle.author = Some(author);
            bundle.identity_signature = writer
                .sign(&bundle.seat_signing_bytes(persona, author))?
                .to_vec();
            bundle.verify_seat()
        })
    }

    /// The shared start: keys, one pre-key, and the bundle `vouch` completes,
    /// answering the root the seat stands under.
    pub(super) fn seated(
        group: GroupSessionId,
        identity_secret: &SecretKey,
        rng: &Rng,
        vouch: impl FnOnce(&mut GroupPrekeyBundle) -> Result<[u8; 32], GroupSessionError>,
    ) -> Result<(Self, GroupPrekeyBundle), GroupSessionError> {
        let engine = |error: &dyn fmt::Display| GroupSessionError::Engine(error.to_string());
        let keys = KeyManager::init(identity_secret).map_err(|error| engine(&error))?;
        let keys = KeyManager::rotate_prekey(keys, Lifetime::default(), rng)
            .map_err(|error| engine(&error))?;
        let prekey = KeyManager::prekey_bundle(&keys).map_err(|error| engine(&error))?;
        let member = GroupRecipientId(prekey.identity_key().to_bytes());
        let payload =
            encode_cbor(&prekey).map_err(|error| GroupSessionError::Encode(error.to_string()))?;
        let mut public_bundle = GroupPrekeyBundle {
            version: GROUP_PREKEY_VERSION,
            group,
            recipient: member,
            payload,
            attestation: None,
            persona: None,
            author: None,
            identity_signature: Vec::new(),
        };
        let personae_root = vouch(&mut public_bundle)?;
        let pki = KeyRegistry::add_longterm_bundle(KeyRegistry::init(), member, prekey)
            .map_err(|error| engine(&error))?;
        let dcgka = Dcgka::init(member, keys, pki, OrderedMembership::init(member));
        let session = Self {
            version: GROUP_SESSION_VERSION,
            group,
            member,
            personae_root,
            dcgka: Some(dcgka),
            keyring: DataKeyring::new(),
            next_local_sequence: 0,
            next_remote_sequence: BTreeMap::new(),
            prekey_digests: BTreeMap::from([(member, public_bundle.digest()?)]),
            prekey_roots: BTreeMap::from([(member, personae_root)]),
        };
        Ok((session, public_bundle))
    }

    /// Register a listed pre-key, once the caller's directory has said that
    /// `persona` lists the seat's author for this group.
    ///
    /// # Errors
    ///
    /// The bundle is another group's, is not a listed one, does not verify,
    /// or names another persona than `persona`.
    pub fn register_listed_prekey(
        &mut self,
        bundle: &GroupPrekeyBundle,
        persona: [u8; 32],
    ) -> Result<(), GroupSessionError> {
        self.same_group(bundle)?;
        if bundle.version != GROUP_PREKEY_LISTED_VERSION {
            return Err(GroupSessionError::InvalidPrekeyBindings);
        }
        let (decoded, named) = bundle.decode_bundle()?;
        if named != persona {
            return Err(GroupSessionError::SeatPersonaMismatch {
                seat: bundle.recipient,
            });
        }
        self.register(bundle, decoded, persona)
    }

    /// Every recipient registered under `root`, members or not. A persona
    /// with several listed devices has several.
    pub fn recipients_for_root(&self, root: [u8; 32]) -> Vec<GroupRecipientId> {
        self.prekey_roots
            .iter()
            .filter(|(_, bound)| **bound == root)
            .map(|(recipient, _)| *recipient)
            .collect()
    }
}

impl From<SigningRefusal> for GroupSessionError {
    fn from(refusal: SigningRefusal) -> Self {
        Self::Signing(refusal.to_string())
    }
}
