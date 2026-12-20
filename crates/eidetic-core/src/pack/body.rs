use std::collections::{BTreeMap, BTreeSet};

use cbor_core::Value;
use serde::{Deserialize, Serialize};

use super::canonical::{CanonicalError, sort_set};
use super::header::BodyValue;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TermKind {
    Predicate,
    Class,
    Family,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Term {
    pub iri: String,
    pub kind: TermKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handler: Option<String>,
    pub axes: BTreeMap<String, Vec<String>>,
    pub labels: BTreeMap<String, String>,
    #[serde(
        default,
        rename = "inverse-labels",
        skip_serializing_if = "Option::is_none"
    )]
    pub inverse_labels: Option<BTreeMap<String, String>>,
    #[serde(
        default,
        rename = "short-labels",
        skip_serializing_if = "Option::is_none"
    )]
    pub short_labels: Option<BTreeMap<String, String>>,
}

pub const OWL_EQUIVALENT_PROPERTY: &str = "http://www.w3.org/2002/07/owl#equivalentProperty";
pub const RDFS_SUB_PROPERTY_OF: &str = "http://www.w3.org/2000/01/rdf-schema#subPropertyOf";
pub const SCHEMA_PREDICATES: [&str; 2] = [OWL_EQUIVALENT_PROPERTY, RDFS_SUB_PROPERTY_OF];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Triple {
    pub subject: String,
    pub predicate: String,
    pub object: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabelDefaults {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<BTreeMap<String, String>>,
    #[serde(
        default,
        rename = "inverse-labels",
        skip_serializing_if = "Option::is_none"
    )]
    pub inverse_labels: Option<BTreeMap<String, String>>,
    #[serde(
        default,
        rename = "short-labels",
        skip_serializing_if = "Option::is_none"
    )]
    pub short_labels: Option<BTreeMap<String, String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VocabularyBody {
    pub terms: Vec<Term>,
    pub defaults: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub triples: Option<Vec<Triple>>,
    #[serde(
        default,
        rename = "label-defaults",
        skip_serializing_if = "Option::is_none"
    )]
    pub label_defaults: Option<LabelDefaults>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub pack: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settlement {
    pub term: String,
    pub pack: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entail {
    pub rdfs: bool,
    #[serde(rename = "owl2-rl")]
    pub owl2_rl: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Presentation {
    pub term: String,
    pub class: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LensBody {
    pub select: Vec<Selection>,
    pub settle: Vec<Settlement>,
    pub rules: Vec<String>,
    pub shapes: Vec<String>,
    pub entail: Entail,
    pub present: Vec<Presentation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BodyError {
    Shape(String),
    Set(CanonicalError),
    Iri { field: &'static str, value: String },
    Version(String),
    DuplicateTerm(String),
    DuplicateSelection(String),
    EmptyChain { term: String, axis: String },
    LanguageTag(String),
    EmptyLabels { term: String, field: &'static str },
    EmptyTriples,
    EmptyLabelDefaults,
    TriplePredicate(String),
}

impl std::fmt::Display for BodyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Shape(why) => write!(f, "not a body of this kind: {why}"),
            Self::Set(e) => write!(f, "{e}"),
            Self::Iri { field, value } => write!(f, "{field} {value:?} is not an absolute IRI"),
            Self::Version(v) => write!(f, "selection version {v:?} is not SemVer 2.0.0"),
            Self::DuplicateTerm(iri) => write!(f, "two rows declare {iri}"),
            Self::DuplicateSelection(iri) => write!(f, "the lens selects {iri} twice"),
            Self::EmptyChain { term, axis } => write!(f, "{term} has an empty chain for {axis}"),
            Self::LanguageTag(tag) => write!(f, "{tag:?} is not a language tag"),
            Self::EmptyLabels { term, field } => write!(f, "{term} has an empty {field} map"),
            Self::EmptyTriples => f.write_str("an empty triples set"),
            Self::EmptyLabelDefaults => f.write_str("label-defaults with no label map"),
            Self::TriplePredicate(p) => {
                write!(f, "{p} is not a schema predicate a triple may state")
            }
        }
    }
}

impl std::error::Error for BodyError {}

impl From<CanonicalError> for BodyError {
    fn from(e: CanonicalError) -> Self {
        Self::Set(e)
    }
}

pub trait TypedBody: Serialize + for<'de> Deserialize<'de> + Clone + PartialEq {
    fn normalize(&mut self) -> Result<(), BodyError>;

    fn validate(&self) -> Result<(), BodyError>;

    fn from_value(value: &BodyValue, strict: bool) -> Result<Self, BodyError> {
        let tree = Value::serialized(value).map_err(|e| BodyError::Shape(e.to_string()))?;
        let body: Self = tree
            .deserialized()
            .map_err(|e| BodyError::Shape(e.to_string()))?;
        body.validate()?;
        if strict {
            let mut sorted = body.clone();
            sorted.normalize()?;
            if sorted != body {
                return Err(BodyError::Set(CanonicalError::NotCanonical));
            }
        }
        Ok(body)
    }

    fn to_value(&self) -> Result<BodyValue, BodyError> {
        let mut body = self.clone();
        body.normalize()?;
        body.validate()?;
        let tree = Value::serialized(&body).map_err(|e| BodyError::Shape(e.to_string()))?;
        tree.deserialized()
            .map_err(|e| BodyError::Shape(e.to_string()))
    }
}

impl TypedBody for VocabularyBody {
    fn normalize(&mut self) -> Result<(), BodyError> {
        if let Some(triples) = &mut self.triples {
            sort_set(triples)?;
        }
        Ok(sort_set(&mut self.terms)?)
    }

    fn validate(&self) -> Result<(), BodyError> {
        let mut seen = BTreeSet::new();
        for term in &self.terms {
            iri("terms.iri", &term.iri)?;
            if !seen.insert(term.iri.as_str()) {
                return Err(BodyError::DuplicateTerm(term.iri.clone()));
            }
            opt_iri("terms.family", term.family.as_deref())?;
            opt_iri("terms.handler", term.handler.as_deref())?;
            for (axis, chain) in &term.axes {
                iri("terms.axes", axis)?;
                if chain.is_empty() {
                    return Err(BodyError::EmptyChain {
                        term: term.iri.clone(),
                        axis: axis.clone(),
                    });
                }
                chain.iter().try_for_each(|v| iri("terms.axes.value", v))?;
            }
            term.labels.keys().try_for_each(|t| language_tag(t))?;
            for (field, map) in [
                ("inverse-labels", &term.inverse_labels),
                ("short-labels", &term.short_labels),
            ] {
                if let Some(map) = map {
                    if map.is_empty() {
                        return Err(BodyError::EmptyLabels {
                            term: term.iri.clone(),
                            field,
                        });
                    }
                    map.keys().try_for_each(|t| language_tag(t))?;
                }
            }
        }
        for (axis, value) in &self.defaults {
            iri("defaults", axis)?;
            iri("defaults.value", value)?;
        }
        if let Some(d) = &self.label_defaults {
            let maps = [
                ("labels", &d.labels),
                ("inverse-labels", &d.inverse_labels),
                ("short-labels", &d.short_labels),
            ];
            if maps.iter().all(|(_, map)| map.is_none()) {
                return Err(BodyError::EmptyLabelDefaults);
            }
            for (field, map) in maps {
                if let Some(map) = map {
                    if map.is_empty() {
                        return Err(BodyError::EmptyLabels {
                            term: "label-defaults".into(),
                            field,
                        });
                    }
                    map.keys().try_for_each(|t| language_tag(t))?;
                }
            }
        }
        if let Some(triples) = &self.triples {
            if triples.is_empty() {
                return Err(BodyError::EmptyTriples);
            }
            for t in triples {
                iri("triples.subject", &t.subject)?;
                iri("triples.object", &t.object)?;
                if !SCHEMA_PREDICATES.contains(&t.predicate.as_str()) {
                    return Err(BodyError::TriplePredicate(t.predicate.clone()));
                }
            }
        }
        Ok(())
    }
}

impl TypedBody for LensBody {
    fn normalize(&mut self) -> Result<(), BodyError> {
        sort_set(&mut self.settle)?;
        sort_set(&mut self.rules)?;
        sort_set(&mut self.shapes)?;
        Ok(sort_set(&mut self.present)?)
    }

    fn validate(&self) -> Result<(), BodyError> {
        let mut seen = BTreeSet::new();
        for s in &self.select {
            iri("select.pack", &s.pack)?;
            semver::Version::parse(&s.version)
                .map_err(|_| BodyError::Version(s.version.clone()))?;
            if !seen.insert(s.pack.as_str()) {
                return Err(BodyError::DuplicateSelection(s.pack.clone()));
            }
        }
        for s in &self.settle {
            iri("settle.term", &s.term)?;
            iri("settle.pack", &s.pack)?;
        }
        self.rules.iter().try_for_each(|r| iri("rules", r))?;
        self.shapes.iter().try_for_each(|s| iri("shapes", s))?;
        for p in &self.present {
            iri("present.term", &p.term)?;
            iri("present.class", &p.class)?;
            opt_iri("present.opens", p.opens.as_deref())?;
        }
        Ok(())
    }
}

fn iri(field: &'static str, value: &str) -> Result<(), BodyError> {
    oxiri::Iri::parse(value)
        .map(|_| ())
        .map_err(|_| BodyError::Iri {
            field,
            value: value.to_string(),
        })
}

fn opt_iri(field: &'static str, value: Option<&str>) -> Result<(), BodyError> {
    value.map_or(Ok(()), |v| iri(field, v))
}

fn language_tag(tag: &str) -> Result<(), BodyError> {
    let mut parts = tag.split('-');
    let first_ok = parts
        .next()
        .is_some_and(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphabetic()));
    let rest_ok =
        parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()));
    if first_ok && rest_ok {
        Ok(())
    } else {
        Err(BodyError::LanguageTag(tag.to_string()))
    }
}
