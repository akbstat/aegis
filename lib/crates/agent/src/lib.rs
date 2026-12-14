//! # agent crate
//!
//! Workspace library storing the conversation between a user and a
//! model, the LLM credentials the application calls a model with, and
//! the custom agents the application initialises an agent from.
//!
//! Layered architecture:
//!
//! - `domain` — the conversation tree, the credential, the custom
//!   agent, and the invariants they enforce. No I/O.
//! - `usecase` — orchestrates the ports and applies the rules that
//!   span aggregates: which turns a fork hangs off, who may write a
//!   credential, what a conversation's preview says.
//! - `adapter` — concrete implementations:
//!   - `adapter::persistence::postgres` — the `*Repo` adapters
//!     (SQLx runtime API).
//!   - `adapter::facade::internal` — adapts the usecases to the
//!     `apis::agent` ports.
//!
//! ```text
//! use agent::{
//!     ConversationRepo, ConversationServiceImpl, CredentialRepo, CredentialServiceImpl,
//!     CustomAgentRepo, CustomAgentServiceImpl,
//! };
//! ```

pub mod adapter;
pub mod domain;
pub mod usecase;

pub use adapter::{
    ConversationRepo, ConversationServiceImpl, CredentialRepo, CredentialServiceImpl,
    CustomAgentRepo, CustomAgentServiceImpl,
};
pub use domain::{
    Conversation, ConversationRepository, Credential, CredentialRepository, CredentialUpdate,
    CustomAgent, CustomAgentRepository, CustomAgentUpdate, DomainError, NewAgentTurn,
    NewConversation, NewCredential, NewCustomAgent, NewForkedTurn, NewPart, NewSummary,
    NewUserTurn, Part, PartKind, Summary, Turn, TurnRole,
};
pub use usecase::{
    ConversationUsecase, CredentialUsecase, CustomAgentUsecase, DEFAULT_CONVERSATION_TITLE,
    DEFAULT_SYSTEM_PROMPT, UsecaseError,
};
