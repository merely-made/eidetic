use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use coset::{
    Algorithm, ContentType, CoseSign1, CoseSign1Builder, HeaderBuilder, TaggedCborSerializable,
    iana,
};
use identity::{Ed25519Keypair, Ed25519PublicKey, Ed25519Signature};
use insigne::TypedKey;

use super::PackVerdict;
use super::header::PACK2_FORMAT;
use crate::schema::{SignatureRef, TrustEnvelope};

pub const COSE_SIGN1_PREFIX: &str = "cose-sign1:";

pub const PACK_ALG: iana::Algorithm = iana::Algorithm::Ed25519;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    Encoding,
    Structure,
    NotDeterministic,
    AttachedPayload,
    Critical,
    DuplicateLabel,
    AlgNotProtected,
    WrongAlg,
    ContentType,
    Kid,
    SignatureLength,
    Signature,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Trusted(Vec<Ed25519PublicKey>),
    Unsigned,
    Broken(Broken),
}

impl Verdict {
    pub fn rung(&self) -> PackVerdict {
        match self {
            Self::Trusted(_) => PackVerdict::Trusted,
            Self::Unsigned => PackVerdict::Unsigned,
            Self::Broken(_) => PackVerdict::Broken,
        }
    }
}

pub fn sign_canonical(canonical: &[u8], keypair: &Ed25519Keypair) -> SignatureRef {
    let kid = TypedKey::ed25519(keypair.public_key().to_bytes()).to_text();
    let protected = HeaderBuilder::new()
        .algorithm(PACK_ALG)
        .content_type(PACK2_FORMAT.to_string())
        .key_id(kid.into_bytes())
        .build();
    let sign1 = CoseSign1Builder::new()
        .protected(protected)
        .create_detached_signature(canonical, b"", |tbs| keypair.sign(tbs).to_bytes().to_vec())
        .build();
    let bytes = sign1.to_tagged_vec().unwrap_or_default();
    SignatureRef(format!(
        "{COSE_SIGN1_PREFIX}{}",
        URL_SAFE_NO_PAD.encode(bytes)
    ))
}

pub fn verify_envelope(canonical: &[u8], envelope: &TrustEnvelope) -> Verdict {
    let mut signers = Vec::new();
    for sig in &envelope.signatures {
        let Some(encoded) = sig.0.strip_prefix(COSE_SIGN1_PREFIX) else {
            continue;
        };
        match verify_binding(encoded, canonical) {
            Ok(signer) => signers.push(signer),
            Err(step) => return Verdict::Broken(step),
        }
    }
    if signers.is_empty() {
        Verdict::Unsigned
    } else {
        Verdict::Trusted(signers)
    }
}

fn verify_binding(encoded: &str, canonical: &[u8]) -> Result<Ed25519PublicKey, Broken> {
    let bytes = URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(|_| Broken::Encoding)?;
    let sign1 = CoseSign1::from_tagged_slice(&bytes).map_err(|_| Broken::Structure)?;
    if sign1.clone().to_tagged_vec().ok().as_deref() != Some(bytes.as_slice()) {
        return Err(Broken::NotDeterministic);
    }
    if sign1.payload.is_some() {
        return Err(Broken::AttachedPayload);
    }
    let signer = check_headers(&sign1)?;
    check_signature(&sign1, canonical, &signer)?;
    Ok(signer)
}

fn check_headers(sign1: &CoseSign1) -> Result<Ed25519PublicKey, Broken> {
    let protected = &sign1.protected.header;
    let unprotected = &sign1.unprotected;
    if !protected.crit.is_empty() || !unprotected.crit.is_empty() {
        return Err(Broken::Critical);
    }
    let both = (protected.alg.is_some() && unprotected.alg.is_some())
        || (protected.content_type.is_some() && unprotected.content_type.is_some())
        || (!protected.key_id.is_empty() && !unprotected.key_id.is_empty())
        || (!protected.iv.is_empty() && !unprotected.iv.is_empty())
        || (!protected.partial_iv.is_empty() && !unprotected.partial_iv.is_empty())
        || protected
            .rest
            .iter()
            .any(|(label, _)| unprotected.rest.iter().any(|(other, _)| other == label));
    if both {
        return Err(Broken::DuplicateLabel);
    }
    match &protected.alg {
        None => return Err(Broken::AlgNotProtected),
        Some(alg) if *alg != Algorithm::Assigned(PACK_ALG) => return Err(Broken::WrongAlg),
        Some(_) => {}
    }
    if protected.content_type != Some(ContentType::Text(PACK2_FORMAT.to_string())) {
        return Err(Broken::ContentType);
    }
    ed25519_kid(&protected.key_id).ok_or(Broken::Kid)
}

fn ed25519_kid(kid: &[u8]) -> Option<Ed25519PublicKey> {
    let text = std::str::from_utf8(kid).ok()?;
    match text.parse::<TypedKey>().ok()? {
        TypedKey::Ed25519(bytes) => Ed25519PublicKey::from_bytes(&bytes).ok(),
        _ => None,
    }
}

pub(crate) fn check_signature(
    sign1: &CoseSign1,
    detached: &[u8],
    key: &Ed25519PublicKey,
) -> Result<(), Broken> {
    let signature: [u8; 64] = sign1
        .signature
        .as_slice()
        .try_into()
        .map_err(|_| Broken::SignatureLength)?;
    let tbs = match sign1.payload {
        Some(_) => sign1.tbs_data(b""),
        None => sign1.tbs_detached_data(detached, b""),
    };
    if key.verify(&tbs, &Ed25519Signature::from_bytes(&signature)) {
        Ok(())
    } else {
        Err(Broken::Signature)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Local,
    CrossesTrust,
}

pub trait SignerReview {
    fn accepts(&self, pack_id: &str, signer: &Ed25519PublicKey) -> bool;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NoReview;

impl SignerReview for NoReview {
    fn accepts(&self, _pack_id: &str, _signer: &Ed25519PublicKey) -> bool {
        false
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admission {
    Release,
    Reviewed(Ed25519PublicKey),
    Local,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Broken(Broken),
    Unsigned,
    UnacceptedSigner(Vec<Ed25519PublicKey>),
}

#[derive(Clone, Debug)]
pub struct TrustPolicy<R> {
    pub release_key: Ed25519PublicKey,
    pub review: R,
}

impl<R: SignerReview> TrustPolicy<R> {
    pub fn admit(
        &self,
        pack_id: &str,
        verdict: &Verdict,
        origin: Origin,
    ) -> Result<Admission, Refusal> {
        let signers = match verdict {
            Verdict::Broken(step) => return Err(Refusal::Broken(*step)),
            Verdict::Unsigned => {
                return match origin {
                    Origin::Local => Ok(Admission::Local),
                    Origin::CrossesTrust => Err(Refusal::Unsigned),
                };
            }
            Verdict::Trusted(signers) => signers,
        };
        if signers.contains(&self.release_key) {
            return Ok(Admission::Release);
        }
        if let Some(signer) = signers.iter().find(|s| self.review.accepts(pack_id, s)) {
            return Ok(Admission::Reviewed(*signer));
        }
        match origin {
            Origin::Local => Ok(Admission::Local),
            Origin::CrossesTrust => Err(Refusal::UnacceptedSigner(signers.clone())),
        }
    }
}
