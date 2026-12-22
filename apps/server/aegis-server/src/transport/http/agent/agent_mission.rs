//! Agent mission HTTP sub-resource.
//!
//! Houses the handlers that translate to / from the
//! [`apis::agent::AgentMissionService`] methods. Each handler is a
//! thin adapter over [`crate::transport::http::dto`] and the apis
//! DTOs.
//!
//! Composed into the parent `/api/agent/*` router via
//! [`crate::transport::http::agent::router`].
//!
//! Lives under `/api/agent/agent-missions` as the URL surface — the
//! agent crate's resources each take a segment of their own, and the
//! segment is the plural of the thing's name, the way `conversations`,
//! `credentials`, `custom-agents` and `registered-tools` are.

pub mod handlers;
pub mod router;

pub use router::router;
