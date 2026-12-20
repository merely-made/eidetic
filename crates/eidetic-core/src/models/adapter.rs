use serde::{Deserialize, Serialize};

use crate::schema::{Hash, ManifestId, SchemaRef};
use crate::typed::TypedPayload;

const MODEL_ADAPTER_MANIFEST_SCHEMA_PAYLOAD: &[u8] = br#"{"format":"mere-native","schema_id":"eidetic.ModelAdapterManifest/v1","body":{"version":1,"description":"Compatibility-bound model adapter manifest.","required":["name","base_model_ref","adapter_blob","adapter_config_blob","adapter_format","adapter_format_version","runtime_compat","rank","alpha","target_modules","tokenizer_ref","prompt_template_hash"],"fields":{"name":{"type":"string"},"base_model_ref":{"type":"string"},"adapter_blob":{"type":"string"},"adapter_config_blob":{"type":"string"},"adapter_format":{"type":"string"},"adapter_format_version":{"type":"string"},"runtime_compat":{"type":"object"},"rank":{"type":"integer"},"alpha":{"type":"number"},"target_modules":{"type":"array"},"tokenizer_ref":{"type":"string"},"prompt_template_hash":{"type":"string"},"quantization_assumption":{"type":["string","null"]},"training_corpus_root":{"type":["string","null"]},"training_method":{"type":"object"},"eval_results":{"type":["string","null"]}}}}"#;

pub static MODEL_ADAPTER_MANIFEST_SCHEMA_REF: std::sync::LazyLock<SchemaRef> =
    std::sync::LazyLock::new(|| {
        SchemaRef::from_id(ManifestId::from_hash(Hash::of(
            MODEL_ADAPTER_MANIFEST_SCHEMA_PAYLOAD,
        )))
    });

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterRuntimeCompat {
    #[serde(default)]
    pub minimum_capabilities: Vec<String>,
    #[serde(default)]
    pub known_loaders: Vec<String>,
    #[serde(default)]
    pub converter_lineage: Vec<ManifestId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelAdapterManifest {
    pub name: String,
    pub base_model_ref: ManifestId,
    pub adapter_blob: ManifestId,
    pub adapter_config_blob: ManifestId,
    pub adapter_format: String,
    pub adapter_format_version: String,
    pub runtime_compat: AdapterRuntimeCompat,
    pub rank: u16,
    pub alpha: f32,
    pub target_modules: Vec<String>,
    pub tokenizer_ref: ManifestId,
    pub prompt_template_hash: Hash,
    #[serde(default)]
    pub quantization_assumption: Option<String>,
    #[serde(default)]
    pub training_corpus_root: Option<ManifestId>,
    #[serde(default)]
    pub training_method: serde_json::Value,
    #[serde(default)]
    pub eval_results: Option<ManifestId>,
}

impl ModelAdapterManifest {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("adapter name is empty".into());
        }
        if self.adapter_format.trim().is_empty() || self.adapter_format_version.trim().is_empty() {
            return Err("adapter format and version must be non-empty".into());
        }
        if self.rank == 0 {
            return Err("adapter rank must be greater than zero".into());
        }
        if !self.alpha.is_finite() || self.alpha <= 0.0 {
            return Err(format!(
                "adapter alpha must be finite and greater than zero, got {}",
                self.alpha
            ));
        }
        if self.target_modules.is_empty() {
            return Err("adapter target_modules is empty".into());
        }
        if self
            .target_modules
            .iter()
            .any(|name| name.trim().is_empty())
        {
            return Err("adapter target_modules contains an empty name".into());
        }
        let mut modules = self.target_modules.clone();
        modules.sort();
        modules.dedup();
        if modules.len() != self.target_modules.len() {
            return Err("adapter target_modules contains duplicates".into());
        }
        for (label, values) in [
            (
                "minimum_capabilities",
                &self.runtime_compat.minimum_capabilities,
            ),
            ("known_loaders", &self.runtime_compat.known_loaders),
        ] {
            if values.iter().any(|value| value.trim().is_empty()) {
                return Err(format!("adapter {label} contains an empty value"));
            }
            let mut distinct = values.clone();
            distinct.sort();
            distinct.dedup();
            if distinct.len() != values.len() {
                return Err(format!("adapter {label} contains duplicates"));
            }
        }
        if self
            .quantization_assumption
            .as_ref()
            .is_some_and(|value| value.trim().is_empty())
        {
            return Err("adapter quantization_assumption is empty".into());
        }
        Ok(())
    }
}

impl TypedPayload for ModelAdapterManifest {
    fn schema_ref() -> SchemaRef {
        *MODEL_ADAPTER_MANIFEST_SCHEMA_REF
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::NoFetcher;
    use crate::schema::{PrivacyClass, ProvenanceRecord, Timestamp, TrustEnvelope};
    use crate::typed::{load_typed, save_typed};
    use muniment::MemoryBackend;

    fn manifest() -> ModelAdapterManifest {
        ModelAdapterManifest {
            name: "fixture-lora".into(),
            base_model_ref: ManifestId::of_blob(b"base manifest"),
            adapter_blob: ManifestId::of_blob(b"adapter weights"),
            adapter_config_blob: ManifestId::of_blob(b"adapter config"),
            adapter_format: "peft-lora".into(),
            adapter_format_version: "1".into(),
            runtime_compat: AdapterRuntimeCompat {
                minimum_capabilities: vec!["peft-lora".into()],
                known_loaders: vec!["burn-ndarray".into()],
                converter_lineage: vec![],
            },
            rank: 8,
            alpha: 16.0,
            target_modules: vec!["q_proj".into(), "v_proj".into()],
            tokenizer_ref: ManifestId::of_blob(b"tokenizer"),
            prompt_template_hash: Hash::of(b"{{ prompt }}"),
            quantization_assumption: None,
            training_corpus_root: None,
            training_method: serde_json::json!({"method": "fixture"}),
            eval_results: None,
        }
    }

    fn provenance() -> ProvenanceRecord {
        ProvenanceRecord::self_imported("adapter-test")
    }

    fn trust() -> TrustEnvelope {
        TrustEnvelope::self_asserted()
    }

    #[test]
    fn typed_round_trip_preserves_compatibility_envelope() {
        let mut store = MemoryBackend::default();
        let expected = manifest();
        expected.validate().unwrap();
        let id = pollster::block_on(save_typed(
            &mut store,
            &expected,
            vec![],
            PrivacyClass::LocalOnly,
            provenance(),
            trust(),
            Timestamp(2),
        ))
        .unwrap();
        let actual = pollster::block_on(load_typed::<ModelAdapterManifest>(
            &mut store,
            &mut NoFetcher,
            id,
        ))
        .unwrap()
        .unwrap();
        assert_eq!(actual, expected);
    }

    #[test]
    fn rejects_ambiguous_or_non_finite_envelopes() {
        let mut bad = manifest();
        bad.alpha = f32::NAN;
        assert!(bad.validate().unwrap_err().contains("alpha"));

        let mut bad = manifest();
        bad.target_modules.push("q_proj".into());
        assert!(bad.validate().unwrap_err().contains("duplicates"));

        let mut bad = manifest();
        bad.runtime_compat.known_loaders.clear();
        bad.runtime_compat.known_loaders.push(" ".into());
        assert!(bad.validate().unwrap_err().contains("known_loaders"));
    }
}
