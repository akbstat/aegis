//! The custom agent — a named, reusable configuration of the agent.

use chrono::{DateTime, Utc};

use super::DomainError;

/// A named, reusable configuration of the agent.
///
/// A custom agent carries a preamble — the instructions an agent is
/// started from — and the names of the tools it may call. It has no
/// identifier but its code: the code names it, and nothing else
/// does, and it does not change.
///
/// The tool names are names and nothing more. A tool's description
/// and argument schema already have an owner — the desktop, where
/// the tool's body lives — and the registry carries no copy of them.
///
/// The custom agents are shared by the whole application: they belong
/// to no user. Writing one requires the admin or root role; reading
/// one is open to every authenticated caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomAgent {
    pub code: String,
    pub description: String,
    pub preamble: String,
    /// The names of the tools this custom agent may call. An empty
    /// list is a custom agent that names no tools, not a missing one.
    pub tools: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl CustomAgent {
    /// Build a custom agent, rejecting a blank code, description or
    /// preamble.
    ///
    /// An empty tool list is accepted: a custom agent that names no
    /// tools is a prompt with no capabilities, and it is a thing
    /// worth recording.
    pub fn new(
        code: String,
        description: String,
        preamble: String,
        tools: Vec<String>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if code.trim().is_empty() {
            return Err(DomainError::EmptyCode);
        }
        if description.trim().is_empty() {
            return Err(DomainError::EmptyDescription);
        }
        if preamble.trim().is_empty() {
            return Err(DomainError::EmptyPreamble);
        }
        Ok(Self {
            code,
            description,
            preamble,
            tools,
            created_at,
            updated_at,
        })
    }

    /// Build a custom agent from repository data, skipping validation.
    pub(crate) fn for_repository(
        code: String,
        description: String,
        preamble: String,
        tools: Vec<String>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            code,
            description,
            preamble,
            tools,
            created_at,
            updated_at,
        }
    }
}
