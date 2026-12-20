use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreLimitKind {
    ValueBytes,
    KeyBytes,
    BlockEncodedBytes,
    BlockDecodedBytes,
    InputBytes,
    DecodeBytes,
    MetadataBytes,
    AllocationBytes,
    VisitedItems,
    OutputItems,
    OutputKeyBytes,
    ReplayBytes,
    ReplayItems,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    Backend(String),
    Codec(String),
    LimitExceeded { kind: StoreLimitKind, limit: u64 },
    Unsupported(String),
    Corruption(String),
    NotTransactional,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Backend(msg) => write!(f, "backend: {msg}"),
            StoreError::Codec(msg) => write!(f, "codec: {msg}"),
            StoreError::LimitExceeded { kind, limit } => write!(f, "storage {kind:?} limit exceeded ({limit})"),
            StoreError::Unsupported(msg) => write!(f, "unsupported storage: {msg}"),
            StoreError::Corruption(msg) => write!(f, "storage corruption: {msg}"),
            StoreError::NotTransactional => {
                write!(f, "backend does not support transactional read-then-write")
            },
        }
    }
}

impl std::error::Error for StoreError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_error_retains_its_kind_and_limit() {
        let error = StoreError::LimitExceeded {
            kind: StoreLimitKind::ValueBytes,
            limit: 4,
        };
        assert_eq!(error.clone(), error);
        assert!(matches!(error, StoreError::LimitExceeded { kind: StoreLimitKind::ValueBytes, limit: 4 }));
        assert!(error.to_string().contains('4'));
    }
}
