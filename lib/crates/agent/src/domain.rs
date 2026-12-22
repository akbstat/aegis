//! The domain layer: pure types, invariants and ports.
//!
//! No I/O lives here — no `sqlx`, no `tokio`. The tree rules (which
//! turn a fork hangs off, which summaries are valid for a branch) are
//! expressed as pure functions over the turns, so they can be tested
//! without a database.

mod agent_mission;
mod agent_mission_attempt;
mod agent_mission_kind;
mod agent_mission_lookup;
mod conversation;
mod credential;
mod custom_agent;
mod error;
mod project_lookup;
mod registered_tool;
mod repository;
mod summary;
mod tree;
mod turn;

#[cfg(test)]
mod tests;

pub use agent_mission::AgentMission;
pub use agent_mission_attempt::{AgentMissionAttempt, SYSTEM_OWNER};
pub use agent_mission_kind::AgentMissionKind;
pub use agent_mission_lookup::{
    AgentMissionAttemptRepository, AgentMissionRepository, NewAgentMission, NewAgentMissionAttempt,
    NewBatchedAgentMission,
};
pub use conversation::Conversation;
pub use credential::Credential;
pub use custom_agent::CustomAgent;
pub use error::DomainError;
pub use project_lookup::ProjectLookup;
pub use registered_tool::RegisteredTool;
pub use repository::{
    ConversationRepository, CredentialRepository, CredentialUpdate, CustomAgentRepository,
    CustomAgentUpdate, NewAgentTurn, NewConversation, NewCredential, NewCustomAgent, NewForkedTurn,
    NewPart, NewRegisteredTool, NewSummary, NewUserTurn, RegisteredToolRepository,
    RegisteredToolUpdate,
};
pub use summary::Summary;
pub use tree::{
    PREVIEW_MAX_CHARS, TITLE_MAX_CHARS, active_path, branch_text, preview, summaries_for_path,
    truncate,
};
pub use turn::{Part, PartKind, Turn, TurnRole};
