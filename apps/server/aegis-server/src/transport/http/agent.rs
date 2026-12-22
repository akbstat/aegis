//! Agent HTTP feature module.
//!
//! Mounts every method on the `apis::agent` ports under
//! `/api/agent/*`. Each handler is a thin adapter over
//! [`crate::transport::http::dto`] and the apis DTOs.
//!
//! The agent crate's resources each take a segment of their own —
//! `conversations`, `credentials`, `custom-agents`,
//! `registered-tools` and `agent-missions`. The agent mission keeps
//! its own handlers and its own router, and the namespace's router
//! nests them, the way [`crate::transport::http::auth`] nests its
//! user-credential resource.

pub mod agent_mission;
pub mod handlers;
pub mod router;
