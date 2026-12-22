//! Row structs bridging the database and the domain.

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

use crate::domain::{
    AgentMission, AgentMissionAttempt, AgentMissionKind, Conversation, Credential, CustomAgent,
    DomainError, Part, PartKind, RegisteredTool, Summary, Turn, TurnRole,
};

/// A row of the `agent_conversations` table.
#[derive(Clone, FromRow)]
pub struct ConversationRow {
    pub id: Uuid,
    pub owner_code: String,
    pub title: String,
    pub current_leaf_turn_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TryFrom<ConversationRow> for Conversation {
    type Error = DomainError;

    fn try_from(row: ConversationRow) -> Result<Self, Self::Error> {
        Ok(Conversation::for_repository(
            row.id,
            row.owner_code,
            row.title,
            row.current_leaf_turn_id,
            row.created_at,
            row.updated_at,
        ))
    }
}

/// A row of the `agent_turns` table.
#[derive(Clone, FromRow)]
pub struct TurnRow {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub parent_turn_id: Option<Uuid>,
    pub role: String,
    pub created_at: DateTime<Utc>,
}

impl TryFrom<TurnRow> for Turn {
    type Error = DomainError;

    fn try_from(row: TurnRow) -> Result<Self, Self::Error> {
        let role = TurnRole::try_from(row.role.as_str())?;
        Ok(Turn::for_repository(
            row.id,
            row.conversation_id,
            row.parent_turn_id,
            role,
            row.created_at,
            Vec::new(),
        ))
    }
}

/// A row of the `agent_parts` table.
#[derive(Clone, FromRow)]
pub struct PartRow {
    pub id: Uuid,
    pub turn_id: Uuid,
    pub ordinal: i32,
    pub kind: String,
    pub text: Option<String>,
    pub data: Option<Value>,
}

impl TryFrom<PartRow> for Part {
    type Error = DomainError;

    fn try_from(row: PartRow) -> Result<Self, Self::Error> {
        let kind = PartKind::try_from(row.kind.as_str())?;
        Ok(Part::for_repository(
            row.id,
            row.ordinal,
            kind,
            row.text,
            row.data,
        ))
    }
}

/// A row of the `agent_summaries` table.
#[derive(Clone, FromRow)]
pub struct SummaryRow {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub upto_turn_id: Uuid,
    pub text: String,
    pub created_at: DateTime<Utc>,
}

impl TryFrom<SummaryRow> for Summary {
    type Error = DomainError;

    fn try_from(row: SummaryRow) -> Result<Self, Self::Error> {
        Ok(Summary::for_repository(
            row.id,
            row.conversation_id,
            row.upto_turn_id,
            row.text,
            row.created_at,
        ))
    }
}

/// A row of the `agent_credentials` table.
#[derive(Clone, FromRow)]
pub struct CredentialRow {
    pub id: Uuid,
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    pub model_id: String,
    pub context_window: Option<i32>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TryFrom<CredentialRow> for Credential {
    type Error = DomainError;

    fn try_from(row: CredentialRow) -> Result<Self, Self::Error> {
        Ok(Credential::for_repository(
            row.id,
            row.name,
            row.base_url,
            row.api_key,
            row.model_id,
            row.context_window,
            row.is_active,
            row.created_at,
            row.updated_at,
        ))
    }
}

/// The most recent text part on one conversation's active branch.
#[derive(FromRow)]
pub struct BranchTextRow {
    pub conversation_id: Uuid,
    pub preview: Option<String>,
}

/// A row of the `agent_custom_agents` table.
#[derive(Clone, FromRow)]
pub struct CustomAgentRow {
    pub code: String,
    pub description: String,
    pub preamble: String,
    pub tools: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TryFrom<CustomAgentRow> for CustomAgent {
    type Error = DomainError;

    fn try_from(row: CustomAgentRow) -> Result<Self, Self::Error> {
        Ok(CustomAgent::for_repository(
            row.code,
            row.description,
            row.preamble,
            row.tools,
            row.created_at,
            row.updated_at,
        ))
    }
}

/// A row of the `agent_registered_tools` table.
#[derive(Clone, FromRow)]
pub struct RegisteredToolRow {
    pub code: String,
    pub description: String,
    pub client: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TryFrom<RegisteredToolRow> for RegisteredTool {
    type Error = DomainError;

    fn try_from(row: RegisteredToolRow) -> Result<Self, Self::Error> {
        Ok(RegisteredTool::for_repository(
            row.code,
            row.description,
            row.client,
            row.created_at,
            row.updated_at,
        ))
    }
}

/// A row of the `agent_missions` table.
#[derive(Clone, FromRow)]
pub struct AgentMissionRow {
    pub id: Uuid,
    pub project_code: String,
    pub mission_kind: String,
    pub mission_code: String,
    pub mission_summary: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TryFrom<AgentMissionRow> for AgentMission {
    type Error = DomainError;

    fn try_from(row: AgentMissionRow) -> Result<Self, Self::Error> {
        // A row written out of band may carry a kind the domain does
        // not know, and it is refused rather than read as something
        // else.
        let mission_kind = AgentMissionKind::try_from(row.mission_kind.as_str())?;
        Ok(AgentMission::for_repository(
            row.id,
            row.project_code,
            mission_kind,
            row.mission_code,
            row.mission_summary,
            row.created_at,
            row.updated_at,
        ))
    }
}

/// A row of the `agent_mission_attempts` table.
#[derive(Clone, FromRow)]
pub struct AgentMissionAttemptRow {
    pub id: Uuid,
    pub agent_mission_id: Uuid,
    pub owner: String,
    pub custom_agent_code: String,
    pub conversation_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TryFrom<AgentMissionAttemptRow> for AgentMissionAttempt {
    type Error = DomainError;

    fn try_from(row: AgentMissionAttemptRow) -> Result<Self, Self::Error> {
        Ok(AgentMissionAttempt::for_repository(
            row.id,
            row.agent_mission_id,
            row.owner,
            row.custom_agent_code,
            row.conversation_id,
            row.created_at,
            row.updated_at,
        ))
    }
}
