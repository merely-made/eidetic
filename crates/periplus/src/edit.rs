use muniment::LogId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::assertion::AssertionBasis;
use crate::caps::Identified;
use crate::facet::FacetId;

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct WriterId(pub [u8; 32]);

impl WriterId {
    pub const LOCAL: Self = Self([0u8; 32]);

    pub fn is_local(&self) -> bool {
        *self == Self::LOCAL
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct EdgeId {
    pub writer: WriterId,
    pub counter: u64,
}

impl EdgeId {
    pub fn new(writer: WriterId, counter: u64) -> Self {
        Self { writer, counter }
    }

    pub fn local(counter: u64) -> Self {
        Self::new(WriterId::LOCAL, counter)
    }
}

impl<'de> Deserialize<'de> for EdgeId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EdgeIdVisitor;

        impl<'de> serde::de::Visitor<'de> for EdgeIdVisitor {
            type Value = EdgeId;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an edge id: {writer, counter}, or a bare 0.1.x counter")
            }

            fn visit_u64<E: serde::de::Error>(self, counter: u64) -> Result<EdgeId, E> {
                Ok(EdgeId::local(counter))
            }

            fn visit_i64<E: serde::de::Error>(self, counter: i64) -> Result<EdgeId, E> {
                u64::try_from(counter)
                    .map(EdgeId::local)
                    .map_err(|_| E::custom("negative edge counter"))
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<EdgeId, A::Error> {
                let mut writer = None;
                let mut counter = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "writer" => writer = Some(map.next_value()?),
                        "counter" => counter = Some(map.next_value()?),
                        _ => {
                            let _ = map.next_value::<serde::de::IgnoredAny>()?;
                        },
                    }
                }
                Ok(EdgeId {
                    writer: writer.unwrap_or(WriterId::LOCAL),
                    counter: counter.ok_or_else(|| serde::de::Error::missing_field("counter"))?,
                })
            }
        }

        deserializer.deserialize_any(EdgeIdVisitor)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DerivationKind {
    CopiedFrom,
    ClippedFrom,
    GeneratedFrom,
    TranslatedFrom,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DerivationRecord<Id> {
    pub source_log: LogId,
    pub source_node: Id,
    pub kind: DerivationKind,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(bound(
    serialize = "N: Serialize, N::Id: Serialize, E: Serialize",
    deserialize = "N: Deserialize<'de>, N::Id: Deserialize<'de>, E: Deserialize<'de>"
))]
pub enum GraphEdit<N: Identified, E> {
    InsertNode(N),
    RemoveNode(N::Id),
    Connect {
        id: EdgeId,
        from: N::Id,
        to: N::Id,
        edge: E,
    },
    Disconnect(EdgeId),
    Derive {
        node: N::Id,
        from: DerivationRecord<N::Id>,
    },
    SetFacet {
        node: N::Id,
        facet: FacetId,
        value: Value,
    },
    RemoveFacet {
        node: N::Id,
        facet: FacetId,
    },
    Assert {
        id: EdgeId,
        from: N::Id,
        to: N::Id,
        edge: E,
        asserter: Option<crate::commit::Author>,
        at_ms: Option<u64>,
        basis: AssertionBasis,
    },
    ConfirmAssertion { id: EdgeId, at_ms: Option<u64> },
    WithdrawAssertion { id: EdgeId, at_ms: Option<u64> },
}
