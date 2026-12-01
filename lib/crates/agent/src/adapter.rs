//! The adapter layer: concrete implementations of the domain ports.

pub mod facade;
pub mod persistence;

pub use facade::{ConversationServiceImpl, CredentialServiceImpl};
pub use persistence::postgres::{ConversationRepo, CredentialRepo};
