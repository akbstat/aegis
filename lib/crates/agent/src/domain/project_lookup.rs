//! A narrow port for the questions the agent mission asks about a
//! project.

use async_trait::async_trait;

use super::error::DomainError;

/// Narrow cross-crate port for project existence + leadership checks.
///
/// The projects live in another crate, so the agent crate asks about
/// them through this port rather than reaching for their tables. It is
/// adapted to `apis::project::ProjectService` by
/// `adapter::service::project::ProjectLookupImpl`.
///
/// The port is not a domain term: it is one of the lookup-shaped ports
/// the glossary leaves out on purpose.
#[async_trait]
pub trait ProjectLookup: Send + Sync {
    /// Whether the project exists.
    ///
    /// Fails with [`DomainError::ProjectNotFound`] when it does not.
    async fn get_by_code(&self, code: &str) -> Result<(), DomainError>;

    /// Whether the user leads the project.
    async fn is_leader(&self, project_code: &str, user_code: &str) -> Result<bool, DomainError>;
}
