use std::collections::BTreeMap;

use identity::{Ed25519Keypair, Ed25519PublicKey};

use super::canonical::{CanonicalError, from_canonical, to_canonical};
use super::envelope::{Verdict, sign_canonical, verify_envelope};
use super::header::{BodyValue, HeaderError, PackHeader};
use crate::schema::{Hash, SignatureRef, TrustEnvelope};

pub const SIGNED_PACK_FORMAT: &str = "mere.signed-pack/1";

/// A canonical pack and its detached signatures in one file. Its address is the digest of the
/// pack alone, so signing again does not move it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedPack {
    pub header: PackHeader,
    pub signer: Ed25519PublicKey,
    pub address: Hash,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignedPackError {
    Carrier(CanonicalError),
    Format,
    Header(HeaderError),
    Signature(Verdict),
}

impl std::fmt::Display for SignedPackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Carrier(e) => write!(f, "the signed pack is {e}"),
            Self::Format => write!(f, "this is not a {SIGNED_PACK_FORMAT} file"),
            Self::Header(e) => write!(f, "{e}"),
            Self::Signature(Verdict::Trusted(signers)) => {
                write!(f, "the pack has {} signers, not one", signers.len())
            }
            Self::Signature(Verdict::Unsigned) => f.write_str("the pack is unsigned"),
            Self::Signature(Verdict::Broken(step)) => {
                write!(f, "the pack signature failed: {step:?}")
            }
        }
    }
}

impl std::error::Error for SignedPackError {}

impl From<HeaderError> for SignedPackError {
    fn from(e: HeaderError) -> Self {
        Self::Header(e)
    }
}

impl SignedPack {
    pub fn seal(header: &PackHeader, keypair: &Ed25519Keypair) -> Result<Vec<u8>, SignedPackError> {
        let canonical = header.to_canonical()?;
        let signature = sign_canonical(&canonical, keypair).0;
        let carrier = BodyValue::Map(BTreeMap::from([
            (
                "format".to_string(),
                BodyValue::Text(SIGNED_PACK_FORMAT.to_string()),
            ),
            ("pack".to_string(), BodyValue::Bytes(canonical)),
            (
                "signatures".to_string(),
                BodyValue::Array(vec![BodyValue::Text(signature)]),
            ),
        ]));
        to_canonical(&carrier).map_err(SignedPackError::Carrier)
    }

    pub fn open(bytes: &[u8]) -> Result<Self, SignedPackError> {
        let carrier: BodyValue = from_canonical(bytes).map_err(SignedPackError::Carrier)?;
        let BodyValue::Map(mut fields) = carrier else {
            return Err(SignedPackError::Format);
        };
        let (
            Some(BodyValue::Text(format)),
            Some(BodyValue::Bytes(canonical)),
            Some(BodyValue::Array(bindings)),
            true,
        ) = (
            fields.remove("format"),
            fields.remove("pack"),
            fields.remove("signatures"),
            fields.is_empty(),
        )
        else {
            return Err(SignedPackError::Format);
        };
        if format != SIGNED_PACK_FORMAT {
            return Err(SignedPackError::Format);
        }
        let mut envelope = TrustEnvelope::self_asserted();
        for binding in bindings {
            let BodyValue::Text(binding) = binding else {
                return Err(SignedPackError::Format);
            };
            envelope.signatures.push(SignatureRef(binding));
        }
        let header = PackHeader::from_canonical(&canonical)?;
        match verify_envelope(&canonical, &envelope) {
            Verdict::Trusted(signers) if signers.len() == 1 => Ok(Self {
                header,
                signer: signers[0],
                address: Hash::of(&canonical),
            }),
            verdict => Err(SignedPackError::Signature(verdict)),
        }
    }

    pub fn label(&self) -> &str {
        self.header.participant_label().unwrap_or(&self.header.id)
    }

    pub fn signer_hex(&self) -> String {
        self.signer
            .to_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}
