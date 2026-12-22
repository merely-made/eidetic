#[cfg(feature = "pack-authoring")]
mod authored;
mod body;
mod canonical;
#[cfg(feature = "pack-signing")]
mod envelope;
mod header;
mod participant;
#[cfg(feature = "pack-signing")]
mod signed;

#[cfg(feature = "pack-authoring")]
pub use authored::{AuthoredError, compile_authored};
pub use body::{
    BodyError, Entail, LabelDefaults, LensBody, OWL_EQUIVALENT_PROPERTY, Presentation, RDFS_SUB_PROPERTY_OF,
    SCHEMA_PREDICATES, Selection, Settlement, Term, TermKind, Triple, TypedBody, VocabularyBody,
};
pub use canonical::{CanonicalError, from_canonical, to_canonical};
#[cfg(feature = "pack-signing")]
pub use envelope::{
    Admission, Broken, COSE_SIGN1_PREFIX, NoReview, Origin, PACK_ALG, Refusal, SignerReview,
    TrustPolicy, Verdict, sign_canonical, verify_envelope,
};
pub use header::{
    BodyValue, Contribution, ContributionKind, HeaderError, Multihash, PACK2_CDDL, PACK2_FORMAT,
    PackHeader, PackKind, Part, Pin, Requirement,
};
pub use participant::{ASSET, WASM_COMPONENT};
#[cfg(feature = "pack-signing")]
pub use signed::{SIGNED_PACK_FORMAT, SignedPack, SignedPackError};

#[cfg(all(test, feature = "pack-authoring"))]
mod v2_authored_tests;
#[cfg(test)]
mod v2_body_tests;
#[cfg(test)]
mod v2_codec_tests;
#[cfg(all(test, feature = "pack-signing"))]
mod v2_cose_vectors;
#[cfg(all(test, feature = "pack-signing"))]
mod v2_costs;
#[cfg(all(test, feature = "pack-signing"))]
mod v2_envelope_tests;
#[cfg(test)]
mod v2_inverse_tests;
#[cfg(test)]
mod v2_label_defaults_tests;
#[cfg(all(test, feature = "pack-signing"))]
mod v2_signed_tests;
#[cfg(test)]
mod v2_triples_tests;
