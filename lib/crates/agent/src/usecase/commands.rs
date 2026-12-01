//! Command DTOs — what the usecases are asked to do.

use serde_json::Value;
use uuid::Uuid;

use crate::domain::PartKind;

/// Create a conversation.
#[derive(Debug, Clone, Default)]
pub struct CreateConversation {
    /// The system prompt. A missing or blank prompt resolves to the
    /// default.
    pub system_prompt: Option<String>,
}

/// Send a user message.
#[derive(Debug, Clone)]
pub struct SendMessage {
    /// The caller's own id for the turn it is about to render.
    /// Supplying it makes the write idempotent: a repeated id is a
    /// retry and returns the turn that already exists.
    pub turn_id: Option<Uuid>,
    pub text: String,
}

/// Record the agent's reply.
#[derive(Debug, Clone)]
pub struct RecordReply {
    /// The caller's own id for the turn it is about to render.
    pub turn_id: Option<Uuid>,
    /// The user turn this reply answers.
    pub parent_turn_id: Uuid,
    /// The parts of the reply, in order.
    pub parts: Vec<ReplyPart>,
}

/// One part of a reply.
#[derive(Debug, Clone)]
pub struct ReplyPart {
    pub kind: PartKind,
    pub text: Option<String>,
    pub data: Option<Value>,
}

/// Fork a user turn into a sibling.
#[derive(Debug, Clone)]
pub struct Fork {
    /// The caller's own id for the turn it is about to render.
    pub turn_id: Option<Uuid>,
    /// The user turn being forked.
    pub from_turn_id: Uuid,
    pub text: String,
}

/// Switch to another branch.
#[derive(Debug, Clone)]
pub struct SwitchBranch {
    pub leaf_turn_id: Uuid,
}

/// Change the system prompt.
#[derive(Debug, Clone, Default)]
pub struct SetSystemPrompt {
    /// A missing prompt leaves the stored one alone; a blank prompt
    /// resolves to the default.
    pub system_prompt: Option<String>,
}

/// Store a summary.
#[derive(Debug, Clone)]
pub struct CreateSummary {
    /// The turn the summary covers through.
    pub upto_turn_id: Uuid,
    pub text: String,
}

/// Add a credential.
#[derive(Debug, Clone)]
pub struct CreateCredential {
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    pub model_id: String,
    pub context_window: Option<i32>,
}

/// Edit a credential.
#[derive(Debug, Clone, Default)]
pub struct UpdateCredential {
    pub name: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub model_id: Option<String>,
    /// `Some(None)` clears the window; `None` leaves it alone.
    pub context_window: Option<Option<i32>>,
}
