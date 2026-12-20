use std::fmt::Debug;
use std::hash::Hash;

use muniment::Hash as ContentHash;
use muniment::LogId;

use crate::taxonomy::RelationClass;

pub trait Identified {
    type Id: Clone + Eq + Ord + Hash + Debug;

    fn id(&self) -> &Self::Id;
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Address(pub String);

impl Address {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }

    pub fn scheme(&self) -> Option<&str> {
        self.0.split_once(':').map(|(scheme, _)| scheme)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub trait Addressed {
    fn addresses(&self) -> Vec<Address>;

    fn primary_address(&self) -> Option<Address> {
        self.addresses().into_iter().next()
    }
}

pub trait ContentBearing {
    fn content(&self) -> Option<ContentHash>;

    fn media_type(&self) -> Option<&str>;
}

pub trait GraphBearing {
    fn nested(&self) -> Option<&LogId>;
}

pub trait Labeled {
    fn title(&self) -> Option<&str>;

    fn tags(&self) -> Vec<String>;
}

pub trait Classified {
    fn class(&self) -> RelationClass;
}

pub trait Predicated {
    fn predicate(&self) -> Option<&str>;
}
