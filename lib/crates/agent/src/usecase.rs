//! The usecase layer: orchestration of the domain ports.

pub mod authority;
pub mod commands;
pub mod conversation_usecase;
pub mod credential_usecase;
pub mod custom_agent_usecase;
pub mod error;
pub mod views;

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;

pub use commands::{
    CreateConversation, CreateCredential, CreateCustomAgent, CreateSummary, Fork, RecordReply,
    ReplyPart, SendMessage, SetSystemPrompt, SwitchBranch, UpdateCredential, UpdateCustomAgent,
};
pub use conversation_usecase::{
    ConversationUsecase, DEFAULT_CONVERSATION_TITLE, DEFAULT_SYSTEM_PROMPT,
};
pub use credential_usecase::CredentialUsecase;
pub use custom_agent_usecase::CustomAgentUsecase;
pub use error::UsecaseError;
pub use views::{
    ConversationSummaryView, ConversationView, CredentialView, CustomAgentView, PartView,
    SummaryView, TurnView,
};
