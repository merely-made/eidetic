use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::facet::{FacetError, FacetId, FacetValidator, NodeFacets};

pub const CLASS_FACET: &str = "chartulary.class";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ClassId(pub String);

impl ClassId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentClass {
    pub class_id: ClassId,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub required_facets: BTreeMap<FacetId, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClassError {
    MissingFacet(FacetId),
    InvalidFacet(FacetError),
}

impl ContentClass {
    pub fn new(
        class_id: impl Into<String>,
        required_facets: impl IntoIterator<Item = (FacetId, String)>,
    ) -> Self {
        Self {
            class_id: ClassId::new(class_id),
            label: None,
            required_facets: required_facets.into_iter().collect(),
        }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn admits(
        &self,
        facets: &NodeFacets,
        validator: &impl FacetValidator,
    ) -> Result<(), ClassError> {
        for facet_id in self.required_facets.keys() {
            let value = facets
                .get(facet_id)
                .ok_or_else(|| ClassError::MissingFacet(facet_id.clone()))?;
            validator
                .validate(facet_id, value)
                .map_err(ClassError::InvalidFacet)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassRegistry {
    classes: BTreeMap<ClassId, ContentClass>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClassMembership<'a> {
    Unclassified,
    Known(&'a ContentClass),
    Unknown(ClassId),
}

impl ClassRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, class: ContentClass) -> Option<ContentClass> {
        self.classes.insert(class.class_id.clone(), class)
    }

    pub fn get(&self, class_id: &ClassId) -> Option<&ContentClass> {
        self.classes.get(class_id)
    }

    pub fn membership<'a>(&'a self, facets: &NodeFacets) -> ClassMembership<'a> {
        let Some(value) = facets.get(&FacetId::new(CLASS_FACET)) else {
            return ClassMembership::Unclassified;
        };
        let Some(id) = value.as_str() else {
            return ClassMembership::Unclassified;
        };
        let class_id = ClassId::new(id);
        match self.classes.get(&class_id) {
            Some(class) => ClassMembership::Known(class),
            None => ClassMembership::Unknown(class_id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facet::{AcceptAll, FacetStore};
    use serde_json::{Value, json};

    struct RequiresMode;
    impl FacetValidator for RequiresMode {
        fn validate(&self, facet_id: &FacetId, value: &Value) -> Result<(), FacetError> {
            if value.get("mode").and_then(Value::as_str).is_some() {
                Ok(())
            } else {
                Err(FacetError {
                    facet: facet_id.clone(),
                    reason: "expected an object with a string `mode`".into(),
                })
            }
        }
    }

    fn web_page_class() -> ContentClass {
        ContentClass::new(
            "mere.web-page",
            [(
                FacetId::new("web.viewer"),
                "schema:web-viewer-v1".to_string(),
            )],
        )
        .with_label("Web page")
    }

    fn facets_with(class: &str, pairs: &[(&str, Value)]) -> NodeFacets {
        let mut store: FacetStore<String> = FacetStore::new();
        store
            .set(
                "n".into(),
                FacetId::new(CLASS_FACET),
                json!(class),
                &AcceptAll,
            )
            .unwrap();
        for (id, value) in pairs {
            store
                .set("n".into(), FacetId::new(*id), value.clone(), &AcceptAll)
                .unwrap();
        }
        store.facets_of(&"n".to_string()).unwrap().clone()
    }

    #[test]
    fn a_class_admits_a_valid_member_and_rejects_a_missing_or_invalid_facet() {
        let class = web_page_class();

        let ok = facets_with(
            "mere.web-page",
            &[("web.viewer", json!({ "mode": "reader" }))],
        );
        assert!(class.admits(&ok, &RequiresMode).is_ok());

        let missing = facets_with("mere.web-page", &[]);
        assert_eq!(
            class.admits(&missing, &RequiresMode),
            Err(ClassError::MissingFacet(FacetId::new("web.viewer")))
        );

        let invalid = facets_with("mere.web-page", &[("web.viewer", json!("not-an-object"))]);
        assert!(matches!(
            class.admits(&invalid, &RequiresMode),
            Err(ClassError::InvalidFacet(_))
        ));
    }

    #[test]
    fn a_nodes_class_is_queryable() {
        let mut registry = ClassRegistry::new();
        registry.register(web_page_class());

        let facets = facets_with(
            "mere.web-page",
            &[("web.viewer", json!({ "mode": "reader" }))],
        );
        match registry.membership(&facets) {
            ClassMembership::Known(class) => {
                assert_eq!(class.class_id, ClassId::new("mere.web-page"));
                assert_eq!(class.label.as_deref(), Some("Web page"));
            },
            other => panic!("expected Known, got {other:?}"),
        }
    }

    #[test]
    fn an_unknown_class_is_inert_not_an_error() {
        let registry = ClassRegistry::new();
        let facets = facets_with("some-mod.exotic", &[]);
        assert_eq!(
            registry.membership(&facets),
            ClassMembership::Unknown(ClassId::new("some-mod.exotic")),
            "an undefined class reads as Unknown, never a load failure"
        );

        let bare = NodeFacets::new();
        assert_eq!(registry.membership(&bare), ClassMembership::Unclassified);
    }

    #[test]
    fn a_class_definition_round_trips_as_data() {
        let class = web_page_class();
        let json = serde_json::to_string(&class).unwrap();
        let back: ContentClass = serde_json::from_str(&json).unwrap();
        assert_eq!(back, class, "a class is data: it serializes and reloads");
    }
}
