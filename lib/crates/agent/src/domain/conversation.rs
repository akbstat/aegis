//! The conversation — the root of the turn tree.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::DomainError;

/// A conversation and the branch it is currently on.
///
/// `current_leaf_turn_id` names the leaf of the *active branch*: the
/// root-to-leaf path that new messages continue from. A conversation
/// with no messages yet has the system turn as its leaf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversation {
    pub id: Uuid,
    /// The code of the user who owns the conversation. There is no
    /// foreign key: the `users` table belongs to another crate, and
    /// the owner always comes from the authenticated principal rather
    /// than from a request.
    pub owner_code: String,
    pub title: String,
    pub current_leaf_turn_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Conversation {
    /// Build a conversation, rejecting a blank owner code or title.
    pub fn new(
        id: Uuid,
        owner_code: String,
        title: String,
        current_leaf_turn_id: Option<Uuid>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if owner_code.trim().is_empty() {
            return Err(DomainError::EmptyText);
        }
        if title.trim().is_empty() {
            return Err(DomainError::EmptyName);
        }
        Ok(Self {
            id,
            owner_code,
            title,
            current_leaf_turn_id,
            created_at,
            updated_at,
        })
    }

    /// Build a conversation from repository data, skipping validation.
    pub(crate) fn for_repository(
        id: Uuid,
        owner_code: String,
        title: String,
        current_leaf_turn_id: Option<Uuid>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            owner_code,
            title,
            current_leaf_turn_id,
            created_at,
            updated_at,
        }
    }
}
