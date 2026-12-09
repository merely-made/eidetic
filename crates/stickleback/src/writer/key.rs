// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! One writer key, borrowed for a call: its public half and a way to sign
//! with it wherever it is held (dramatis persona document D92).
//!
//! An authoring call that signs once takes `&dyn WriterKey`. A [`Writer`]
//! is one, an in-process keypair is one, and a [`DerivedKey`] signs through
//! a borrowed provider's `sign_derived`, so the key stays where the
//! provider keeps it.

use identity::{
    Ed25519Keypair, Ed25519PublicKey, Ed25519Signature, IdentityError, IdentityProvider,
};
use p2panda_core::Header;
use p2panda_core::operation::Builder;
use p2panda_core::traits::Extensions;

use super::Writer;
use crate::signer::{SigningRefusal, sign_elsewhere};

/// A writer key: its public half, and a signer for it. Shared across
/// threads, so a future holding one stays `Send`.
pub trait WriterKey: Send + Sync {
    /// The writer key: the operation's signer.
    fn public_key(&self) -> [u8; 32];

    /// Sign `bytes` as this key.
    ///
    /// # Errors
    ///
    /// [`SigningRefusal`]: the signer refused, or its signature does not
    /// verify.
    fn sign(&self, bytes: &[u8]) -> Result<[u8; 64], SigningRefusal>;
}

/// Build `builder` into a header signed by `key`.
///
/// # Errors
///
/// As [`sign_elsewhere`].
pub fn header_by<E: Extensions>(
    key: &dyn WriterKey,
    builder: Builder<E>,
    extensions: E,
) -> Result<Header<E>, SigningRefusal> {
    sign_elsewhere(builder, extensions, key.public_key(), |bytes| {
        key.sign(bytes).map_err(|refusal| refusal.to_string())
    })
}

impl WriterKey for Writer {
    fn public_key(&self) -> [u8; 32] {
        Writer::public_key(self)
    }

    fn sign(&self, bytes: &[u8]) -> Result<[u8; 64], SigningRefusal> {
        Writer::sign(self, bytes)
    }
}

impl WriterKey for Ed25519Keypair {
    fn public_key(&self) -> [u8; 32] {
        Ed25519Keypair::public_key(self).to_bytes()
    }

    fn sign(&self, bytes: &[u8]) -> Result<[u8; 64], SigningRefusal> {
        Ok(Ed25519Keypair::sign(self, bytes).to_bytes())
    }
}

/// The key `provider` derives under `salt`, signed with where the provider
/// keeps it. Borrowed, for a call; [`Writer::derived`] keeps one.
pub struct DerivedKey<'a, P: IdentityProvider + ?Sized> {
    provider: &'a P,
    salt: Vec<u8>,
    public: [u8; 32],
}

impl<'a, P: IdentityProvider + ?Sized> DerivedKey<'a, P> {
    /// The key under `salt`, its public half read from `provider`.
    ///
    /// # Errors
    ///
    /// The provider's, reading the public half.
    pub fn new(provider: &'a P, salt: &[u8]) -> Result<Self, IdentityError> {
        let public = provider.derived_public_key(salt)?.to_bytes();
        Ok(Self {
            provider,
            salt: salt.to_vec(),
            public,
        })
    }
}

impl<P: IdentityProvider + ?Sized> WriterKey for DerivedKey<'_, P> {
    fn public_key(&self) -> [u8; 32] {
        self.public
    }

    fn sign(&self, bytes: &[u8]) -> Result<[u8; 64], SigningRefusal> {
        let key = Ed25519PublicKey::from_bytes(&self.public)
            .map_err(|_| SigningRefusal::InvalidWriter)?;
        let (_, made) = self
            .provider
            .sign_derived(&self.salt, bytes)
            .map_err(|error| SigningRefusal::Refused(error.to_string()))?;
        if key.verify(bytes, &Ed25519Signature::from_bytes(&made)) {
            Ok(made)
        } else {
            Err(SigningRefusal::WrongSignature)
        }
    }
}

#[cfg(test)]
mod tests {
    use identity::InMemoryProvider;
    use serde::{Deserialize, Serialize};

    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct Ext {
        n: u8,
    }

    #[test]
    fn a_derived_key_signs_the_header_its_released_key_would() {
        let provider = InMemoryProvider::from_seed([0x5d; 32]);
        let derived = DerivedKey::new(&provider, b"writer-key").unwrap();
        let released = provider.derive_keypair(b"writer-key").unwrap();
        assert_eq!(
            WriterKey::public_key(&derived),
            WriterKey::public_key(&released)
        );
        let by_derived = header_by(
            &derived,
            Header::builder().body(b"x").seq_num(0),
            Ext { n: 1 },
        )
        .unwrap();
        let by_released = header_by(
            &released,
            Header::builder().body(b"x").seq_num(0),
            Ext { n: 1 },
        )
        .unwrap();
        assert_eq!(by_derived.hash(), by_released.hash());
    }
}
