use periplus::{Author, CommitError, Committed, Container, EditSpec, GraphLog, Relation};

use crate::Subject;
use crate::cap::{Cap, ScopePath};
use crate::deadband::{Actuation, DeadbandRefusal, DeadbandTable};
use crate::grant::{AuthorityProvider, Grant, Mode};

pub const GRANT_PREFIX: &str = "grant:";

pub const PROJECTION_TAG: &str = "grant-projection";

pub const PROJECTION_MEDIA_TYPE: &str = "application/vnd.mere.grant+json";

const CAP_TAG: &str = "cap:";
const MODE_TAG: &str = "mode:";
const SUBJECT_TAG: &str = "subject:";
const EXPIRES_TAG: &str = "expires:";
const EXPIRES_NEVER: &str = "never";

fn mode_wire(mode: Mode) -> &'static str {
    match mode {
        Mode::Read => "read",
        Mode::Write => "write",
        Mode::Delegate => "delegate",
    }
}

fn mode_from_wire(raw: &str) -> Option<Mode> {
    match raw {
        "read" => Some(Mode::Read),
        "write" => Some(Mode::Write),
        "delegate" => Some(Mode::Delegate),
        _ => None,
    }
}

fn tag_value<'a>(node: &'a Container, prefix: &str) -> Option<&'a str> {
    node.tags.iter().find_map(|t| t.strip_prefix(prefix))
}

fn grant_tags(grant: &Grant) -> Vec<String> {
    vec![
        format!("{CAP_TAG}{}", grant.cap.to_wire()),
        format!("{MODE_TAG}{}", mode_wire(grant.mode)),
        format!("{SUBJECT_TAG}{}", grant.subject.to_hex()),
        format!(
            "{EXPIRES_TAG}{}",
            match grant.expires_at_ms {
                Some(at) => at.to_string(),
                None => EXPIRES_NEVER.to_string(),
            }
        ),
    ]
}

fn read_grant(node: &Container) -> Option<Grant> {
    let cap = Cap::parse(tag_value(node, CAP_TAG)?).ok()?;
    let mode = mode_from_wire(tag_value(node, MODE_TAG)?)?;
    let subject = Subject::from_hex(tag_value(node, SUBJECT_TAG)?)?;
    let grant = Grant::new(subject, cap, mode);
    Some(match tag_value(node, EXPIRES_TAG) {
        None | Some(EXPIRES_NEVER) => grant,
        Some(raw) => grant.expiring_at(raw.parse().ok()?),
    })
}

pub fn read_projection(node: &Container) -> Option<Grant> {
    if !node.tags.iter().any(|t| t == PROJECTION_TAG) {
        return None;
    }
    read_grant(node)
}

#[derive(Clone, Debug, PartialEq)]
pub enum GateError {
    Deadband(DeadbandRefusal),
    Unauthorized {
        path: String,
    },
    OutOfScope {
        node: String,
        path: String,
    },
    UnauthorizedFacet {
        facet: String,
    },
    TouchesProjection {
        node: String,
    },
    Commit(CommitError<String>),
}

fn touched_nodes<'a>(
    nested: &'a GraphLog<Container, Relation>,
    spec: &'a EditSpec<Container, Relation>,
) -> Vec<&'a str> {
    match spec {
        EditSpec::InsertNode(node) => vec![node.id.as_str()],
        EditSpec::RemoveNode(id) => vec![id.as_str()],
        EditSpec::Connect { from, to, .. } | EditSpec::Assert { from, to, .. } => {
            vec![from.as_str(), to.as_str()]
        }
        EditSpec::Disconnect(id)
        | EditSpec::ConfirmAssertion { id, .. }
        | EditSpec::WithdrawAssertion { id, .. } => nested
            .assertion(*id)
            .map(|record| vec![record.from.as_str(), record.to.as_str()])
            .unwrap_or_default(),
        EditSpec::Derive { node, .. } => vec![node.as_str()],
        EditSpec::SetFacet { node, .. } | EditSpec::RemoveFacet { node, .. } => {
            vec![node.as_str()]
        }
    }
}

fn touched_facet(spec: &EditSpec<Container, Relation>) -> Option<&str> {
    match spec {
        EditSpec::SetFacet { facet, .. } | EditSpec::RemoveFacet { facet, .. } => {
            Some(facet.as_str())
        }
        _ => None,
    }
}

pub struct BehaviorPetition<'a> {
    pub claimed: &'a ScopePath,
    pub expected: u64,
    pub actuation: Actuation,
    pub specs: Vec<EditSpec<Container, Relation>>,
}

impl<'a> BehaviorPetition<'a> {
    pub fn new(
        claimed: &'a ScopePath,
        expected: u64,
        actuation: Actuation,
        specs: Vec<EditSpec<Container, Relation>>,
    ) -> Self {
        Self {
            claimed,
            expected,
            actuation,
            specs,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Gate {
    author: Author,
}

impl Default for Gate {
    fn default() -> Self {
        Self::new()
    }
}

impl Gate {
    pub fn new() -> Self {
        Self {
            author: Author::new("gate"),
        }
    }

    pub fn with_author(author: Author) -> Self {
        Self { author }
    }

    pub fn projection_id(cap: &Cap) -> String {
        format!("{GRANT_PREFIX}{}", cap.to_wire())
    }

    fn commit_projection(
        &self,
        nested: &mut GraphLog<Container, Relation>,
        mut node: Container,
    ) -> Result<Committed, GateError> {
        node.media_type = Some(PROJECTION_MEDIA_TYPE.to_string());
        let expected = nested.revision();
        nested
            .commit_batch(
                self.author.clone(),
                expected,
                vec![EditSpec::InsertNode(node)],
            )
            .map_err(GateError::Commit)
    }

    pub fn project_grant(
        &self,
        nested: &mut GraphLog<Container, Relation>,
        grant: &Grant,
    ) -> Result<Committed, GateError> {
        let mut node = Container::new(Self::projection_id(&grant.cap)).with_tag(PROJECTION_TAG);
        for tag in grant_tags(grant) {
            node = node.with_tag(tag);
        }
        node = node.with_title(format!(
            "{:?} {} {}",
            grant.mode,
            grant.cap,
            grant.subject.to_hex()
        ));
        self.commit_projection(nested, node)
    }

    pub fn petition(
        &self,
        provider: &impl AuthorityProvider,
        nested: &mut GraphLog<Container, Relation>,
        subject: Subject,
        claimed: &ScopePath,
        expected: u64,
        specs: Vec<EditSpec<Container, Relation>>,
    ) -> Result<Committed, GateError> {
        self.validate_petition(provider, nested, subject, claimed, &specs)?;
        nested
            .commit_batch(subject.to_author(), expected, specs)
            .map_err(GateError::Commit)
    }

    pub fn petition_behavior(
        &self,
        provider: &impl AuthorityProvider,
        deadbands: &mut DeadbandTable,
        nested: &mut GraphLog<Container, Relation>,
        subject: Subject,
        petition: BehaviorPetition<'_>,
    ) -> Result<Committed, GateError> {
        self.validate_petition(provider, nested, subject, petition.claimed, &petition.specs)?;
        let admission = deadbands
            .check(subject, petition.actuation)
            .map_err(GateError::Deadband)?;
        let committed = nested
            .commit_batch(subject.to_author(), petition.expected, petition.specs)
            .map_err(GateError::Commit)?;
        deadbands.record(admission);
        Ok(committed)
    }

    fn validate_petition(
        &self,
        provider: &impl AuthorityProvider,
        nested: &GraphLog<Container, Relation>,
        subject: Subject,
        claimed: &ScopePath,
        specs: &[EditSpec<Container, Relation>],
    ) -> Result<(), GateError> {
        for spec in specs {
            for node in touched_nodes(nested, spec) {
                if node.starts_with(GRANT_PREFIX) {
                    return Err(GateError::TouchesProjection {
                        node: node.to_string(),
                    });
                }
            }
        }
        let claimed_cap = Cap::Scope(claimed.clone());
        if !provider.covers(subject, &claimed_cap, Mode::Write) {
            return Err(GateError::Unauthorized {
                path: claimed.to_string(),
            });
        }
        for spec in specs {
            for node in touched_nodes(nested, spec) {
                let inside = ScopePath::parse(node)
                    .is_ok_and(|node_scope| claimed.covers_scope(&node_scope));
                if !inside {
                    return Err(GateError::OutOfScope {
                        node: node.to_string(),
                        path: claimed.to_string(),
                    });
                }
            }
        }
        for spec in specs {
            let Some(facet) = touched_facet(spec) else {
                continue;
            };
            let covered = Cap::facet(facet)
                .is_ok_and(|needed| provider.covers(subject, &needed, Mode::Write));
            if !covered {
                return Err(GateError::UnauthorizedFacet {
                    facet: facet.to_string(),
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
