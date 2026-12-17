use thiserror::Error;

use super::mission_kind::MissionKind;
use super::mission_role::MissionRole;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("mission code must not be empty")]
    EmptyMissionCode,

    /// The mission code at this position in a batch is blank. The
    /// position is the only thing that can identify the offending
    /// entry — a blank code names nothing.
    #[error("mission code at position {0} must not be empty")]
    EmptyMissionCodeAtPosition(usize),

    /// A batch was asked for with no mission codes at all.
    #[error("mission batch must not be empty")]
    EmptyMissionBatch,

    #[error("user code must not be empty")]
    EmptyUserCode,

    #[error("unknown mission kind: {0}")]
    UnknownMissionKind(String),

    #[error("unknown mission role: {0}")]
    UnknownMissionRole(String),

    #[error("mission not found")]
    NotFound,

    #[error("assignee not found")]
    AssigneeNotFound,

    #[error("mission issue not found")]
    MissionIssueNotFound,

    #[error("project not found: {0}")]
    ProjectNotFound(String),

    #[error("user not found: {0}")]
    UserNotFound(String),

    #[error("mission already exists for {project_code}/{mission_kind:?}/{mission_code}")]
    DuplicateMission {
        project_code: String,
        mission_kind: MissionKind,
        mission_code: String,
    },

    #[error("assignee already exists for mission {mission_id}/{user_code}/{role:?}")]
    DuplicateAssignee {
        mission_id: i64,
        user_code: String,
        role: MissionRole,
    },

    #[error("issue description must not be empty")]
    EmptyIssueDescription,

    #[error("issue issuer must not be empty")]
    EmptyIssueIssuer,

    #[error("comment content must not be empty")]
    EmptyCommentContent,

    #[error("agent note content must not be empty")]
    EmptyAgentNoteContent,

    #[error("mission agent note not found")]
    AgentNoteNotFound,

    #[error("repository error: {0}")]
    Repository(String),
}
