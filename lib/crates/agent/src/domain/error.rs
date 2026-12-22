//! Domain-level failures.
//!
//! These are the invariants the tree and the credential set enforce.
//! The usecase wraps them in a `UsecaseError`; the adapter maps them
//! onto the apis error surface.

use thiserror::Error;
use uuid::Uuid;

use super::agent_mission_kind::AgentMissionKind;

/// Every way a domain invariant can be broken.
#[derive(Debug, Error)]
pub enum DomainError {
    #[error("text must not be empty")]
    EmptyText,

    #[error("name must not be empty")]
    EmptyName,

    #[error("base url must not be empty")]
    EmptyBaseUrl,

    #[error("api key must not be empty")]
    EmptyApiKey,

    #[error("model id must not be empty")]
    EmptyModelId,

    #[error("conversation not found")]
    ConversationNotFound,

    /// The row the driver asked for is gone. The more specific
    /// variants below name *what* was not found; this one is the
    /// driver's own "no rows" case.
    #[error("not found")]
    NotFound,

    #[error("turn not found")]
    TurnNotFound,

    #[error("credential not found")]
    CredentialNotFound,

    #[error("no active credential")]
    NoActiveCredential,

    #[error("credential name already exists: {0}")]
    DuplicateName(String),

    #[error("custom agent code must not be empty")]
    EmptyCode,

    #[error("custom agent description must not be empty")]
    EmptyDescription,

    #[error("custom agent preamble must not be empty")]
    EmptyPreamble,

    #[error("custom agent not found")]
    CustomAgentNotFound,

    #[error("custom agent code already exists: {0}")]
    DuplicateCode(String),

    #[error("registered tool code must not be empty")]
    EmptyRegisteredToolCode,

    #[error("registered tool description must not be empty")]
    EmptyRegisteredToolDescription,

    #[error("registered tool client must not be empty")]
    EmptyRegisteredToolClient,

    #[error("registered tool not found")]
    RegisteredToolNotFound,

    #[error("registered tool code already exists: {0}")]
    DuplicateRegisteredToolCode(String),

    #[error("the turn does not belong to the conversation")]
    TurnNotInConversation,

    #[error("only a user turn can be forked")]
    NotAUserTurn,

    #[error("the first message of a conversation cannot be forked")]
    CannotForkFirstMessage,

    #[error("a summary already covers this point")]
    DuplicateSummary,

    #[error("project code must not be empty")]
    EmptyProjectCode,

    #[error("mission code must not be empty")]
    EmptyMissionCode,

    /// The mission code at this position in a batch is blank. The
    /// position is the only thing that can identify the offending
    /// entry — a blank code names nothing.
    #[error("mission code at position {0} must not be empty")]
    EmptyMissionCodeAtPosition(usize),

    /// A batch was asked for with no mission codes at all.
    #[error("agent mission batch must not be empty")]
    EmptyMissionBatch,

    #[error("mission summary must not be empty")]
    EmptyMissionSummary,

    #[error("unknown agent mission kind: {0}")]
    UnknownAgentMissionKind(String),

    #[error("agent mission not found")]
    AgentMissionNotFound,

    #[error("agent mission attempt not found")]
    AgentMissionAttemptNotFound,

    #[error("agent mission owner must not be empty")]
    EmptyOwner,

    #[error("an agent mission attempt already exists for {agent_mission_id}/{owner}")]
    DuplicateAgentMissionAttempt {
        agent_mission_id: Uuid,
        owner: String,
    },

    #[error("agent mission already exists for {project_code}/{mission_kind}/{mission_code}")]
    DuplicateAgentMission {
        project_code: String,
        mission_kind: AgentMissionKind,
        mission_code: String,
    },

    #[error("project not found: {0}")]
    ProjectNotFound(String),

    #[error("repository error: {0}")]
    Repository(String),
}
