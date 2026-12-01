//! Agent HTTP feature module.
//!
//! Mounts every method on the `apis::agent` ports under
//! `/api/agent/*`. Each handler is a thin adapter over
//! [`crate::transport::http::dto`] and the apis DTOs.

pub mod handlers;
pub mod router;
