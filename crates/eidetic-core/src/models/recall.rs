use crate::{Hash, ManifestId, SchemaRef, TypedPayload};
use serde::{Deserialize, Serialize};

pub use super::selector_units::{ByteRange, SelectorError};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecallSourceKind {
    PageText,
    Capture,
    Clip,
    Fleece,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecallSourceId {
    pub kind: RecallSourceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetainedSourceText {
    pub source: RecallSourceId,
    pub version: String,
    pub title: Option<String>,
    pub text: String,
}
impl Drop for RetainedSourceText {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        if let Some(title) = &mut self.title {
            title.zeroize();
        }
        self.text.zeroize();
        self.source.source.zeroize();
        if let Some(owner) = &mut self.source.owner {
            owner.zeroize();
        }
        if let Some(node) = &mut self.source.node {
            node.zeroize();
        }
        self.version.zeroize();
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassageSelector {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InferencePassage {
    pub source: RecallSourceId,
    pub version: String,
    pub text_hash: Hash,
    pub selector: PassageSelector,
    pub chunker: String,
    pub text: String,
}
impl InferencePassage {
    pub fn id(&self) -> ManifestId {
        let encoded =
            zeroize::Zeroizing::new(serde_json::to_vec(self).expect("passage serialization"));
        ManifestId::of_blob(&encoded)
    }
}
impl Drop for InferencePassage {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.text.zeroize();
        self.source.source.zeroize();
        if let Some(owner) = &mut self.source.owner {
            owner.zeroize();
        }
        if let Some(node) = &mut self.source.node {
            node.zeroize();
        }
        self.version.zeroize();
    }
}
impl TypedPayload for InferencePassage {
    fn schema_ref() -> SchemaRef {
        SchemaRef::from_id(ManifestId::of_blob(br#"{"format":"mere-native","schema_id":"eidetic.InferencePassage/v1","body":{"version":1,"description":"Exact source version, canonical text hash, Unicode selector, chunker and supplied passage bytes."}}"#))
    }
}
