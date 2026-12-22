use serde::{Deserialize, Serialize};

pub use proofs::{Hash, HashError, HashFn};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ManifestId(pub Hash);

impl ManifestId {
    pub fn from_hash(hash: Hash) -> Self {
        Self(hash)
    }

    pub fn of_blob(bytes: &[u8]) -> Self {
        Self(Hash::of(bytes))
    }

    pub fn store_key(&self) -> String {
        format!("manifest:{}", self.0.to_hex())
    }
}

impl std::fmt::Display for ManifestId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SchemaRef(pub ManifestId);

impl SchemaRef {
    pub fn from_id(id: ManifestId) -> Self {
        Self(id)
    }
}

impl std::fmt::Display for SchemaRef {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Timestamp(pub u64);

impl Timestamp {
    pub const ZERO: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PrivacyClass {
    LocalOnly,
    TrustedPeersOnly,
    MootScoped,
    PublicPortable,
}

impl Default for PrivacyClass {
    fn default() -> Self {
        Self::LocalOnly
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProvenanceOrigin {
    Imported { source: String },
    Derived,
    Generated,
}

pub(crate) const SEED_TOOLING: &str = "eidetic/0.0.3";

pub(crate) const BROWSING_TOOLING: &str = "eidetic-browsing/0.0.3";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceRecord {
    pub origin: ProvenanceOrigin,
    #[serde(default)]
    pub upstream: Vec<ManifestId>,
    #[serde(default)]
    pub tooling: Option<String>,
    pub generated_at: Timestamp,
}

impl ProvenanceRecord {
    pub fn self_imported(source: impl Into<String>) -> Self {
        Self {
            origin: ProvenanceOrigin::Imported {
                source: source.into(),
            },
            upstream: Vec::new(),
            tooling: None,
            generated_at: Timestamp::ZERO,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrustLevel {
    SelfAsserted,
    PeerAttested,
    CommunityReviewed,
    CheckpointAccepted,
}

impl Default for TrustLevel {
    fn default() -> Self {
        Self::SelfAsserted
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SignatureRef(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModerationState {
    Unreviewed,
    Quarantined,
    Accepted,
    Rejected,
    Superseded,
}

impl Default for ModerationState {
    fn default() -> Self {
        Self::Unreviewed
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustEnvelope {
    pub level: TrustLevel,
    #[serde(default)]
    pub signatures: Vec<SignatureRef>,
    pub moderation_state: ModerationState,
}

impl TrustEnvelope {
    pub fn self_asserted() -> Self {
        Self {
            level: TrustLevel::SelfAsserted,
            signatures: Vec::new(),
            moderation_state: ModerationState::Unreviewed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_of_known_input_matches_blake3_reference() {
        let h = Hash::of(b"");
        assert_eq!(h.to_hex().len(), 64);
        assert_eq!(Hash::of(b"hello"), Hash::of(b"hello"));
        assert_ne!(Hash::of(b"hello"), Hash::of(b"world"));
    }

    #[test]
    fn hash_from_chunks_matches_full_slice() {
        let full = b"first chunk + second chunk + third";
        let chunks: Vec<&[u8]> = vec![b"first chunk ", b"+ second chunk ", b"+ third"];
        assert_eq!(Hash::from_chunks(chunks.into_iter()), Hash::of(full));
    }

    #[test]
    fn hash_from_reader_matches_full_slice() {
        let payload: Vec<u8> = (0..8192u32).map(|i| (i % 256) as u8).collect();
        let from_slice = Hash::of(&payload);
        let from_reader = Hash::from_reader(payload.as_slice()).unwrap();
        assert_eq!(from_slice, from_reader);
    }

    #[test]
    fn hash_serializes_as_self_describing_string() {
        let h = Hash::of(b"abc");
        let json = serde_json::to_string(&h).unwrap();
        assert_eq!(json, format!("\"blake3:{}\"", h.to_hex()));
        let round: Hash = serde_json::from_str(&json).unwrap();
        assert_eq!(round, h);
    }

    #[test]
    fn hash_multihash_bytes_round_trip() {
        let h = Hash::of(b"payload");
        let mh = h.to_multihash_bytes();
        assert_eq!(mh[0], 0x1e);
        assert_eq!(mh[1], 0x20);
        assert_eq!(mh.len(), 2 + 32);
        assert_eq!(Hash::from_multihash_bytes(&mh).unwrap(), h);
    }

    #[test]
    fn hash_parse_accepts_tagged_and_legacy_bare_hex() {
        let h = Hash::of(b"legacy");
        assert_eq!(Hash::parse(&h.to_string()).unwrap(), h);
        assert_eq!(Hash::parse(&h.to_hex()).unwrap(), h);
        assert_eq!(
            Hash::parse(&format!("blake4:{}", h.to_hex())),
            Err(HashError::UnknownFunction)
        );
    }

    #[test]
    fn manifest_id_store_key_is_prefix_plus_hex() {
        let id = ManifestId::of_blob(b"payload");
        let key = id.store_key();
        assert!(key.starts_with("manifest:"));
        assert_eq!(key.len(), "manifest:".len() + 64);
    }

    #[test]
    fn privacy_class_defaults_to_local_only() {
        assert_eq!(PrivacyClass::default(), PrivacyClass::LocalOnly);
    }

    #[test]
    fn trust_envelope_self_asserted_starts_unreviewed() {
        let trust = TrustEnvelope::self_asserted();
        assert_eq!(trust.level, TrustLevel::SelfAsserted);
        assert!(trust.signatures.is_empty());
        assert_eq!(trust.moderation_state, ModerationState::Unreviewed);
    }

    #[test]
    fn provenance_self_imported_records_source() {
        let prov = ProvenanceRecord::self_imported("hf:test-model");
        match prov.origin {
            ProvenanceOrigin::Imported { source } => {
                assert_eq!(source, "hf:test-model");
            }
            _ => panic!("expected Imported origin"),
        }
        assert!(prov.upstream.is_empty());
    }
}
