use identity::AttestationKeys;
use insigne::CheckFault;
use insigne::DerivedKeyAttestation;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WriterBindingError {
    #[error("derived writer attestation does not check for this domain: {0}")]
    InvalidAttestation(CheckFault),
    #[error("derived writer attestation contains an invalid key")]
    InvalidDerivedWriter,
    #[error("derived writer attestation does not bind the operation signer")]
    SignerMismatch,
    #[error("derived writer attestation contains an invalid root key")]
    InvalidWriterRoot,
}

impl WriterBindingError {
    pub fn code(self) -> &'static str {
        match self {
            Self::InvalidAttestation(_) => "invalid-writer-attestation",
            Self::InvalidDerivedWriter => "invalid-derived-writer",
            Self::SignerMismatch => "writer-attestation-mismatch",
            Self::InvalidWriterRoot => "invalid-writer-root",
        }
    }
}

pub fn stable_writer_subject(
    signer: [u8; 32],
    attestation: Option<&DerivedKeyAttestation>,
    salt: &[u8],
) -> Result<[u8; 32], WriterBindingError> {
    let Some(attestation) = attestation else {
        return Ok(signer);
    };
    let checked = attestation
        .check(salt)
        .map_err(WriterBindingError::InvalidAttestation)?;
    let derived = attestation
        .derived_public_key()
        .map_err(|_| WriterBindingError::InvalidDerivedWriter)?
        .to_bytes();
    if derived != signer {
        return Err(WriterBindingError::SignerMismatch);
    }
    Ok(*checked.master())
}

pub trait NamesPersona {
    fn persona_key(&self) -> Option<[u8; 32]>;
}

mod handle;
pub use handle::Writer;

mod key;
pub use key::{DerivedKey, WriterKey, header_by};

#[cfg(feature = "directory")]
mod listed;
#[cfg(feature = "directory")]
pub use listed::{
    ListedWriter, PresentationFault, WriterUnlisted, listed_writer, operation_writer, presents,
};

#[cfg(test)]
mod tests {
    use super::*;
    use identity::{IdentityProvider, InMemoryProvider};

    #[test]
    fn direct_and_attested_writers_resolve_to_stable_subjects() {
        let identity = InMemoryProvider::from_seed([0x71; 32]);
        let salt = b"stickleback/writer-test";
        let derived = identity.derive_keypair(salt).unwrap();
        let attestation = identity.attest_derived_key(salt).unwrap();

        assert_eq!(
            stable_writer_subject(derived.public_key().to_bytes(), Some(&attestation), salt),
            Ok(identity.master_public_key().to_bytes())
        );
        assert_eq!(
            stable_writer_subject([0x22; 32], None, salt),
            Ok([0x22; 32])
        );
        assert_eq!(
            stable_writer_subject(
                derived.public_key().to_bytes(),
                Some(&attestation),
                b"other-domain",
            ),
            Err(WriterBindingError::InvalidAttestation(
                CheckFault::BadSignature
            ))
        );
    }
}
