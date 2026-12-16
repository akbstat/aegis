use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::error::DomainError;

/// An agent's working note on a mission: what the agent did on the
/// mission, and why it decided to do it that way.
///
/// The note names the **conversation** the agent worked in — the
/// conversation that produced it. The conversation records its own
/// owner, so the note does not repeat it: the person whose session ran
/// the agent is the person who owns the conversation it ran in.
///
/// The conversation identifier is written once at creation and is never
/// rewritten; editing a note changes its `content` only (see
/// `MissionAgentNoteUsecase::update_agent_note`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissionAgentNote {
    pub id: i64,
    pub mission_id: i64,
    /// The identifier of the conversation the agent worked in. The
    /// mission crate treats it as opaque: it does not check that the
    /// conversation exists, and it does not read the conversation's
    /// owner back onto the note.
    pub conversation_id: Uuid,
    pub content: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl MissionAgentNote {
    /// Validating constructor used by tests and any in-crate path
    /// that builds from raw inputs. Empty `content` is rejected here.
    ///
    /// The conversation identifier is not checked: a UUID cannot be
    /// blank, and this crate guards no UUID anywhere.
    pub fn new(
        id: i64,
        mission_id: i64,
        conversation_id: Uuid,
        content: String,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if content.trim().is_empty() {
            return Err(DomainError::EmptyAgentNoteContent);
        }
        Ok(Self {
            id,
            mission_id,
            conversation_id,
            content,
            created_at,
            updated_at,
        })
    }

    /// Bypasses validation. Reserved for the adapter row bridge.
    #[allow(dead_code)]
    pub(crate) fn for_repository(
        id: i64,
        mission_id: i64,
        conversation_id: Uuid,
        content: String,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            mission_id,
            conversation_id,
            content,
            created_at,
            updated_at,
        }
    }
}
