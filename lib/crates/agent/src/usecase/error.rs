//! Usecase-layer failures.

use thiserror::Error;

use crate::domain::DomainError;

/// Every way a usecase can fail.
///
/// The two domain-carrying variants keep the `#[source]` chain, so
/// `Error::source()` still reaches the domain error that caused the
/// failure.
#[derive(Debug, Error)]
pub enum UsecaseError {
    /// The input was rejected before it reached a port.
    #[error("validation failed: {0}")]
    Validation(#[source] DomainError),

    /// A port failed.
    #[error("repository error: {0}")]
    Repository(#[source] DomainError),

    /// The caller may not do this.
    #[error("forbidden")]
    Forbidden,
}

impl From<DomainError> for UsecaseError {
    fn from(err: DomainError) -> Self {
        UsecaseError::Repository(err)
    }
}
