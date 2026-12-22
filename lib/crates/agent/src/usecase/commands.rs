//! Command DTOs — what the usecases are asked to do.

use serde_json::Value;
use uuid::Uuid;

use crate::domain::{AgentMissionKind, PartKind};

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

/// Add a custom agent.
///
/// The code names the custom agent and cannot be changed afterwards.
/// The tools may be empty: a custom agent that names no tools is a
/// prompt with no capabilities.
#[derive(Debug, Clone)]
pub struct CreateCustomAgent {
    pub code: String,
    pub description: String,
    pub preamble: String,
    /// The names of the tools this custom agent may call.
    pub tools: Vec<String>,
}

/// Edit a custom agent.
///
/// Every field is optional, so only the fields that actually changed
/// need to be supplied. `tools` is a collection, so `None` leaves the
/// tools alone and `Some(vec![])` names no tools.
///
/// The code is the custom agent's identity and does not change; it is
/// here only to say which custom agent is being changed.
#[derive(Debug, Clone, Default)]
pub struct UpdateCustomAgent {
    pub code: String,
    pub description: Option<String>,
    pub preamble: Option<String>,
    pub tools: Option<Vec<String>>,
}

/// Add a registered tool.
///
/// The code names the registered tool and cannot be changed afterwards.
#[derive(Debug, Clone)]
pub struct CreateRegisteredTool {
    pub code: String,
    pub description: String,
    /// The client app that owns the tool.
    pub client: String,
}

/// Edit a registered tool.
///
/// Every field is optional, so only the fields that actually changed
/// need to be supplied.
///
/// The code is the registered tool's identity and does not change; it is
/// here only to say which registered tool is being changed.
#[derive(Debug, Clone, Default)]
pub struct UpdateRegisteredTool {
    pub code: String,
    pub description: Option<String>,
    pub client: Option<String>,
}

/// Add an agent mission: the work the agent is set to do.
///
/// The summary is not among the fields: the work has not been done
/// yet, and the account of it is written when it is.
#[derive(Debug, Clone)]
pub struct CreateAgentMission {
    pub project_code: String,
    pub mission_kind: AgentMissionKind,
    pub mission_code: String,
}

/// Create several agent missions at once.
///
/// Every agent mission in the batch shares one project and one kind,
/// and differs only in its mission code. The summary is not among the
/// fields: the work has not been done yet, and the account of it is
/// written when it is.
#[derive(Debug, Clone)]
pub struct BatchCreateAgentMissions {
    pub project_code: String,
    pub mission_kind: AgentMissionKind,
    pub mission_codes: Vec<String>,
}

/// Record an attempt: the work that has been started on an agent
/// mission.
///
/// The owner is the caller's own code, or the reserved `system` word
/// for the work the application does on its own. The conversation is
/// the one the work happens in, and the custom agent is the one it
/// runs under.
#[derive(Debug, Clone)]
pub struct CreateAgentMissionAttempt {
    pub agent_mission_id: Uuid,
    pub owner: String,
    pub custom_agent_code: String,
    pub conversation_id: Uuid,
}

/// Write the agent's account of what it did onto the agent mission.
#[derive(Debug, Clone)]
pub struct UpdateAgentMissionSummary {
    pub agent_mission_id: Uuid,
    pub mission_summary: String,
}
