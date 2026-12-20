use super::{SchemaDefinition, SchemaFormat, SchemaValidator};
use crate::{Error, Result};

pub struct JsonSchemaValidator;

impl SchemaValidator for JsonSchemaValidator {
    fn format(&self) -> SchemaFormat {
        SchemaFormat::JsonSchema
    }

    fn validate(&self, definition: &SchemaDefinition, payload_bytes: &[u8]) -> Result<()> {
        if definition.format != SchemaFormat::JsonSchema {
            return Err(Error::new(format!(
                "JsonSchemaValidator received non-JsonSchema format: {:?}",
                definition.format
            )));
        }

        #[cfg(not(feature = "json-schema"))]
        {
            let _ = payload_bytes;
            Err(Error::new(format!(
                "json-schema validation unavailable in this build for {}",
                definition.schema_id
            )))
        }

        #[cfg(feature = "json-schema")]
        {
            let compiled = jsonschema::validator_for(&definition.body).map_err(|e| {
                Error::new(format!(
                    "json-schema compile ({}): {e}",
                    definition.schema_id
                ))
            })?;

            let payload_value: serde_json::Value = serde_json::from_slice(payload_bytes)
                .map_err(|e| Error::new(format!("payload parse (json-schema): {e}")))?;

            let collected: Vec<String> = compiled
                .iter_errors(&payload_value)
                .map(|e| format!("{} at {}", e, e.instance_path()))
                .collect();
            if !collected.is_empty() {
                return Err(Error::new(format!(
                    "json-schema validation failed for {}: {}",
                    definition.schema_id,
                    collected.join("; ")
                )));
            }
            Ok(())
        }
    }
}

pub struct JsonLdValidator;

impl SchemaValidator for JsonLdValidator {
    fn format(&self) -> SchemaFormat {
        SchemaFormat::JsonLd
    }

    fn validate(&self, definition: &SchemaDefinition, payload_bytes: &[u8]) -> Result<()> {
        if definition.format != SchemaFormat::JsonLd {
            return Err(Error::new(format!(
                "JsonLdValidator received non-JsonLd format: {:?}",
                definition.format
            )));
        }

        let payload_value: serde_json::Value = serde_json::from_slice(payload_bytes)
            .map_err(|e| Error::new(format!("payload parse (json-ld): {e}")))?;
        let object = payload_value
            .as_object()
            .ok_or_else(|| Error::new("json-ld payload must be a JSON object".to_string()))?;
        if !object.contains_key("@context") && !object.contains_key("@type") {
            return Err(Error::new(format!(
                "json-ld schema {}: payload missing both `@context` and `@type`",
                definition.schema_id
            )));
        }

        if let Some(expected_types) = collect_types(definition.body.get("@type")) {
            let actual_types = collect_types(object.get("@type")).unwrap_or_default();
            for expected in &expected_types {
                if !actual_types.iter().any(|t| t == expected) {
                    return Err(Error::new(format!(
                        "json-ld schema {}: payload missing required @type {:?} \
                         (payload had {:?})",
                        definition.schema_id, expected, actual_types
                    )));
                }
            }
        }

        if let Some(required) = definition
            .body
            .get("required_props")
            .and_then(|v| v.as_array())
        {
            for entry in required {
                let Some(name) = entry.as_str() else {
                    continue;
                };
                match object.get(name) {
                    Some(value) if !value.is_null() => {},
                    _ => {
                        return Err(Error::new(format!(
                            "json-ld schema {}: payload missing required property `{}`",
                            definition.schema_id, name
                        )));
                    },
                }
            }
        }

        Ok(())
    }
}

fn collect_types(value: Option<&serde_json::Value>) -> Option<Vec<String>> {
    let value = value?;
    if let Some(s) = value.as_str() {
        return Some(vec![s.to_string()]);
    }
    if let Some(arr) = value.as_array() {
        let collected: Vec<String> = arr
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .collect();
        if collected.is_empty() {
            return None;
        }
        return Some(collected);
    }
    None
}
