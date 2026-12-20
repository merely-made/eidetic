use serde::{Deserialize, Serialize};

pub const REL_NS: &str = "urn:chart:rel:";

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RelationClass {
    Semantic(Semantic),
    App { family: String, kind: u16 },
}

impl RelationClass {
    pub fn recognized(rel: Recognized) -> Self {
        RelationClass::Semantic(Semantic::Recognized(rel))
    }

    pub fn open(iri: impl Into<String>) -> Self {
        RelationClass::Semantic(Semantic::Open(iri.into()))
    }

    pub fn app(family: impl Into<String>, kind: u16) -> Self {
        RelationClass::App {
            family: family.into(),
            kind,
        }
    }

    pub fn predicate(&self) -> Option<&str> {
        match self {
            RelationClass::Semantic(Semantic::Recognized(rel)) => Some(rel.iri()),
            RelationClass::Semantic(Semantic::Open(iri)) => Some(iri.as_str()),
            RelationClass::App { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Semantic {
    Recognized(Recognized),
    Open(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Recognized {
    Cites,
    Supports,
    Contradicts,
    Elaborates,
    ExampleOf,
    Summarizes,
    SameEntityAs,
    DependsOn,
}

impl Recognized {
    pub fn iri(self) -> &'static str {
        match self {
            Recognized::Cites => "urn:chart:rel:cites",
            Recognized::Supports => "urn:chart:rel:supports",
            Recognized::Contradicts => "urn:chart:rel:contradicts",
            Recognized::Elaborates => "urn:chart:rel:elaborates",
            Recognized::ExampleOf => "urn:chart:rel:exampleOf",
            Recognized::Summarizes => "urn:chart:rel:summarizes",
            Recognized::SameEntityAs => "urn:chart:rel:sameEntityAs",
            Recognized::DependsOn => "urn:chart:rel:dependsOn",
        }
    }

    pub fn from_iri(iri: &str) -> Option<Self> {
        Some(match iri {
            "urn:chart:rel:cites" => Recognized::Cites,
            "urn:chart:rel:supports" => Recognized::Supports,
            "urn:chart:rel:contradicts" => Recognized::Contradicts,
            "urn:chart:rel:elaborates" => Recognized::Elaborates,
            "urn:chart:rel:exampleOf" => Recognized::ExampleOf,
            "urn:chart:rel:summarizes" => Recognized::Summarizes,
            "urn:chart:rel:sameEntityAs" => Recognized::SameEntityAs,
            "urn:chart:rel:dependsOn" => Recognized::DependsOn,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognized_iri_round_trips() {
        for rel in [
            Recognized::Cites,
            Recognized::Supports,
            Recognized::Contradicts,
            Recognized::Elaborates,
            Recognized::ExampleOf,
            Recognized::Summarizes,
            Recognized::SameEntityAs,
            Recognized::DependsOn,
        ] {
            assert_eq!(Recognized::from_iri(rel.iri()), Some(rel));
            assert!(rel.iri().starts_with(REL_NS));
        }
    }

    #[test]
    fn semantic_ring_projects_app_families_do_not() {
        assert_eq!(
            RelationClass::recognized(Recognized::Cites).predicate(),
            Some("urn:chart:rel:cites")
        );
        assert_eq!(
            RelationClass::open("https://schema.org/citation").predicate(),
            Some("https://schema.org/citation")
        );
        assert_eq!(RelationClass::app("isometry", 3).predicate(), None);
    }
}
