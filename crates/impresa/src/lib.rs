mod impresa;
mod kinds;

pub use impresa::{Impresa, ImpresaLimits, ImpresaSpec, ObjectId, Record, Stance, SubjectId};
pub use kinds::{KindSet, KindSetLimits, KindSetSpec};

pub const SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_MAX_ENTRIES: usize = 65536;
pub const DEFAULT_MAX_KINDS: usize = 256;
pub const DEFAULT_MAX_CAUSE_BYTES: usize = 512;
pub const DEFAULT_MAX_JSON_BYTES: usize = 8 * 1024 * 1024;

fn identifier(value: &str) -> Result<(), String> {
    let Some((namespace, local)) = value.split_once(':') else {
        return Err(format!("ID requires namespace:local: {value:?}"));
    };
    let valid = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-./".contains(&b))
    };
    if value.len() > 256 || !valid(namespace) || !valid(local) {
        return Err(format!("invalid namespaced ID: {value:?}"));
    }
    Ok(())
}

fn bounded_text(value: &str, label: &str, limit: usize) -> Result<(), String> {
    if value.is_empty() || value.len() > limit {
        return Err(format!("{label} must contain 1..{limit} UTF-8 bytes"));
    }
    Ok(())
}
