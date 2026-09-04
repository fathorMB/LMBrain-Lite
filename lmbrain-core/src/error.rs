use thiserror::Error;

use crate::frontmatter::FrontmatterError;
use crate::path::{ArtifactReadError, PathError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ErrorCode {
    ArtifactNotFound,
    IllegalTransition,
    LockContention,
    FrontmatterMalformed,
    FrontmatterMissing,
    PathEscape,
    InvalidField,
    AuthorityMismatch,
    IoError,
    ValidationFailed,
}

impl ErrorCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ArtifactNotFound => "artifact-not-found",
            Self::IllegalTransition => "illegal-transition",
            Self::LockContention => "lock-contention",
            Self::FrontmatterMalformed => "frontmatter-malformed",
            Self::FrontmatterMissing => "frontmatter-missing",
            Self::PathEscape => "path-escape",
            Self::InvalidField => "invalid-field",
            Self::AuthorityMismatch => "authority-mismatch",
            Self::IoError => "io-error",
            Self::ValidationFailed => "validation-failed",
        }
    }
}

impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Error)]
pub enum CoreError {
    #[error(transparent)]
    Path(#[from] PathError),

    #[error(transparent)]
    ArtifactRead(#[from] ArtifactReadError),

    #[error(transparent)]
    Frontmatter(#[from] FrontmatterError),

    #[error("artifact not found: {0}")]
    NotFound(String),

    #[error("artifact is missing required field '{0}'")]
    Missing(String),

    #[error("illegal transition from '{from}' to '{to}'")]
    Illegal { from: String, to: String },

    #[error("invalid field: {0}")]
    InvalidField(String),

    #[error("authority mismatch: {0}")]
    AuthorityMismatch(String),

    #[error("lock contention: {0}")]
    LockContention(String),

    #[error("validation failed: {0}")]
    Validation(String),

    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl CoreError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::NotFound(_) => ErrorCode::ArtifactNotFound,
            Self::Missing(_) => ErrorCode::FrontmatterMissing,
            Self::Illegal { .. } => ErrorCode::IllegalTransition,
            Self::InvalidField(_) => ErrorCode::InvalidField,
            Self::AuthorityMismatch(_) => ErrorCode::AuthorityMismatch,
            Self::LockContention(_) => ErrorCode::LockContention,
            Self::Validation(_) => ErrorCode::ValidationFailed,
            Self::Path(PathError::OutsideRoot(_)) => ErrorCode::PathEscape,
            Self::Path(_) => ErrorCode::ArtifactNotFound,
            Self::ArtifactRead(ArtifactReadError::OutsideWorkspace(_)) => ErrorCode::PathEscape,
            Self::ArtifactRead(ArtifactReadError::InvalidPath(_)) => ErrorCode::PathEscape,
            Self::ArtifactRead(ArtifactReadError::NotAFile(_)) => ErrorCode::ValidationFailed,
            Self::ArtifactRead(_) => ErrorCode::ArtifactNotFound,
            Self::Frontmatter(FrontmatterError::Io(_)) => ErrorCode::IoError,
            Self::Frontmatter(_) => ErrorCode::FrontmatterMalformed,
            Self::Io(_) => ErrorCode::IoError,
        }
    }
}
