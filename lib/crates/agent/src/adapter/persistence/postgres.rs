//! The PostgreSQL storage adapters.
//!
//! The SQL is written against the SQLx runtime API (`query_as`,
//! `QueryBuilder`) rather than the compile-time-checked macros,
//! because the workspace ships no `sqlx-data.json` cache and no
//! `DATABASE_URL` at build time. Switch to the macros when the cache
//! is wired in.

use crate::domain::DomainError;

pub(crate) mod row;

mod agent_mission_attempt_repo;
mod agent_mission_repo;
mod conversation_repo;
mod credential_repo;
mod custom_agent_repo;
mod registered_tool_repo;

#[cfg(test)]
mod tests;

pub use agent_mission_attempt_repo::AgentMissionAttemptRepo;
pub use agent_mission_repo::AgentMissionRepo;
pub use conversation_repo::ConversationRepo;
pub use credential_repo::CredentialRepo;
pub use custom_agent_repo::CustomAgentRepo;
pub use registered_tool_repo::RegisteredToolRepo;

/// PostgreSQL SQLSTATE for unique-violation.
const SQLSTATE_UNIQUE_VIOLATION: &str = "23505";

/// Map any `sqlx::Error` from a repository query into a `DomainError`.
///
/// `on_unique_violation` decides what a uniqueness failure means: the
/// constraint name is handed to it, because only the repository knows
/// which constraint is which and what it duplicates.
pub(crate) fn map_db_error(
    err: sqlx::Error,
    on_unique_violation: impl FnOnce(Option<&str>) -> DomainError,
) -> DomainError {
    match err {
        sqlx::Error::RowNotFound => DomainError::NotFound,
        sqlx::Error::Database(db_err) => {
            if db_err.code().as_deref() == Some(SQLSTATE_UNIQUE_VIOLATION) {
                on_unique_violation(db_err.constraint())
            } else {
                DomainError::Repository(db_err.message().to_string())
            }
        }
        other => DomainError::Repository(other.to_string()),
    }
}

/// The failure a uniqueness violation names a constraint for.
pub(crate) fn duplicate_name(constraint: Option<&str>) -> DomainError {
    let constraint = constraint.unwrap_or("constraint");
    DomainError::DuplicateName(format!("(constraint {constraint})"))
}
