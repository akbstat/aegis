//! # agent crate
//!
//! Workspace library storing the conversation between a user and a
//! model, the LLM credentials the application calls a model with, the
//! custom agents the application initialises an agent from, and the
//! register of the tools the client apps offer.
//!
//! Layered architecture:
//!
//! - `domain` — the conversation tree, the credential, the custom
//!   agent, the registered tool, and the invariants they enforce. No
//!   I/O.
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
//!     CustomAgentRepo, CustomAgentServiceImpl, RegisteredToolRepo, RegisteredToolServiceImpl,
//! };
//! ```

pub mod adapter;
pub mod domain;
pub mod usecase;

pub use adapter::{
    AgentMissionAttemptRepo, AgentMissionRepo, AgentMissionServiceImpl, ConversationRepo,
    ConversationServiceImpl, CredentialRepo, CredentialServiceImpl, CustomAgentRepo,
    CustomAgentServiceImpl, ProjectLookupImpl, RegisteredToolRepo, RegisteredToolServiceImpl,
};
pub use domain::{
    AgentMission, AgentMissionAttempt, AgentMissionAttemptRepository, AgentMissionKind,
    AgentMissionRepository, Conversation, ConversationRepository, Credential, CredentialRepository,
    CredentialUpdate, CustomAgent, CustomAgentRepository, CustomAgentUpdate, DomainError,
    NewAgentMission, NewAgentMissionAttempt, NewAgentTurn, NewBatchedAgentMission, NewConversation,
    NewCredential, NewCustomAgent, NewForkedTurn, NewPart, NewRegisteredTool, NewSummary,
    NewUserTurn, Part, PartKind, ProjectLookup, RegisteredTool, RegisteredToolRepository,
    RegisteredToolUpdate, SYSTEM_OWNER, Summary, Turn, TurnRole,
};
pub use usecase::{
    AgentMissionUsecase, ConversationUsecase, CredentialUsecase, CustomAgentUsecase,
    DEFAULT_CONVERSATION_TITLE, DEFAULT_SYSTEM_PROMPT, RegisteredToolUsecase, UsecaseError,
};
