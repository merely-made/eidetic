use muniment::error::StoreError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureError {
    Storage(StoreError),
    Context {
        label: String,
        cause: Box<CaptureError>,
    },
    Other(String),
}

impl CaptureError {
    #[must_use]
    pub fn context(self, label: &str) -> Self {
        Self::Context {
            label: label.into(),
            cause: Box::new(self),
        }
    }

    #[must_use]
    pub fn storage_error(&self) -> Option<&StoreError> {
        match self {
            Self::Storage(error) => Some(error),
            Self::Context { cause, .. } => cause.storage_error(),
            Self::Other(_) => None,
        }
    }
}

impl From<String> for CaptureError {
    fn from(value: String) -> Self {
        Self::Other(value)
    }
}

impl From<&str> for CaptureError {
    fn from(value: &str) -> Self {
        Self::Other(value.into())
    }
}

impl From<StoreError> for CaptureError {
    fn from(value: StoreError) -> Self {
        Self::Storage(value)
    }
}

impl From<crate::Error> for CaptureError {
    fn from(value: crate::Error) -> Self {
        match value.storage_error() {
            Some(error) => Self::Storage(error.clone()),
            None => Self::Other(value.to_string()),
        }
    }
}

impl std::fmt::Display for CaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(error) => error.fmt(f),
            Self::Context { label, cause } => write!(f, "{label}: {cause}"),
            Self::Other(error) => f.write_str(error),
        }
    }
}

impl std::error::Error for CaptureError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Storage(error) => Some(error),
            Self::Context { cause, .. } => Some(cause.as_ref()),
            Self::Other(_) => None,
        }
    }
}
