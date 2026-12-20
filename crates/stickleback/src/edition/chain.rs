use std::collections::BTreeMap;

use p2panda_core::{Body, Hash, Header, SigningKey};

use super::{
    EditionBody, EditionError, EditionExt, EditionId, EditionLimits, EditionOperation,
    check_edition_operation,
};
use crate::causal::{CausalEntry, CausalError, author_head, causal_projection};
use crate::writer::{WriterKey, header_by};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edition {
    pub id: EditionId,
    pub seq_num: u32,
    pub body: EditionBody,
}

#[derive(Clone, Debug)]
pub struct EditionChain {
    key: [u8; 32],
    editions: Vec<Edition>,
    operations: Vec<EditionOperation>,
}

impl EditionChain {
    pub fn key(&self) -> &[u8; 32] {
        &self.key
    }

    pub fn editions(&self) -> &[Edition] {
        &self.editions
    }

    pub fn head(&self) -> &Edition {
        self.editions.last().expect("verified chains are non-empty")
    }

    pub fn get(&self, id: &EditionId) -> Option<&Edition> {
        self.editions.iter().find(|edition| edition.id == *id)
    }

    pub fn fork_source(&self) -> Option<EditionId> {
        self.editions.first().and_then(|e| e.body.fork_of)
    }

    pub fn resolve_fork<'a>(&self, source: &'a Self) -> Result<&'a Edition, EditionError> {
        let id = self.fork_source().ok_or(EditionError::NotAFork)?;
        source.get(&id).ok_or(EditionError::ForkSourceMissing)
    }

    pub fn operations(&self) -> &[EditionOperation] {
        &self.operations
    }
}

pub fn verify_edition_chain(
    key: &[u8; 32],
    operations: &[EditionOperation],
    limits: EditionLimits,
) -> Result<EditionChain, EditionError> {
    let mut unique = BTreeMap::new();
    for operation in operations {
        let body = check_edition_operation(operation, Some(key), limits)?;
        if unique.len() >= limits.max_editions {
            return Err(EditionError::Evidence("too many editions".into()));
        }
        unique.insert(operation.hash, (operation, body));
    }
    if unique.is_empty() {
        return Err(EditionError::Empty);
    }
    let entries: Vec<CausalEntry<u64>> = unique
        .values()
        .map(|(operation, _)| CausalEntry::from_operation(*operation, 0, Vec::new()))
        .collect();
    causal_projection(&entries).map_err(|error| match error {
        CausalError::ForkedSequence { seq_num } => EditionError::Equivocation { seq_num },
        other => EditionError::Invalid(other.to_string()),
    })?;
    let mut ordered: Vec<_> = unique.into_values().collect();
    ordered.sort_by_key(|(operation, _)| operation.header.seq_num);
    let mut previous: Option<Hash> = None;
    let mut editions = Vec::with_capacity(ordered.len());
    for (index, (operation, body)) in ordered.iter().enumerate() {
        let seq_num = operation.header.seq_num;
        if usize::try_from(seq_num).ok() != Some(index) || operation.header.backlink != previous {
            return Err(EditionError::Discontinuous { seq_num });
        }
        previous = Some(operation.hash);
        editions.push(Edition {
            id: EditionId(*operation.hash.as_bytes()),
            seq_num,
            body: body.clone(),
        });
    }
    Ok(EditionChain {
        key: *key,
        editions,
        operations: ordered.into_iter().map(|(op, _)| op.clone()).collect(),
    })
}

pub struct EditionWriter {
    key: LogKey,
    next: u32,
    backlink: Option<Hash>,
    limits: EditionLimits,
}

enum LogKey {
    InProcess(SigningKey),
    Elsewhere(Box<dyn WriterKey>),
}

impl LogKey {
    fn public(&self) -> [u8; 32] {
        match self {
            Self::InProcess(key) => *key.verifying_key().as_bytes(),
            Self::Elsewhere(key) => key.public_key(),
        }
    }
}

impl EditionWriter {
    pub fn new(key: SigningKey) -> Self {
        Self::starting(LogKey::InProcess(key))
    }

    pub fn elsewhere(key: Box<dyn WriterKey>) -> Self {
        Self::starting(LogKey::Elsewhere(key))
    }

    fn starting(key: LogKey) -> Self {
        Self {
            key,
            next: 0,
            backlink: None,
            limits: EditionLimits::default(),
        }
    }

    pub fn resume(key: SigningKey, chain: &EditionChain) -> Result<Self, EditionError> {
        Self::resuming(LogKey::InProcess(key), chain)
    }

    pub fn resume_elsewhere(
        key: Box<dyn WriterKey>,
        chain: &EditionChain,
    ) -> Result<Self, EditionError> {
        Self::resuming(LogKey::Elsewhere(key), chain)
    }

    fn resuming(key: LogKey, chain: &EditionChain) -> Result<Self, EditionError> {
        let public = key.public();
        if public != chain.key {
            return Err(EditionError::WrongAuthor);
        }
        let entries: Vec<_> = chain
            .operations
            .iter()
            .map(|op| CausalEntry::from_operation(op, 0u64, Vec::new()))
            .collect();
        let (next, backlink) =
            author_head(&entries, public, &0u64).map_err(|_| EditionError::SequenceExhausted)?;
        Ok(Self {
            key,
            next,
            backlink: backlink.map(Hash::from_bytes),
            limits: EditionLimits::default(),
        })
    }

    pub fn public_key(&self) -> [u8; 32] {
        self.key.public()
    }

    pub fn append(&mut self, body: &EditionBody) -> Result<EditionOperation, EditionError> {
        let bytes = body.encode(self.limits)?;
        let payload = Body::from_bytes(&bytes);
        let builder = Header::builder()
            .body(payload.as_bytes())
            .seq_num(self.next)
            .backlink(self.backlink);
        let header = match &self.key {
            LogKey::InProcess(key) => builder.build(key, EditionExt::default()),
            LogKey::Elsewhere(key) => header_by(key.as_ref(), builder, EditionExt::default())
                .map_err(|refusal| EditionError::Refused(refusal.to_string()))?,
        };
        let operation = EditionOperation {
            hash: header.hash(),
            header,
            body: Some(payload),
        };
        check_edition_operation(&operation, None, self.limits)?;
        self.next = self
            .next
            .checked_add(1)
            .ok_or(EditionError::SequenceExhausted)?;
        self.backlink = Some(operation.hash);
        Ok(operation)
    }
}
