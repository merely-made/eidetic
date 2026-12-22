use std::collections::BTreeMap;

use super::header::{BodyValue, Multihash, PACK2_FORMAT, PackHeader, PackKind, Part};
use crate::schema::Hash;

pub const WASM_COMPONENT: &str = "wasm-component";
pub const ASSET: &str = "asset";
const LABEL: &str = "label";

impl PackHeader {
    pub fn participant(id: &str, version: &str, licence: &str, label: &str) -> Self {
        let body = BTreeMap::from([(LABEL.to_string(), BodyValue::Text(label.to_string()))]);
        Self {
            format: PACK2_FORMAT.to_string(),
            id: id.to_string(),
            version: version.to_string(),
            kind: vec![PackKind::Participant],
            licence: licence.to_string(),
            credit: Vec::new(),
            requires: Vec::new(),
            provides: Vec::new(),
            contributes: Vec::new(),
            scopes: Vec::new(),
            parts: Vec::new(),
            body: BTreeMap::from([(PackKind::Participant, BodyValue::Map(body))]),
        }
    }

    pub fn participant_label(&self) -> Option<&str> {
        let BodyValue::Map(body) = self.body.get(&PackKind::Participant)? else {
            return None;
        };
        match body.get(LABEL)? {
            BodyValue::Text(label) => Some(label),
            _ => None,
        }
    }
}

impl Part {
    pub fn of(name: &str, role: &str, media: &str, bytes: &[u8]) -> Self {
        Self {
            name: name.to_string(),
            role: role.to_string(),
            media: media.to_string(),
            digest: Multihash(Hash::of(bytes)),
            bytes: bytes.len() as u64,
        }
    }

    pub fn holds(&self, bytes: &[u8]) -> bool {
        self.bytes == bytes.len() as u64
            && Hash::digest(self.digest.0.func(), bytes) == self.digest.0
    }
}
