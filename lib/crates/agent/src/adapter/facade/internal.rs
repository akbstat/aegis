//! Outbound-port adapters that sit on top of the usecase.
//!
//! Today only the `ConversationServiceImpl`, the
//! `CredentialServiceImpl`, the `CustomAgentServiceImpl` and the
//! `RegisteredToolServiceImpl` live here. The adapters are generic over
//! the repository ports, so the same impl serves every storage backend.

mod service;

#[cfg(test)]
mod tests;

pub use service::{
    AgentMissionServiceImpl, ConversationServiceImpl, CredentialServiceImpl,
    CustomAgentServiceImpl, RegisteredToolServiceImpl,
};
