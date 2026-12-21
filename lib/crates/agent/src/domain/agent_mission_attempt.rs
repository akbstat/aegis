//! One attempt at an agent mission.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::error::DomainError;

/// The owner of an attempt that belongs to the application rather than
/// to a person.
///
/// The literal is reserved: no user's code may be `system`, because a
/// user whose code were `system` could not be told apart from the
/// application itself.
pub const SYSTEM_OWNER: &str = "system";

/// One attempt at an agent mission.
///
/// An attempt is the record of work actually done: who did it, under
/// which custom agent, and in which conversation. It comes into
/// existence when the work starts, so an agent mission with no attempt
/// is one nobody has begun.
///
/// The conversation is named here, and it is a real reference: the
/// conversation is this crate's own table, so the link can be a
/// foreign key. The mission crate could not do the same — the
/// conversation was another crate's table there — and it is why the
/// note that used to carry the link was an opaque identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentMissionAttempt {
    pub id: Uuid,
    /// The work being attempted.
    pub agent_mission_id: Uuid,
    /// Who owns the attempt: a user's code, or [`SYSTEM_OWNER`] for
    /// the work the application does on its own.
    pub owner: String,
    /// The custom agent the work ran under.
    pub custom_agent_code: String,
    /// The conversation the work happened in.
    pub conversation_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl AgentMissionAttempt {
    /// Build an attempt, rejecting a blank owner and a blank custom
    /// agent code.
    pub fn new(
        id: Uuid,
        agent_mission_id: Uuid,
        owner: String,
        custom_agent_code: String,
        conversation_id: Uuid,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if owner.trim().is_empty() {
            return Err(DomainError::EmptyOwner);
        }
        if custom_agent_code.trim().is_empty() {
            return Err(DomainError::EmptyCode);
        }
        Ok(Self {
            id,
            agent_mission_id,
            owner,
            custom_agent_code,
            conversation_id,
            created_at,
            updated_at,
        })
    }

    /// Build an attempt from repository data, skipping validation.
    pub(crate) fn for_repository(
        id: Uuid,
        agent_mission_id: Uuid,
        owner: String,
        custom_agent_code: String,
        conversation_id: Uuid,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            agent_mission_id,
            owner,
            custom_agent_code,
            conversation_id,
            created_at,
            updated_at,
        }
    }

    /// Whether the attempt is owned by the given user.
    pub fn is_owned_by(&self, user_code: &str) -> bool {
        self.owner == user_code
    }

    /// Whether the owner named is the application itself rather than
    /// a person.
    ///
    /// It is asked of a bare owner, because the owner is named before
    /// the attempt exists: an attempt is recorded under a name, and
    /// the name is checked before the row is written.
    pub fn is_system_owner(owner: &str) -> bool {
        owner == SYSTEM_OWNER
    }
}
