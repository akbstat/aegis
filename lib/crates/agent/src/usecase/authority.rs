//! The rules about who may act.
//!
//! The application holds resources that belong to no user — the LLM
//! credentials, the custom agents — and writing one requires the
//! admin or root role. The rule lives here rather than in the
//! transport layer, so it is one unit-tested fact instead of a line
//! in each handler. See ADR 0003.

use apis::agent::Actor;
use apis::user::Role;

use crate::usecase::error::UsecaseError;

/// Accept only `Root` or `Admin` callers. Other roles — including
/// `General` — receive a refusal, which the transport renders as
/// `403 forbidden`.
pub(crate) fn require_admin_or_root(actor: &Actor) -> Result<(), UsecaseError> {
    match actor.role {
        Role::Root | Role::Admin => Ok(()),
        Role::General => Err(UsecaseError::Forbidden),
    }
}
