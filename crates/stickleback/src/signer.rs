// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Signing an operation header with a key held elsewhere
//! (`dramatis/design_docs/2026-12-04_persona_document_plan.md`, D55).
//!
//! A writer key kept in custody answers its public key and signatures and
//! never its seed. p2mere builds and signs a header in one step through an
//! infallible [`Signer`]; [`sign_elsewhere`] gives it one that asks the
//! caller's function, and carries a refusal out before a header can leave.
//!
//! The signature is checked here, over the bytes the builder hands the
//! signer. p2mere's own `Header::verify` answers true outside its test
//! builds, on the ground that a header it built was signed by a key in
//! hand; that does not hold for a key held elsewhere.

use std::cell::RefCell;

use p2panda_core::identity::Signer;
use p2panda_core::operation::Builder;
use p2panda_core::traits::Extensions;
use p2panda_core::{Header, Signature, VerifyingKey};

/// Why no signed header was made.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SigningRefusal {
    /// The writer key is not an Ed25519 public key.
    #[error("the writer key is not an Ed25519 public key")]
    InvalidWriter,
    /// The signer made no signature: locked, not granted, gone.
    #[error("the signer refused: {0}")]
    Refused(String),
    /// The signature made does not verify under the writer key.
    #[error("the signature does not verify under the writer key")]
    WrongSignature,
}

struct Elsewhere<'a, F> {
    writer: VerifyingKey,
    sign: &'a F,
    refusal: RefCell<Option<SigningRefusal>>,
}

impl<F> Signer for Elsewhere<'_, F>
where
    F: Fn(&[u8]) -> Result<[u8; 64], String>,
{
    fn verifying_key(&self) -> VerifyingKey {
        self.writer
    }

    fn sign(&self, bytes: &[u8]) -> Signature {
        // The builder takes no error. A refusal is kept and read before
        // the header is returned.
        let refusal = match (self.sign)(bytes).map(|made| Signature::from_bytes(&made)) {
            Ok(signature) if self.writer.verify(bytes, &signature) => return signature,
            Ok(_) => SigningRefusal::WrongSignature,
            Err(reason) => SigningRefusal::Refused(reason),
        };
        self.refusal.replace(Some(refusal));
        Signature::from_bytes(&[0; 64])
    }
}

/// Build `builder` into a header by `writer`, signed by `sign`: a function
/// that takes the bytes to sign to wherever the key is and brings the
/// signature back, or says why there is none.
///
/// # Errors
///
/// [`SigningRefusal`]: `writer` is no key, `sign` refused, or what it
/// returned does not verify under `writer`.
pub fn sign_elsewhere<E, F>(
    builder: Builder<E>,
    extensions: E,
    writer: [u8; 32],
    sign: F,
) -> Result<Header<E>, SigningRefusal>
where
    E: Extensions,
    F: Fn(&[u8]) -> Result<[u8; 64], String>,
{
    let writer = VerifyingKey::from_bytes(&writer).map_err(|_| SigningRefusal::InvalidWriter)?;
    let signer = Elsewhere {
        writer,
        sign: &sign,
        refusal: RefCell::default(),
    };
    let header = builder.build(&signer, extensions);
    match signer.refusal.into_inner() {
        Some(refusal) => Err(refusal),
        None => Ok(header),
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

    fn builder() -> Builder<Ext> {
        Header::builder().body(b"body").seq_num(0)
    }

    #[test]
    fn a_signature_made_elsewhere_gives_the_header_the_key_itself_would() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let writer = *key.verifying_key().as_bytes();
        let held = builder().build(&key, Ext { topic: 3 });
        let asked = std::cell::Cell::new(0);
        let elsewhere = sign_elsewhere(builder(), Ext { topic: 3 }, writer, |bytes| {
            asked.set(asked.get() + 1);
            Ok(key.sign(bytes).to_bytes())
        })
        .unwrap();
        assert_eq!(asked.get(), 1);
        assert_eq!(elsewhere.encode(), held.encode());
        assert_eq!(elsewhere.hash(), held.hash());
    }

    #[test]
    fn a_refusal_another_keys_signature_and_a_key_that_is_none_give_no_header() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let writer = *key.verifying_key().as_bytes();
        let refused = sign_elsewhere(builder(), Ext { topic: 3 }, writer, |_| {
            Err("locked".to_string())
        });
        assert_eq!(refused, Err(SigningRefusal::Refused("locked".into())));

        let other = SigningKey::from_bytes(&[8; 32]);
        let wrong = sign_elsewhere(builder(), Ext { topic: 3 }, writer, |bytes| {
            Ok(other.sign(bytes).to_bytes())
        });
        assert_eq!(wrong, Err(SigningRefusal::WrongSignature));

        // Some 32 bytes are no curve point; such a writer signs nothing.
        let none = (0..=u8::MAX)
            .map(|byte| [byte; 32])
            .find(|bytes| VerifyingKey::from_bytes(bytes).is_err())
            .expect("a byte string that is no key");
        let unasked = sign_elsewhere(builder(), Ext { topic: 3 }, none, |_| {
            panic!("no signature is asked for a key that is none")
        });
        assert_eq!(unasked, Err(SigningRefusal::InvalidWriter));
    }
}
