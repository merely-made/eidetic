use std::collections::{BTreeSet, HashMap, HashSet};

use insigne::delegation::{
    CapabilityScope, DelegationCertificate, DelegationId, DelegationParent,
    SignedDelegationCertificate,
};

use insigne::CheckFault;

use crate::Subject;
use crate::cap::Cap;
use crate::grant::{AuthorityProvider, Mode};

pub const DENIZEN_DOMAIN: &str = "mere.denizen";

const POWER_PATH: &str = "power";
const SCOPE_PATH: &str = "scope";
const FACET_PATH: &str = "facet";

fn encode_segment(segment: &str) -> String {
    segment.replace('%', "%25").replace('/', "%2F")
}

pub fn cap_path(cap: &Cap) -> String {
    match cap {
        Cap::Power(name) => format!("{POWER_PATH}/{}", encode_segment(name)),
        Cap::Scope(path) => {
            let path = path.to_string();
            if path.is_empty() {
                SCOPE_PATH.to_string()
            } else {
                format!("{SCOPE_PATH}/{path}")
            }
        }
        Cap::Facet(namespace) => {
            if namespace.segments().is_empty() {
                FACET_PATH.to_string()
            } else {
                let path = namespace
                    .segments()
                    .iter()
                    .map(|segment| encode_segment(segment))
                    .collect::<Vec<_>>()
                    .join("/");
                format!("{FACET_PATH}/{path}")
            }
        }
    }
}

/// The action a new certificate names for `mode`, spelled as a UCAN command.
pub fn mode_action(mode: Mode) -> &'static str {
    match mode {
        Mode::Read => "/denizen/read",
        Mode::Write => "/denizen/write",
        Mode::Delegate => "/denizen/delegate",
    }
}

/// The name certificates carried before each held one action. Stored ones still
/// use it, so it is honoured but never issued.
fn earlier_action(mode: Mode) -> &'static str {
    match mode {
        Mode::Read => "read",
        Mode::Write => "write",
        Mode::Delegate => "delegate",
    }
}

/// A scope for the one action `mode` names. It does not include the modes below it.
pub fn scope_for(cap: &Cap, mode: Mode, resource: Vec<u8>) -> CapabilityScope {
    CapabilityScope {
        domain: DENIZEN_DOMAIN.to_string(),
        resource,
        path_prefix: cap_path(cap),
        actions: BTreeSet::from([mode_action(mode).to_string()]),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChainError {
    BadSignature(DelegationId, CheckFault),
    WrongDomain(DelegationId),
    WrongResource(DelegationId),
    MissingParent(DelegationId),
    NotAttenuating(DelegationId),
    WrongRoot(DelegationId),
    Revoked(DelegationId),
    Cycle(DelegationId),
}

#[derive(Clone, Debug, Default)]
pub struct DelegationTable {
    root: [u8; 32],
    now_ms: u64,
    certificates: HashMap<DelegationId, SignedDelegationCertificate>,
    revoked: HashSet<DelegationId>,
}

impl DelegationTable {
    pub fn new(root: [u8; 32]) -> Self {
        Self {
            root,
            now_ms: 0,
            certificates: HashMap::new(),
            revoked: HashSet::new(),
        }
    }

    pub fn root(&self) -> [u8; 32] {
        self.root
    }

    pub fn set_now(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
    }

    pub fn now(&self) -> u64 {
        self.now_ms
    }

    /// `resource` is the one the host expects, never one read from the certificate.
    pub fn adopt(
        &mut self,
        signed: SignedDelegationCertificate,
        resource: &[u8],
    ) -> Result<DelegationId, ChainError> {
        let id = signed.certificate.id();
        if signed.certificate.scope.domain != DENIZEN_DOMAIN {
            return Err(ChainError::WrongDomain(id));
        }
        if signed.certificate.scope.resource != resource {
            return Err(ChainError::WrongResource(id));
        }
        self.certificates.insert(id, signed);
        Ok(id)
    }

    pub fn certificates(&self) -> impl Iterator<Item = &SignedDelegationCertificate> {
        self.certificates.values()
    }

    pub fn get(&self, id: &DelegationId) -> Option<&SignedDelegationCertificate> {
        self.certificates.get(id)
    }

    pub fn revoke(&mut self, id: DelegationId) -> bool {
        self.revoked.insert(id)
    }

    pub fn is_revoked(&self, id: &DelegationId) -> bool {
        self.revoked.contains(id)
    }

    pub fn revoke_root_grants(&mut self, subject: Subject) -> usize {
        let ids: Vec<DelegationId> = self
            .certificates
            .values()
            .filter(|signed| {
                signed.certificate.subject == subject.0
                    && matches!(signed.certificate.parent, DelegationParent::Root(_))
            })
            .map(|signed| signed.certificate.id())
            .collect();
        let mut revoked = 0;
        for id in ids {
            if self.revoke(id) {
                revoked += 1;
            }
        }
        revoked
    }

    pub fn verify_chain(&self, signed: &SignedDelegationCertificate) -> Result<(), ChainError> {
        let mut seen = HashSet::new();
        self.verify_inner(signed, &mut seen)
    }

    fn verify_inner(
        &self,
        signed: &SignedDelegationCertificate,
        seen: &mut HashSet<DelegationId>,
    ) -> Result<(), ChainError> {
        let id = signed.certificate.id();
        if !seen.insert(id) {
            return Err(ChainError::Cycle(id));
        }
        if signed.certificate.scope.domain != DENIZEN_DOMAIN {
            return Err(ChainError::WrongDomain(id));
        }
        if self.revoked.contains(&id) {
            return Err(ChainError::Revoked(id));
        }
        signed
            .check()
            .map_err(|fault| ChainError::BadSignature(id, fault))?;
        match signed.certificate.parent {
            DelegationParent::Root(root) => {
                if root == self.root && signed.certificate.issuer == root {
                    Ok(())
                } else {
                    Err(ChainError::WrongRoot(id))
                }
            }
            DelegationParent::Certificate(parent_id) => {
                let parent = self
                    .certificates
                    .get(&parent_id)
                    .ok_or(ChainError::MissingParent(parent_id))?;
                if !signed.certificate.attenuates(&parent.certificate) {
                    return Err(ChainError::NotAttenuating(id));
                }
                self.verify_inner(parent, seen)
            }
        }
    }

    fn covers_inner(&self, subject: Subject, needed: &Cap, mode: Mode) -> bool {
        let path = cap_path(needed);
        let covers = |certificate: &DelegationCertificate| {
            [mode_action(mode), earlier_action(mode)]
                .iter()
                .any(|action| certificate.covers(&path, action, self.now_ms))
        };
        self.certificates.values().any(|signed| {
            signed.certificate.subject == subject.0
                && covers(&signed.certificate)
                && self.verify_chain(signed).is_ok()
        })
    }
}

impl AuthorityProvider for DelegationTable {
    fn covers(&self, subject: Subject, needed: &Cap, mode: Mode) -> bool {
        self.covers_inner(subject, needed, mode)
    }
}

/// One certificate for each action `mode` grants, so write comes with a separate
/// read. The certificates share `nonce`; their actions give them different ids.
#[allow(clippy::too_many_arguments)]
pub fn root_certificates(
    issuer: [u8; 32],
    subject: Subject,
    cap: &Cap,
    mode: Mode,
    resource: &[u8],
    issued_at_ms: u64,
    expires_at_ms: Option<u64>,
    depth: u16,
    nonce: [u8; 32],
) -> Vec<DelegationCertificate> {
    [Mode::Read, Mode::Write, Mode::Delegate]
        .into_iter()
        .filter(|granted| *granted <= mode)
        .map(|granted| {
            DelegationCertificate::new(
                DelegationParent::Root(issuer),
                issuer,
                subject.0,
                scope_for(cap, granted, resource.to_vec()),
                issued_at_ms,
                issued_at_ms,
                expires_at_ms,
                depth,
                nonce,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;
