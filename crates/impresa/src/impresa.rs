use crate::{
    DEFAULT_MAX_CAUSE_BYTES, DEFAULT_MAX_ENTRIES, DEFAULT_MAX_JSON_BYTES, KindSet, SCHEMA_VERSION,
    bounded_text, identifier,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

pub type SubjectId = String;

pub type ObjectId = String;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    Associate,
    Lapse,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub subject: SubjectId,
    pub object: ObjectId,
    pub kind: String,
    pub canon_revision: u64,
    pub cause: String,
    pub tick: u64,
    pub stance: Stance,
}

impl Record {
    pub fn validate(&self, kinds: &KindSet) -> Result<(), String> {
        self.shape()?;
        if !kinds.contains(&self.kind) {
            return Err(format!("unknown association kind: {}", self.kind));
        }
        Ok(())
    }

    fn shape(&self) -> Result<(), String> {
        identifier(&self.subject)?;
        identifier(&self.object)?;
        identifier(&self.kind)?;
        if self.subject == self.object {
            return Err(format!("{} cannot be associated with itself", self.subject));
        }
        bounded_text(&self.cause, "cause receipt", DEFAULT_MAX_CAUSE_BYTES)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImpresaLimits {
    pub entries: usize,
}
impl Default for ImpresaLimits {
    fn default() -> Self {
        Self {
            entries: DEFAULT_MAX_ENTRIES,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImpresaSpec {
    pub version: u32,
    pub id: String,
    pub entries: Vec<Record>,
    #[serde(default)]
    pub limits: ImpresaLimits,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ImpresaSpec", into = "ImpresaSpec")]
pub struct Impresa {
    spec: Arc<ImpresaSpec>,
    by_subject: Arc<BTreeMap<SubjectId, Vec<usize>>>,
    by_object: Arc<BTreeMap<ObjectId, Vec<usize>>>,
}

impl Impresa {
    pub fn new(spec: ImpresaSpec, kinds: &KindSet) -> Result<Self, String> {
        Self::admit(spec, Some(kinds))
    }

    fn admit(spec: ImpresaSpec, kinds: Option<&KindSet>) -> Result<Self, String> {
        if spec.version != SCHEMA_VERSION {
            return Err("unsupported impresa version".into());
        }
        identifier(&spec.id)?;
        if spec.entries.len() > spec.limits.entries {
            return Err("impresa exceeds entry limit".into());
        }
        let mut by_subject: BTreeMap<SubjectId, Vec<usize>> = BTreeMap::new();
        let mut by_object: BTreeMap<ObjectId, Vec<usize>> = BTreeMap::new();
        let mut previous = 0u64;
        for (index, record) in spec.entries.iter().enumerate() {
            match kinds {
                Some(kinds) => record.validate(kinds)?,
                None => record.shape()?,
            }
            if record.tick < previous {
                return Err(format!(
                    "record ticks must not decrease: {} after {}",
                    record.tick, previous
                ));
            }
            previous = record.tick;
            by_subject
                .entry(record.subject.clone())
                .or_default()
                .push(index);
            by_object
                .entry(record.object.clone())
                .or_default()
                .push(index);
        }
        Ok(Self {
            spec: Arc::new(spec),
            by_subject: Arc::new(by_subject),
            by_object: Arc::new(by_object),
        })
    }

    pub fn spec(&self) -> &ImpresaSpec {
        &self.spec
    }
    pub fn len(&self) -> usize {
        self.spec.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.spec.entries.is_empty()
    }

    pub fn stance(&self, subject: &str, object: &str, kind: &str) -> Option<Stance> {
        self.history(subject, object, kind).last().map(|r| r.stance)
    }

    pub fn associations<'a>(&'a self, subject: &str) -> impl Iterator<Item = &'a Record> + use<'a> {
        let entries = &self.spec.entries;
        indices(&self.by_subject, subject)
            .iter()
            .map(move |&i| &entries[i])
    }

    pub fn about<'a>(&'a self, object: &str) -> impl Iterator<Item = &'a Record> + use<'a> {
        let entries = &self.spec.entries;
        indices(&self.by_object, object)
            .iter()
            .map(move |&i| &entries[i])
    }

    pub fn history<'a>(
        &'a self,
        subject: &str,
        object: &str,
        kind: &str,
    ) -> impl Iterator<Item = &'a Record> + use<'a> {
        let (object, kind) = (object.to_owned(), kind.to_owned());
        let entries = &self.spec.entries;
        indices(&self.by_subject, subject)
            .iter()
            .map(move |&i| &entries[i])
            .filter(move |record| record.object == object && record.kind == kind)
    }

    pub fn covers(&self, kinds: &KindSet) -> Result<(), String> {
        for record in &self.spec.entries {
            if !kinds.contains(&record.kind) {
                return Err(format!("unknown association kind: {}", record.kind));
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.to_json_with_limit(DEFAULT_MAX_JSON_BYTES)
    }
    pub fn to_json_with_limit(&self, limit: usize) -> Result<String, String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        if json.len() > limit {
            return Err("impresa JSON exceeds limit".into());
        }
        Ok(json)
    }
    pub fn from_json(json: &str, kinds: &KindSet) -> Result<Self, String> {
        Self::from_json_with_limit(json, kinds, DEFAULT_MAX_JSON_BYTES)
    }
    pub fn from_json_with_limit(json: &str, kinds: &KindSet, limit: usize) -> Result<Self, String> {
        if json.len() > limit {
            return Err("impresa JSON exceeds limit".into());
        }
        let spec = serde_json::from_str(json).map_err(|e| e.to_string())?;
        Self::new(spec, kinds)
    }
}

fn indices<'a>(map: &'a BTreeMap<String, Vec<usize>>, key: &str) -> &'a [usize] {
    map.get(key).map(Vec::as_slice).unwrap_or_default()
}

impl TryFrom<ImpresaSpec> for Impresa {
    type Error = String;
    fn try_from(spec: ImpresaSpec) -> Result<Self, Self::Error> {
        Self::admit(spec, None)
    }
}
impl From<Impresa> for ImpresaSpec {
    fn from(value: Impresa) -> Self {
        Arc::try_unwrap(value.spec).unwrap_or_else(|spec| (*spec).clone())
    }
}

#[cfg(test)]
#[path = "impresa_tests.rs"]
mod tests;
