//! Turns and parts — the nodes of the conversation tree.

use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use super::DomainError;

/// Role of a turn in the conversation tree.
///
/// The tree alternates strictly `user → agent → user → agent`, and
/// every conversation is rooted in a single `system` turn that holds
/// the system prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TurnRole {
    User,
    Agent,
    System,
}

impl TurnRole {
    /// Stable wire code. New roles land here.
    pub fn as_str(&self) -> &'static str {
        match self {
            TurnRole::User => "user",
            TurnRole::Agent => "agent",
            TurnRole::System => "system",
        }
    }
}

impl TryFrom<&str> for TurnRole {
    type Error = DomainError;

    fn try_from(value: &str) -> Result<Self, DomainError> {
        match value {
            "user" => Ok(TurnRole::User),
            "agent" => Ok(TurnRole::Agent),
            "system" => Ok(TurnRole::System),
            other => Err(DomainError::Repository(format!(
                "invalid turn role: {other}"
            ))),
        }
    }
}

/// Kind of a part within a turn.
///
/// A turn is read as a whole set of parts. Prose kinds carry `text`;
/// structured kinds carry `data`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartKind {
    Text,
    Reasoning,
    ToolCall,
    ToolResult,
    Error,
}

impl PartKind {
    /// Stable wire code. New kinds land here.
    pub fn as_str(&self) -> &'static str {
        match self {
            PartKind::Text => "text",
            PartKind::Reasoning => "reasoning",
            PartKind::ToolCall => "tool_call",
            PartKind::ToolResult => "tool_result",
            PartKind::Error => "error",
        }
    }

    /// Whether a part of this kind carries prose in `text` rather
    /// than a structured payload in `data`.
    pub fn is_prose(&self) -> bool {
        matches!(self, PartKind::Text | PartKind::Reasoning)
    }
}

impl TryFrom<&str> for PartKind {
    type Error = DomainError;

    fn try_from(value: &str) -> Result<Self, DomainError> {
        match value {
            "text" => Ok(PartKind::Text),
            "reasoning" => Ok(PartKind::Reasoning),
            "tool_call" => Ok(PartKind::ToolCall),
            "tool_result" => Ok(PartKind::ToolResult),
            "error" => Ok(PartKind::Error),
            other => Err(DomainError::Repository(format!(
                "invalid part kind: {other}"
            ))),
        }
    }
}

/// One ordered component of a turn.
///
/// Exactly one of `text` and `data` is populated: `text` for the
/// prose kinds, `data` for the structured ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub id: Uuid,
    pub ordinal: i32,
    pub kind: PartKind,
    pub text: Option<String>,
    pub data: Option<Value>,
}

impl Part {
    /// Build a part, enforcing the text-or-data rule.
    ///
    /// A prose part must carry text and no data; a structured part
    /// must carry data and no text. The rule is checked here so it
    /// cannot be written into the tree by an invalid path.
    pub fn new(
        id: Uuid,
        ordinal: i32,
        kind: PartKind,
        text: Option<String>,
        data: Option<Value>,
    ) -> Result<Self, DomainError> {
        if kind.is_prose() {
            if text.as_deref().map(str::trim).unwrap_or("").is_empty() {
                return Err(DomainError::EmptyText);
            }
            if data.is_some() {
                return Err(DomainError::Repository(
                    "a prose part must not carry data".to_string(),
                ));
            }
        } else {
            if data.is_none() {
                return Err(DomainError::Repository(
                    "a structured part must carry data".to_string(),
                ));
            }
            if text.is_some() {
                return Err(DomainError::Repository(
                    "a structured part must not carry text".to_string(),
                ));
            }
        }
        Ok(Self {
            id,
            ordinal,
            kind,
            text,
            data,
        })
    }

    /// Build a part from repository data, skipping validation.
    pub(crate) fn for_repository(
        id: Uuid,
        ordinal: i32,
        kind: PartKind,
        text: Option<String>,
        data: Option<Value>,
    ) -> Self {
        Self {
            id,
            ordinal,
            kind,
            text,
            data,
        }
    }
}

/// One node in the conversation tree.
///
/// `parent_turn_id` is `None` only for the system turn, which is the
/// root of the tree. A turn's model id is a *snapshot* of the model
/// that produced it, taken when the turn was made — it is `None`
/// when no credential was active at that moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub parent_turn_id: Option<Uuid>,
    pub role: TurnRole,
    pub model_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub parts: Vec<Part>,
}

impl Turn {
    /// Build a turn, enforcing the tree's structural rules.
    ///
    /// Only the system turn may be a root; every other turn hangs
    /// off a parent.
    pub fn new(
        id: Uuid,
        conversation_id: Uuid,
        parent_turn_id: Option<Uuid>,
        role: TurnRole,
        model_id: Option<String>,
        created_at: DateTime<Utc>,
        parts: Vec<Part>,
    ) -> Result<Self, DomainError> {
        if role == TurnRole::System && parent_turn_id.is_some() {
            return Err(DomainError::Repository(
                "the system turn is the root and has no parent".to_string(),
            ));
        }
        if role != TurnRole::System && parent_turn_id.is_none() {
            return Err(DomainError::Repository(
                "only the system turn may be a root".to_string(),
            ));
        }
        Ok(Self {
            id,
            conversation_id,
            parent_turn_id,
            role,
            model_id,
            created_at,
            parts,
        })
    }

    /// Build a turn from repository data, skipping validation.
    pub(crate) fn for_repository(
        id: Uuid,
        conversation_id: Uuid,
        parent_turn_id: Option<Uuid>,
        role: TurnRole,
        model_id: Option<String>,
        created_at: DateTime<Utc>,
        parts: Vec<Part>,
    ) -> Self {
        Self {
            id,
            conversation_id,
            parent_turn_id,
            role,
            model_id,
            created_at,
            parts,
        }
    }

    /// The last prose part of this turn, if it has one.
    ///
    /// The *last* text part is the one that says what was said —
    /// an agent turn may end with a tool call, and the text before
    /// it is what the user read.
    pub fn last_text(&self) -> Option<&str> {
        self.parts
            .iter()
            .rev()
            .find(|part| part.kind == PartKind::Text)
            .and_then(|part| part.text.as_deref())
    }
}
