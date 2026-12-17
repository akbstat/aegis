use uuid::Uuid;

use crate::domain::{MissionKind, MissionRole};

#[derive(Debug, Clone)]
pub struct CreateMission {
    pub project_code: String,
    pub mission_kind: MissionKind,
    pub mission_code: String,
    pub assignees: Vec<AssigneeData>,
}

#[derive(Debug, Clone)]
pub struct AssigneeData {
    pub user_code: String,
    pub role: MissionRole,
}

/// Input to `MissionUsecase::batch_create_missions`. Every mission
/// in the batch shares one project and one kind, and differs only in
/// its mission code. A batch-created mission carries no assignee.
#[derive(Debug, Clone)]
pub struct BatchCreateMissions {
    pub project_code: String,
    pub mission_kind: MissionKind,
    pub mission_codes: Vec<String>,
}

/// Input to `MissionIssueUsecase::create_issue`. The
/// `description` is the only mutable text field after creation;
/// `target_item` is caller-supplied at creation and immutable
/// afterwards.
#[derive(Debug, Clone)]
pub struct CreateIssue {
    pub mission_id: i64,
    pub target_item: Option<String>,
    pub description: String,
}

/// Input to `MissionAgentNoteUsecase::create_agent_note`. The
/// `content` is the only mutable text field after creation; the
/// `conversation_id` names the conversation the agent worked in and is
/// written once.
#[derive(Debug, Clone)]
pub struct CreateAgentNote {
    pub mission_id: i64,
    pub conversation_id: Uuid,
    pub content: String,
}
