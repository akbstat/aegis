//! The usecase layer: orchestration of the domain ports.

pub mod agent_mission_usecase;
pub mod authority;
pub mod commands;
pub mod conversation_usecase;
pub mod credential_usecase;
pub mod custom_agent_usecase;
pub mod error;
pub mod registered_tool_usecase;
pub mod views;

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;

pub use agent_mission_usecase::AgentMissionUsecase;
pub use commands::{
    BatchCreateAgentMissions, CreateAgentMission, CreateAgentMissionAttempt, CreateConversation,
    CreateCredential, CreateCustomAgent, CreateRegisteredTool, CreateSummary, Fork, RecordReply,
    ReplyPart, SendMessage, SetSystemPrompt, SwitchBranch, UpdateAgentMissionSummary,
    UpdateCredential, UpdateCustomAgent, UpdateRegisteredTool,
};
pub use conversation_usecase::{
    ConversationUsecase, DEFAULT_CONVERSATION_TITLE, DEFAULT_SYSTEM_PROMPT,
};
pub use credential_usecase::CredentialUsecase;
pub use custom_agent_usecase::CustomAgentUsecase;
pub use error::UsecaseError;
pub use registered_tool_usecase::RegisteredToolUsecase;
pub use views::{
    AgentMissionAttemptView, AgentMissionView, ConversationSummaryView, ConversationView,
    CredentialView, CustomAgentView, PartView, RegisteredToolView, SummaryView, TurnView,
};
