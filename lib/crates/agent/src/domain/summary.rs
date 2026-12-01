//! Summaries — the agent's account of the turns below a point.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::DomainError;

/// The agent's account of the turns below a point on a branch.
///
/// A summary covers a *prefix* of a branch, and a prefix is named by
/// its last turn. A summary is therefore valid for every branch that
/// passes through `upto_turn_id`, and for no other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub upto_turn_id: Uuid,
    pub text: String,
    pub created_at: DateTime<Utc>,
}

impl Summary {
    /// Build a summary, rejecting blank text.
    pub fn new(
        id: Uuid,
        conversation_id: Uuid,
        upto_turn_id: Uuid,
        text: String,
        created_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if text.trim().is_empty() {
            return Err(DomainError::EmptyText);
        }
        Ok(Self {
            id,
            conversation_id,
            upto_turn_id,
            text,
            created_at,
        })
    }

    /// Build a summary from repository data, skipping validation.
    pub(crate) fn for_repository(
        id: Uuid,
        conversation_id: Uuid,
        upto_turn_id: Uuid,
        text: String,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            conversation_id,
            upto_turn_id,
            text,
            created_at,
        }
    }
}
