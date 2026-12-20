use std::collections::HashSet;
use std::fmt::Debug;
use std::hash::Hash;

use muniment::Hash as ContentHash;
use muniment::LogId;
use serde::{Deserialize, Serialize};

use crate::caps::{
    Address, Addressed, Classified, ContentBearing, GraphBearing, Identified, Labeled, Predicated,
};
use crate::taxonomy::RelationClass;

pub trait ContainerAddress: Clone {
    fn to_address(&self) -> Address;
}

impl ContainerAddress for Address {
    fn to_address(&self) -> Address {
        self.clone()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Container<Id = String, A = Address> {
    pub id: Id,
    pub addresses: Vec<A>,
    pub content: Option<ContentHash>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    pub media_type: Option<String>,
    #[serde(default, deserialize_with = "deserialize_title")]
    pub title: String,
    #[serde(default, serialize_with = "serialize_sorted")]
    pub tags: HashSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nested: Option<LogId>,
}

fn serialize_sorted<S: serde::Serializer>(
    tags: &HashSet<String>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut sorted: Vec<&String> = tags.iter().collect();
    sorted.sort();
    serializer.collect_seq(sorted)
}

fn deserialize_title<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

impl<Id: Default, A> Default for Container<Id, A> {
    fn default() -> Self {
        Self::with_identity(Id::default())
    }
}

impl Container {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            ..Self::default()
        }
    }

    pub fn with_address(mut self, address: impl Into<String>) -> Self {
        self.addresses.push(Address::new(address));
        self
    }
}

impl<Id, A> Container<Id, A> {
    pub fn with_identity(id: Id) -> Self {
        Self {
            id,
            addresses: Vec::new(),
            content: None,
            body: None,
            media_type: None,
            title: String::new(),
            tags: HashSet::new(),
            nested: None,
        }
    }

    pub fn with_address_record(mut self, address: A) -> Self {
        self.addresses.push(address);
        self
    }

    pub fn with_content(mut self, hash: ContentHash, media_type: impl Into<String>) -> Self {
        self.content = Some(hash);
        self.body = None;
        self.media_type = Some(media_type.into());
        self
    }

    pub fn with_inline_text(
        mut self,
        body: impl Into<String>,
        media_type: impl Into<String>,
    ) -> Self {
        self.content = None;
        self.body = Some(body.into());
        self.media_type = Some(media_type.into());
        self
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.insert(tag.into());
        self
    }

    pub fn with_nested(mut self, id: LogId) -> Self {
        self.nested = Some(id);
        self
    }
}

impl<Id, A> Identified for Container<Id, A>
where
    Id: Clone + Eq + Ord + Hash + Debug,
{
    type Id = Id;
    fn id(&self) -> &Id {
        &self.id
    }
}

impl<Id, A> Addressed for Container<Id, A>
where
    A: ContainerAddress,
{
    fn addresses(&self) -> Vec<Address> {
        self.addresses
            .iter()
            .map(ContainerAddress::to_address)
            .collect()
    }
}

impl<Id, A> ContentBearing for Container<Id, A> {
    fn content(&self) -> Option<ContentHash> {
        self.content.or_else(|| {
            self.body
                .as_deref()
                .map(|body| ContentHash::of(body.as_bytes()))
        })
    }
    fn media_type(&self) -> Option<&str> {
        self.media_type.as_deref()
    }
}

impl<Id, A> GraphBearing for Container<Id, A> {
    fn nested(&self) -> Option<&LogId> {
        self.nested.as_ref()
    }
}

impl<Id, A> Labeled for Container<Id, A> {
    fn title(&self) -> Option<&str> {
        (!self.title.is_empty()).then_some(self.title.as_str())
    }
    fn tags(&self) -> Vec<String> {
        self.tags.iter().cloned().collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Relation {
    pub class: RelationClass,
    pub label: Option<String>,
}

impl Relation {
    pub fn new(class: RelationClass) -> Self {
        Self { class, label: None }
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl Classified for Relation {
    fn class(&self) -> RelationClass {
        self.class.clone()
    }
}

impl Predicated for Relation {
    fn predicate(&self) -> Option<&str> {
        self.class.predicate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_serialize_in_sorted_order() {
        let mut container = Container::new("a");
        container.tags = (0..32).map(|n| format!("tag-{:02}", 31 - n)).collect();
        let value = serde_json::to_value(&container).unwrap();
        let tags: Vec<&str> = value["tags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tag| tag.as_str().unwrap())
            .collect();
        let mut sorted = tags.clone();
        sorted.sort();
        assert_eq!(tags, sorted);
        let back: Container = serde_json::from_value(value).unwrap();
        assert_eq!(back, container);
    }
}
