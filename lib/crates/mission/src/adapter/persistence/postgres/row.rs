use std::convert::TryFrom;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use sqlx::types::Json;
use uuid::Uuid;

use crate::domain::{
    Assignee, DomainError, IssueComment, IssueState, Mission, MissionAgentNote, MissionIssue,
    MissionKind, MissionRole,
};

/// Raw row from `missions`. `mission_kind` is read as TEXT and
/// parsed via `MissionKind::from_str` so the DB CHECK is the
/// belt-and-braces against out-of-band inserts.
#[derive(FromRow)]
pub(crate) struct MissionRow {
    pub id: i64,
    pub project_code: String,
    pub mission_kind: String,
    pub mission_code: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Raw row from `assignees`. `role` is read as TEXT and parsed
/// via `MissionRole::from_str`.
#[derive(FromRow)]
pub(crate) struct AssigneeRow {
    pub id: i64,
    pub mission_id: i64,
    pub user_code: String,
    pub role: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Raw row from `mission_issues`. `state` is read as TEXT and
/// parsed via `IssueState::from_str`; `comments` is read as
/// jsonb and decoded into `Vec<IssueComment>` so the row bridge
/// is a single column deserialise.
#[derive(FromRow)]
pub(crate) struct IssueRow {
    pub id: i64,
    pub mission_id: i64,
    pub target_item: Option<String>,
    pub issuer: String,
    pub description: String,
    pub state: String,
    pub comments: Json<Vec<IssueComment>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TryFrom<(MissionRow, Vec<AssigneeRow>)> for Mission {
    type Error = DomainError;
    fn try_from((row, assignees): (MissionRow, Vec<AssigneeRow>)) -> Result<Self, Self::Error> {
        let mission_kind = MissionKind::from_str(&row.mission_kind)?;
        let assignees = assignees
            .into_iter()
            .map(Assignee::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Mission::for_repository(
            row.id,
            row.project_code,
            mission_kind,
            row.mission_code,
            assignees,
            row.created_at,
            row.updated_at,
        ))
    }
}

impl TryFrom<AssigneeRow> for Assignee {
    type Error = DomainError;
    fn try_from(row: AssigneeRow) -> Result<Self, Self::Error> {
        let role = MissionRole::from_str(&row.role)?;
        Ok(Assignee::for_repository(
            row.id,
            row.user_code,
            role,
            row.created_at,
            row.updated_at,
        ))
    }
}

impl TryFrom<IssueRow> for MissionIssue {
    type Error = DomainError;
    fn try_from(row: IssueRow) -> Result<Self, Self::Error> {
        let state = IssueState::from_str(&row.state)?;
        Ok(MissionIssue::for_repository(
            row.id,
            row.mission_id,
            row.target_item,
            row.issuer,
            row.description,
            state,
            row.comments.0,
            row.created_at,
            row.updated_at,
        ))
    }
}

/// Raw row from `mission_agent_notes`. Every column is plain text, a
/// UUID or a timestamp, so the bridge is a straight copy.
#[derive(FromRow)]
pub(crate) struct AgentNoteRow {
    pub id: i64,
    pub mission_id: i64,
    pub conversation_id: Uuid,
    pub content: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TryFrom<AgentNoteRow> for MissionAgentNote {
    type Error = DomainError;
    fn try_from(row: AgentNoteRow) -> Result<Self, Self::Error> {
        Ok(MissionAgentNote::for_repository(
            row.id,
            row.mission_id,
            row.conversation_id,
            row.content,
            row.created_at,
            row.updated_at,
        ))
    }
}
