//! The adapter layer: concrete implementations of the domain ports.

pub mod facade;
pub mod persistence;

pub use facade::{
    ConversationServiceImpl, CredentialServiceImpl, CustomAgentServiceImpl,
    RegisteredToolServiceImpl,
};
pub use persistence::postgres::{
    ConversationRepo, CredentialRepo, CustomAgentRepo, RegisteredToolRepo,
};
