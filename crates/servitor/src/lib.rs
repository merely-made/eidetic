pub mod cap;
pub mod cascade;
pub mod deadband;
pub mod delegation;
pub mod gate;
pub mod grant;
pub mod resident;
pub mod run;
pub mod tick;
pub mod watch;

pub use cap::{Cap, CapError, Capability, FacetNamespace, ScopePath, assert_capability_laws};
pub use cascade::{Cascade, CascadeBudget, CascadeOutcome, CommittedEntry, Round, run_cascade};
pub use deadband::{
    Actuation, ChangeRefusal, Deadband, DeadbandAdmission, DeadbandError, DeadbandRefusal,
    DeadbandTable, IntervalRefusal,
};
pub use delegation::{ChainError, DelegationTable, cap_path, mode_action, mode_actions, scope_for};
pub use gate::{
    BehaviorPetition, GRANT_PREFIX, Gate, GateError, PROJECTION_MEDIA_TYPE, PROJECTION_TAG,
    read_projection,
};
pub use grant::{AuthorityProvider, Grant, GrantTable, Mode};
pub use resident::{
    admit, revalidate, AdmissionError, BodyRevision, Lifecycle, ResidentBinding, ResidentId,
    RunTicket, Trigger,
};
pub use run::{
    Correlation, Effect, EffectKind, ResultKind, RunError, RunEvent, RunHeader, RunId, RunLimits,
    RunPhase, RunReducer, TerminalOutcome, Usage,
};
pub use tick::{Period, TimeWatch, TimeWatchTable};
pub use watch::{Wake, Watch, WatchError, WatchEvent, WatchTable};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Subject(pub [u8; 32]);

impl Subject {
    pub fn new(key: [u8; 32]) -> Self {
        Self(key)
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        if hex.len() != 64 {
            return None;
        }
        let mut key = [0u8; 32];
        for (byte, pair) in key.iter_mut().zip(hex.as_bytes().chunks(2)) {
            let text = std::str::from_utf8(pair).ok()?;
            *byte = u8::from_str_radix(text, 16).ok()?;
        }
        Some(Self(key))
    }

    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for byte in self.0 {
            s.push(char::from_digit((byte >> 4) as u32, 16).unwrap());
            s.push(char::from_digit((byte & 0x0f) as u32, 16).unwrap());
        }
        s
    }

    pub fn to_author(&self) -> periplus::Author {
        let hex = self.to_hex();
        periplus::Author::new(format!("denizen:{}", &hex[..8]))
    }
}

impl std::fmt::Debug for Subject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Subject({}…)", &self.to_hex()[..8])
    }
}
