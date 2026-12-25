use p2panda_core::cbor::{decode_cbor, encode_cbor};
use p2panda_encryption::Rng;
use p2panda_encryption::crypto::xchacha20::XAeadNonce;
use p2panda_encryption::data_scheme::{
    GroupSecret, GroupSecretId, SecretBundle, SecretBundleState, decrypt_data, encrypt_data,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "WireEncryptionMode")]
pub enum GroupEncryptionMode {
    Data,
}

#[derive(Deserialize)]
enum WireEncryptionMode {
    Data,
    Message,
}

impl TryFrom<WireEncryptionMode> for GroupEncryptionMode {
    type Error = &'static str;

    fn try_from(value: WireEncryptionMode) -> Result<Self, Self::Error> {
        match value {
            WireEncryptionMode::Data => Ok(Self::Data),
            WireEncryptionMode::Message => {
                Err("retired group encryption mode Message: removed with the message scheme")
            }
        }
    }
}

pub const DEFAULT_RETAINED_DATA_EPOCHS: usize = 8;
pub const DEFAULT_RETAINED_DATA_SECS: u64 = 90 * 24 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupEncryptionProfile {
    pub mode: GroupEncryptionMode,
    pub retained_data_epochs: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retained_data_secs: Option<u64>,
}

impl GroupEncryptionProfile {
    pub const fn durable_data(retained_data_epochs: usize) -> Self {
        Self {
            mode: GroupEncryptionMode::Data,
            retained_data_epochs,
            retained_data_secs: None,
        }
    }

    #[must_use]
    pub const fn forgetting_after(mut self, secs: u64) -> Self {
        self.retained_data_secs = Some(secs);
        self
    }

    pub(crate) fn now_secs(self) -> u64 {
        if self.retained_data_secs.is_none() {
            return 0;
        }
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs())
    }

    pub const fn bounded_durable() -> Self {
        Self::durable_data(DEFAULT_RETAINED_DATA_EPOCHS)
            .forgetting_after(DEFAULT_RETAINED_DATA_SECS)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupCiphertext {
    pub epoch: GroupSecretId,
    pub nonce: XAeadNonce,
    pub ciphertext: Vec<u8>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DataKeyring {
    version: u16,
    secrets: SecretBundleState,
    #[serde(default)]
    epoch_order_version: u16,
    #[serde(default)]
    installed_epochs: Vec<GroupSecretId>,
}

impl Default for DataKeyring {
    fn default() -> Self {
        Self::new()
    }
}

impl DataKeyring {
    const VERSION: u16 = 1;

    pub fn new() -> Self {
        Self {
            version: Self::VERSION,
            secrets: SecretBundle::init(),
            epoch_order_version: 1,
            installed_epochs: Vec::new(),
        }
    }

    pub fn rotate(&mut self, rng: &Rng) -> Result<GroupSecret, GroupCryptoError> {
        let secret = SecretBundle::generate(&self.secrets, rng)
            .map_err(|error| GroupCryptoError::Engine(error.to_string()))?;
        self.install(secret.clone());
        Ok(secret)
    }

    pub fn rotate_random(&mut self) -> Result<GroupSecret, GroupCryptoError> {
        self.rotate(&Rng::default())
    }

    pub fn install(&mut self, secret: GroupSecret) {
        let epoch = secret.id();
        let age = (secret.timestamp(), epoch);
        let was_present = self.secrets.contains(&epoch);
        let current = std::mem::replace(&mut self.secrets, SecretBundle::init());
        self.secrets = SecretBundle::insert(current, secret);
        if !was_present && self.epoch_order_version == 1 {
            // Two members can rotate without seeing each other, so an older secret can arrive last.
            let at = self
                .installed_epochs
                .iter()
                .rposition(|held| {
                    self.secrets
                        .get(held)
                        .is_some_and(|held| (held.timestamp(), held.id()) < age)
                })
                .map_or(0, |before| before + 1);
            self.installed_epochs.insert(at, epoch);
        }
    }

    pub(crate) fn install_bundle(&mut self, bundle: SecretBundleState) -> Vec<GroupSecretId> {
        let mut secrets: Vec<_> = bundle.into_iter().map(|(_, secret)| secret).collect();
        secrets.sort_by_key(|secret| (secret.timestamp(), secret.id()));
        let mut installed = Vec::with_capacity(secrets.len());
        for secret in secrets {
            let epoch = secret.id();
            if !self.contains(&epoch) {
                installed.push(epoch);
            }
            self.install(secret);
        }
        installed
    }

    pub(crate) fn secret_bundle(&self) -> &SecretBundleState {
        &self.secrets
    }

    pub fn contains(&self, epoch: &GroupSecretId) -> bool {
        self.secrets.contains(epoch)
    }

    pub fn epoch_count(&self) -> usize {
        self.secrets.len()
    }

    pub fn epoch_ids(&self) -> Vec<GroupSecretId> {
        let mut ids: Vec<_> = self.secrets.ids().copied().collect();
        ids.sort();
        ids
    }

    pub fn current_epoch(&self) -> Option<GroupSecretId> {
        self.secrets.latest().map(GroupSecret::id)
    }

    pub fn epochs_oldest_first(&self) -> Option<&[GroupSecretId]> {
        if self.epoch_order_version != 1
            || self.installed_epochs.len() != self.secrets.len()
            || self
                .installed_epochs
                .iter()
                .any(|epoch| !self.secrets.contains(epoch))
            || self.installed_epochs.last().copied() != self.current_epoch()
        {
            return None;
        }
        Some(&self.installed_epochs)
    }

    pub fn seal(&self, plaintext: &[u8], rng: &Rng) -> Result<GroupCiphertext, GroupCryptoError> {
        let secret = self
            .secrets
            .latest()
            .ok_or(GroupCryptoError::MissingCurrentEpoch)?;
        let nonce = rng
            .random_array()
            .map_err(|error| GroupCryptoError::Engine(error.to_string()))?;
        let ciphertext = encrypt_data(plaintext, secret, nonce)
            .map_err(|error| GroupCryptoError::Engine(error.to_string()))?;
        Ok(GroupCiphertext {
            epoch: secret.id(),
            nonce,
            ciphertext,
        })
    }

    pub fn seal_random(&self, plaintext: &[u8]) -> Result<GroupCiphertext, GroupCryptoError> {
        self.seal(plaintext, &Rng::default())
    }

    pub fn open(&self, envelope: &GroupCiphertext) -> Result<Vec<u8>, GroupCryptoError> {
        let secret = self
            .secrets
            .get(&envelope.epoch)
            .ok_or(GroupCryptoError::UnknownEpoch(envelope.epoch))?;
        decrypt_data(&envelope.ciphertext, secret, envelope.nonce)
            .map_err(|error| GroupCryptoError::Engine(error.to_string()))
    }

    pub fn forget_authorized(&mut self, epoch: &GroupSecretId) -> bool {
        let current = std::mem::replace(&mut self.secrets, SecretBundle::init());
        let (next, removed) = SecretBundle::remove(current, epoch);
        self.secrets = next;
        if removed.is_some() && self.epoch_order_version == 1 {
            self.installed_epochs.retain(|candidate| candidate != epoch);
        }
        removed.is_some()
    }

    pub(crate) fn first_in_window(
        &self,
        order: &[GroupSecretId],
        profile: GroupEncryptionProfile,
        now_secs: u64,
    ) -> usize {
        let by_count = order.len().saturating_sub(profile.retained_data_epochs);
        let Some(limit) = profile.retained_data_secs else {
            return by_count;
        };
        let superseded_and_aged = order[1.min(order.len())..]
            .iter()
            .take_while(|next| {
                self.secrets
                    .get(next)
                    .is_some_and(|next| now_secs.saturating_sub(next.timestamp()) > limit)
            })
            .count();
        by_count.max(superseded_and_aged)
    }

    pub fn forget_outside_window(
        &mut self,
        profile: GroupEncryptionProfile,
        now_secs: u64,
    ) -> Vec<GroupSecretId> {
        let Some(order) = self.epochs_oldest_first() else {
            return Vec::new();
        };
        let first = self
            .first_in_window(order, profile, now_secs)
            .min(order.len().saturating_sub(1));
        let expired: Vec<_> = order[..first].to_vec();
        for epoch in &expired {
            self.forget_authorized(epoch);
        }
        expired
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, GroupCryptoError> {
        encode_cbor(self).map_err(|error| GroupCryptoError::Encode(error.to_string()))
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, GroupCryptoError> {
        let state: Self =
            decode_cbor(bytes).map_err(|error| GroupCryptoError::Decode(error.to_string()))?;
        state.validate()?;
        Ok(state)
    }

    pub(crate) fn validate(&self) -> Result<(), GroupCryptoError> {
        let state = self;
        if state.version != Self::VERSION {
            return Err(GroupCryptoError::UnsupportedVersion(state.version));
        }
        if state.epoch_order_version > 1 {
            return Err(GroupCryptoError::UnsupportedEpochOrderVersion(
                state.epoch_order_version,
            ));
        }
        if state.epoch_order_version == 0 && !state.installed_epochs.is_empty()
            || state.epoch_order_version == 1 && state.epochs_oldest_first().is_none()
        {
            return Err(GroupCryptoError::InvalidEpochOrder);
        }
        Ok(())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum GroupCryptoError {
    #[error("group has no current data-encryption epoch")]
    MissingCurrentEpoch,
    #[error("group ciphertext names an unavailable epoch")]
    UnknownEpoch(GroupSecretId),
    #[error("group encryption engine: {0}")]
    Engine(String),
    #[error("encode group encryption state: {0}")]
    Encode(String),
    #[error("decode group encryption state: {0}")]
    Decode(String),
    #[error("unsupported group encryption state version {0}")]
    UnsupportedVersion(u16),
    #[error("unsupported group epoch-order version {0}")]
    UnsupportedEpochOrderVersion(u16),
    #[error("group epoch order does not match the retained secrets")]
    InvalidEpochOrder,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durable_epochs_reopen_and_removed_members_miss_the_rotated_key() {
        let rng = Rng::default();
        let mut alice = DataKeyring::new();
        let first = alice.rotate(&rng).unwrap();
        let mut bob = DataKeyring::new();
        bob.install(first);

        let old = alice.seal(b"history", &rng).unwrap();
        assert_eq!(bob.open(&old).unwrap(), b"history");

        let next = alice.rotate(&rng).unwrap();
        let new = alice.seal(b"after removal", &rng).unwrap();
        assert_eq!(new.epoch, next.id());
        assert!(matches!(
            bob.open(&new),
            Err(GroupCryptoError::UnknownEpoch(_))
        ));
        assert_eq!(bob.open(&old).unwrap(), b"history");

        let bytes = alice.to_bytes().unwrap();
        let reopened = DataKeyring::from_bytes(&bytes).unwrap();
        assert_eq!(reopened.epoch_count(), 2);
        assert_eq!(reopened.epochs_oldest_first(), alice.epochs_oldest_first());
        assert_eq!(reopened.open(&old).unwrap(), b"history");
        assert_eq!(reopened.open(&new).unwrap(), b"after removal");
    }

    #[test]
    fn an_older_secret_arriving_last_takes_its_place_in_the_order() {
        let rng = Rng::default();
        let mut alice = DataKeyring::new();
        let first = alice.rotate(&rng).unwrap();
        let second = alice.rotate(&rng).unwrap();
        let third = alice.rotate(&rng).unwrap();
        let order = [first.id(), second.id(), third.id()];

        for arrival in [
            [&first, &third, &second],
            [&third, &first, &second],
            [&third, &second, &first],
        ] {
            let mut ring = DataKeyring::new();
            for secret in arrival {
                ring.install(secret.clone());
            }
            assert_eq!(ring.epochs_oldest_first(), Some(order.as_slice()));
            let reopened = DataKeyring::from_bytes(&ring.to_bytes().unwrap()).unwrap();
            assert_eq!(reopened.current_epoch(), Some(third.id()));
        }
    }

    #[test]
    fn a_legacy_keyring_stays_decryptable_but_cannot_invent_epoch_order() {
        #[derive(Serialize)]
        struct LegacyKeyring<'a> {
            version: u16,
            secrets: &'a SecretBundleState,
        }

        let rng = Rng::default();
        let mut current = DataKeyring::new();
        current.rotate(&rng).unwrap();
        current.rotate(&rng).unwrap();
        let sealed = current.seal(b"legacy history", &rng).unwrap();
        let bytes = encode_cbor(&LegacyKeyring {
            version: DataKeyring::VERSION,
            secrets: &current.secrets,
        })
        .unwrap();

        let legacy = DataKeyring::from_bytes(&bytes).unwrap();
        assert_eq!(legacy.open(&sealed).unwrap(), b"legacy history");
        assert_eq!(legacy.epoch_count(), 2);
        assert!(legacy.epochs_oldest_first().is_none());

        let revision = proofs::Digest::blake3(b"authority");
        let proposal = crate::propose_epoch_pruning(
            GroupEncryptionProfile::durable_data(1),
            &legacy,
            &crate::EpochRetentionFacts {
                checkpoint: Some(crate::EpochCheckpointBasis {
                    checkpoint: proofs::Digest::blake3(b"checkpoint"),
                    authority_revision: revision.clone(),
                    current_authority_revision: revision,
                    author_continuation_ready: true,
                }),
                holds: Vec::new(),
            },
        );
        assert_eq!(
            proposal.blockers,
            vec![crate::EpochProposalBlocker::IncompleteEpochOrder]
        );
        assert!(proposal.forget.is_empty());
        assert_eq!(proposal.retain.len(), 2);
    }

    #[test]
    fn authorized_forgetting_updates_the_persisted_order() {
        let rng = Rng::default();
        let mut ring = DataKeyring::new();
        let first = ring.rotate(&rng).unwrap().id();
        let second = ring.rotate(&rng).unwrap().id();
        let third = ring.rotate(&rng).unwrap().id();

        assert!(ring.forget_authorized(&second));
        assert_eq!(ring.epochs_oldest_first(), Some([first, third].as_slice()));

        let reopened = DataKeyring::from_bytes(&ring.to_bytes().unwrap()).unwrap();
        assert_eq!(
            reopened.epochs_oldest_first(),
            Some([first, third].as_slice())
        );
    }

    #[test]
    fn a_profile_makes_history_semantics_explicit() {
        assert_eq!(
            GroupEncryptionProfile::durable_data(3),
            GroupEncryptionProfile {
                mode: GroupEncryptionMode::Data,
                retained_data_epochs: 3,
                retained_data_secs: None,
            }
        );
    }

    #[test]
    fn an_epoch_leaves_by_count_or_by_age_whichever_comes_first() {
        let rng = Rng::default();
        let mut ring = DataKeyring::new();
        let secrets: Vec<_> = (0..4).map(|_| ring.rotate(&rng).unwrap()).collect();
        let ids: Vec<_> = secrets.iter().map(GroupSecret::id).collect();
        let held = |profile, now| {
            let mut ring = DataKeyring::from_bytes(&ring.to_bytes().unwrap()).unwrap();
            let forgotten = ring.forget_outside_window(profile, now);
            assert_eq!(ring.current_epoch(), Some(ids[3]));
            forgotten
        };
        let profile = GroupEncryptionProfile::durable_data(3).forgetting_after(100);
        let superseded = |index: usize| secrets[index + 1].timestamp();

        assert_eq!(held(profile, superseded(0)), ids[..1]);
        assert_eq!(held(profile, superseded(1) + 100), ids[..1]);
        assert_eq!(held(profile, superseded(1) + 101), ids[..2]);
        assert_eq!(held(profile, u64::MAX), ids[..3]);
        let by_count = GroupEncryptionProfile::durable_data(3);
        assert_eq!(held(by_count, u64::MAX), ids[..1]);
        assert_eq!(held(profile, 0), ids[..1]);
    }

    #[test]
    fn the_default_durable_profile_keeps_eight_epochs_for_ninety_days() {
        let profile = GroupEncryptionProfile::bounded_durable();
        assert_eq!(profile.retained_data_epochs, 8);
        assert_eq!(profile.retained_data_secs, Some(90 * 86_400));
    }

    #[test]
    fn a_profile_stored_before_the_age_limit_still_decodes() {
        #[derive(Serialize)]
        struct Before {
            mode: GroupEncryptionMode,
            retained_data_epochs: usize,
        }
        let bytes = encode_cbor(&Before {
            mode: GroupEncryptionMode::Data,
            retained_data_epochs: 8,
        })
        .unwrap();
        assert_eq!(
            decode_cbor::<GroupEncryptionProfile, _>(bytes.as_slice()).unwrap(),
            GroupEncryptionProfile::durable_data(8)
        );
    }

    #[test]
    fn the_retired_message_mode_decodes_to_an_error_not_another_mode() {
        let data = encode_cbor(&GroupEncryptionMode::Data).unwrap();
        assert_eq!(
            decode_cbor::<GroupEncryptionMode, _>(data.as_slice()).unwrap(),
            GroupEncryptionMode::Data
        );
        let retired = encode_cbor(&"Message").unwrap();
        let error = decode_cbor::<GroupEncryptionMode, _>(retired.as_slice())
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("retired group encryption mode Message"),
            "{error}"
        );
    }
}
