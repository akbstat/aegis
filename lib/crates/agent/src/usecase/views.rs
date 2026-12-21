//! View DTOs — what the usecases hand back.

use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::domain::{
    AgentMission, AgentMissionAttempt, AgentMissionKind, CustomAgent, Part, PartKind,
    RegisteredTool, Summary, Turn, TurnRole,
};

/// One ordered component of a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartView {
    pub id: Uuid,
    pub ordinal: i32,
    pub kind: PartKind,
    pub text: Option<String>,
    pub data: Option<Value>,
}

impl From<Part> for PartView {
    fn from(part: Part) -> Self {
        Self {
            id: part.id,
            ordinal: part.ordinal,
            kind: part.kind,
            text: part.text,
            data: part.data,
        }
    }
}

/// One node in the conversation tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnView {
    pub id: Uuid,
    pub parent_turn_id: Option<Uuid>,
    pub role: TurnRole,
    pub created_at: DateTime<Utc>,
    pub parts: Vec<PartView>,
}

impl From<Turn> for TurnView {
    fn from(turn: Turn) -> Self {
        Self {
            id: turn.id,
            parent_turn_id: turn.parent_turn_id,
            role: turn.role,
            created_at: turn.created_at,
            parts: turn.parts.into_iter().map(PartView::from).collect(),
        }
    }
}

/// The agent's account of the turns below a point on a branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryView {
    pub id: Uuid,
    pub upto_turn_id: Uuid,
    pub text: String,
    pub created_at: DateTime<Utc>,
}

impl From<Summary> for SummaryView {
    fn from(summary: Summary) -> Self {
        Self {
            id: summary.id,
            upto_turn_id: summary.upto_turn_id,
            text: summary.text,
            created_at: summary.created_at,
        }
    }
}

impl From<&Summary> for SummaryView {
    fn from(summary: &Summary) -> Self {
        Self {
            id: summary.id,
            upto_turn_id: summary.upto_turn_id,
            text: summary.text.clone(),
            created_at: summary.created_at,
        }
    }
}

/// A conversation as the sidebar shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationSummaryView {
    pub id: Uuid,
    pub title: String,
    /// The most recent thing said on the active branch, truncated.
    pub preview: Option<String>,
    pub current_leaf_turn_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A conversation and its whole tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationView {
    pub id: Uuid,
    pub owner_code: String,
    pub title: String,
    pub current_leaf_turn_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Every turn in the conversation — the whole tree, not only the
    /// active branch, so the client can show the other branches.
    pub turns: Vec<TurnView>,
    /// The turns of the active branch, ordered root to leaf.
    pub active_path: Vec<Uuid>,
    /// Only the summaries valid for the active branch, ordered
    /// shallowest cut first.
    pub summaries: Vec<SummaryView>,
}

/// One LLM service the application can call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialView {
    pub id: Uuid,
    pub name: String,
    pub base_url: String,
    /// The API key, disclosed only on the responses that are allowed
    /// to carry it.
    pub api_key: Option<String>,
    pub model_id: String,
    pub context_window: Option<i32>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A named, reusable configuration of the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomAgentView {
    pub code: String,
    pub description: String,
    pub preamble: String,
    /// The names of the tools this custom agent may call. An empty
    /// list is a custom agent that names no tools.
    pub tools: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<CustomAgent> for CustomAgentView {
    fn from(custom_agent: CustomAgent) -> Self {
        Self {
            code: custom_agent.code,
            description: custom_agent.description,
            preamble: custom_agent.preamble,
            tools: custom_agent.tools,
            created_at: custom_agent.created_at,
            updated_at: custom_agent.updated_at,
        }
    }
}

/// A record of a tool one client app registered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredToolView {
    pub code: String,
    pub description: String,
    /// The client app that owns the tool.
    pub client: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<RegisteredTool> for RegisteredToolView {
    fn from(registered_tool: RegisteredTool) -> Self {
        Self {
            code: registered_tool.code,
            description: registered_tool.description,
            client: registered_tool.client,
            created_at: registered_tool.created_at,
            updated_at: registered_tool.updated_at,
        }
    }
}

/// A unit of work the agent is set to do inside a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentMissionView {
    pub id: Uuid,
    pub project_code: String,
    pub mission_kind: AgentMissionKind,
    pub mission_code: String,
    /// The agent's own account of what it did on the work. `None`
    /// while the work is still to be done.
    pub mission_summary: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<AgentMission> for AgentMissionView {
    fn from(agent_mission: AgentMission) -> Self {
        Self {
            id: agent_mission.id,
            project_code: agent_mission.project_code,
            mission_kind: agent_mission.mission_kind,
            mission_code: agent_mission.mission_code,
            mission_summary: agent_mission.mission_summary,
            created_at: agent_mission.created_at,
            updated_at: agent_mission.updated_at,
        }
    }
}

/// One attempt at an agent mission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentMissionAttemptView {
    pub id: Uuid,
    /// The work being attempted.
    pub agent_mission_id: Uuid,
    /// Who owns the attempt: a user's code, or the reserved `system`
    /// word for the work the application does on its own.
    pub owner: String,
    /// The custom agent the work ran under.
    pub custom_agent_code: String,
    /// The conversation the work happened in.
    pub conversation_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<AgentMissionAttempt> for AgentMissionAttemptView {
    fn from(attempt: AgentMissionAttempt) -> Self {
        Self {
            id: attempt.id,
            agent_mission_id: attempt.agent_mission_id,
            owner: attempt.owner,
            custom_agent_code: attempt.custom_agent_code,
            conversation_id: attempt.conversation_id,
            created_at: attempt.created_at,
            updated_at: attempt.updated_at,
        }
    }
}
