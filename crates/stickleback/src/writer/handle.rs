// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Who signs an operation, and where the key is
//! (`dramatis/design_docs/2026-12-04_persona_document_plan.md`, D55, D75).
//!
//! A [`Writer`] is the writer's public key, the persona master key its
//! operations name (D53), and a function that signs bytes or says why it
//! did not. The key may sit in this process ([`Writer::in_process`]) or
//! elsewhere, in custody ([`Writer::elsewhere`]); a domain's authoring
//! paths take this one type, so the two are signed the same way.

use std::fmt;
use std::sync::Arc;

use identity::{
    Ed25519Keypair, Ed25519PublicKey, Ed25519Signature, IdentityError, IdentityProvider,
};
use p2panda_core::Header;
use p2panda_core::operation::Builder;
use p2panda_core::traits::Extensions;

use crate::signer::{SigningRefusal, sign_elsewhere};

type Sign = dyn Fn(&[u8]) -> Result<[u8; 64], String> + Send + Sync;

/// A writer: public key, the persona it names, and its signer.
#[derive(Clone)]
pub struct Writer {
    public: [u8; 32],
    persona: Option<[u8; 32]>,
    sign: Arc<Sign>,
}

impl Writer {
    /// A writer whose key is in this process. Its operations name no
    /// persona, as every operation did before D53.
    pub fn in_process(keypair: &Ed25519Keypair) -> Self {
        let held = keypair.clone();
        Self {
            public: keypair.public_key().to_bytes(),
            persona: None,
            sign: Arc::new(move |bytes| Ok(held.sign(bytes).to_bytes())),
        }
    }

    /// A writer whose key `provider` derives under `salt` and signs with
    /// wherever it holds it: in custody the key never leaves (dramatis
    /// persona document D92). Like [`Writer::in_process`], it names no
    /// persona: a derived key is attested, not listed.
    ///
    /// # Errors
    ///
    /// The provider's, reading the public half.
    pub fn derived(
        provider: Arc<dyn IdentityProvider>,
        salt: &[u8],
    ) -> Result<Self, IdentityError> {
        let public = provider.derived_public_key(salt)?.to_bytes();
        let salt = salt.to_vec();
        Ok(Self {
            public,
            persona: None,
            sign: Arc::new(move |bytes| {
                provider
                    .sign_derived(&salt, bytes)
                    .map(|(_, signature)| signature)
                    .map_err(|error| error.to_string())
            }),
        })
    }

    /// A writer whose key is held elsewhere, acting for the persona with
    /// master key `persona`. `sign` takes the bytes to the key and brings
    /// the signature back, or says why there is none.
    pub fn elsewhere<F>(public: [u8; 32], persona: [u8; 32], sign: F) -> Self
    where
        F: Fn(&[u8]) -> Result<[u8; 64], String> + Send + Sync + 'static,
    {
        Self {
            public,
            persona: Some(persona),
            sign: Arc::new(sign),
        }
    }

    /// The writer key: the operation's signer.
    pub fn public_key(&self) -> [u8; 32] {
        self.public
    }

    /// The persona master key the writer's operations name, if any.
    pub fn persona(&self) -> Option<[u8; 32]> {
        self.persona
    }

    /// The signing function, for [`sign_elsewhere`].
    pub fn signer(&self) -> impl Fn(&[u8]) -> Result<[u8; 64], String> + '_ {
        |bytes| (self.sign)(bytes)
    }

    /// Sign `bytes` and check the signature under the writer key.
    ///
    /// # Errors
    ///
    /// [`SigningRefusal`]: the key is no key, the signer refused, or what it
    /// returned does not verify.
    pub fn sign(&self, bytes: &[u8]) -> Result<[u8; 64], SigningRefusal> {
        let key = Ed25519PublicKey::from_bytes(&self.public)
            .map_err(|_| SigningRefusal::InvalidWriter)?;
        let made = (self.sign)(bytes).map_err(SigningRefusal::Refused)?;
        if key.verify(bytes, &Ed25519Signature::from_bytes(&made)) {
            Ok(made)
        } else {
            Err(SigningRefusal::WrongSignature)
        }
    }

    /// Build `builder` into a header signed by this writer.
    ///
    /// # Errors
    ///
    /// As [`sign_elsewhere`].
    pub fn header<E: Extensions>(
        &self,
        builder: Builder<E>,
        extensions: E,
    ) -> Result<Header<E>, SigningRefusal> {
        sign_elsewhere(builder, extensions, self.public, self.signer())
    }
}

impl fmt::Debug for Writer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Writer")
            .field("public", &self.public)
            .field("persona", &self.persona)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use p2panda_core::SigningKey;
    use serde::{Deserialize, Serialize};

    use super::*;

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct Ext {
        topic: u8,
    }

    #[test]
    fn a_writer_is_shared_across_threads_and_shows_no_secret() {
        fn shared<T: Clone + Send + Sync>() {}
        shared::<Writer>();
        let writer = Writer::in_process(&Ed25519Keypair::from_seed([3; 32]));
        let shown = format!("{writer:?}");
        assert!(shown.starts_with("Writer"));
        assert!(!shown.contains("sign"));
    }

    #[test]
    fn a_refusal_or_a_wrong_signature_signs_nothing() {
        let key = Ed25519Keypair::from_seed([4; 32]);
        let public = key.public_key().to_bytes();
        let refused = Writer::elsewhere(public, [9; 32], |_| Err("locked".into()));
        assert_eq!(
            refused.sign(b"claim"),
            Err(SigningRefusal::Refused("locked".into()))
        );
        let other = Ed25519Keypair::from_seed([5; 32]);
        let wrong = Writer::elsewhere(public, [9; 32], move |bytes| {
            Ok(other.sign(bytes).to_bytes())
        });
        assert_eq!(wrong.sign(b"claim"), Err(SigningRefusal::WrongSignature));
        assert_eq!(
            wrong.header(Header::builder().body(b"body"), Ext { topic: 1 }),
            Err(SigningRefusal::WrongSignature)
        );
        let held = Writer::in_process(&key);
        assert_eq!(held.sign(b"claim"), Ok(key.sign(b"claim").to_bytes()));
        assert_eq!(held.persona(), None);
    }

    /// A header a writer builds is the one its key builds in place.
    #[test]
    fn a_writers_header_is_the_one_its_key_would_build() {
        let seed = [6; 32];
        let writer = Writer::in_process(&Ed25519Keypair::from_seed(seed));
        let made = writer
            .header(Header::builder().body(b"body"), Ext { topic: 2 })
            .unwrap();
        let direct = Header::builder()
            .body(b"body")
            .build(&SigningKey::from_bytes(&seed), Ext { topic: 2 });
        assert_eq!(made.hash(), direct.hash());
        assert_eq!(made.verifying_key.as_bytes(), &writer.public_key());
    }

    /// A provider that signs and never releases, as custody (D92).
    struct Keeps(identity::InMemoryProvider);

    impl IdentityProvider for Keeps {
        fn master_public_key(&self) -> Ed25519PublicKey {
            self.0.master_public_key()
        }

        fn derive_keypair(&self, _: &[u8]) -> Result<Ed25519Keypair, IdentityError> {
            Err(IdentityError::DerivationFailed("never released".into()))
        }

        fn attest_derived_key(
            &self,
            salt: &[u8],
        ) -> Result<insigne::DerivedKeyAttestation, IdentityError> {
            self.0.attest_derived_key(salt)
        }

        fn derived_public_key(&self, salt: &[u8]) -> Result<Ed25519PublicKey, IdentityError> {
            self.0.derived_public_key(salt)
        }

        fn sign_derived(
            &self,
            salt: &[u8],
            message: &[u8],
        ) -> Result<([u8; 32], [u8; 64]), IdentityError> {
            self.0.sign_derived(salt, message)
        }
    }

    /// A derived writer signs where its provider keeps the key, names no
    /// persona, and builds the header its key would.
    #[test]
    fn a_derived_writer_signs_without_a_release() {
        let inner = identity::InMemoryProvider::from_seed([7; 32]);
        let key = inner.derive_keypair(b"lane").unwrap();
        let writer = Writer::derived(Arc::new(Keeps(inner)), b"lane").unwrap();
        assert_eq!(writer.public_key(), key.public_key().to_bytes());
        assert_eq!(writer.persona(), None);
        let made = writer
            .header(Header::builder().body(b"body"), Ext { topic: 3 })
            .unwrap();
        let direct = Writer::in_process(&key)
            .header(Header::builder().body(b"body"), Ext { topic: 3 })
            .unwrap();
        assert_eq!(made.hash(), direct.hash());
    }
}
