//! Agent mission HTTP feature module.
//!
//! Mounts every method on the `apis::agent::AgentMissionService` port
//! under `/api/agent-mission/*`. Each handler is a thin adapter over
//! [`crate::transport::http::dto`] and the apis DTOs.

pub mod handlers;
pub mod router;
