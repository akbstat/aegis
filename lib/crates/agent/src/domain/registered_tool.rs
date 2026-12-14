//! The registered tool — a record of a tool one client app registered.

use chrono::{DateTime, Utc};

use super::DomainError;

/// A record of a tool one client app registered.
///
/// A registered tool carries the code the model calls the tool by, the
/// description the model reads to decide whether to call it, and the
/// client app that owns it. It has no identifier but its code: the
/// code names it, and nothing else does, and it does not change.
///
/// It is a record of a capability, not the capability. The tool's body
/// is a closure in the client app and never travels; the description
/// does travel, and the client app that owns the tool is its producer.
/// So the register is where the description is kept: the client app that
/// can change the tool is the one that writes it here. The desktop
/// carries its own copy of the description until it reads the register,
/// and that copy is the duplicate.
///
/// The registered tools are shared by the whole application: they belong
/// to no user. Writing one requires the admin or root role; reading one
/// is open to every authenticated caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredTool {
    pub code: String,
    pub description: String,
    /// The client app that owns the tool.
    pub client: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl RegisteredTool {
    /// Build a registered tool, rejecting a blank code, description or
    /// client.
    pub fn new(
        code: String,
        description: String,
        client: String,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if code.trim().is_empty() {
            return Err(DomainError::EmptyRegisteredToolCode);
        }
        if description.trim().is_empty() {
            return Err(DomainError::EmptyRegisteredToolDescription);
        }
        if client.trim().is_empty() {
            return Err(DomainError::EmptyRegisteredToolClient);
        }
        Ok(Self {
            code,
            description,
            client,
            created_at,
            updated_at,
        })
    }

    /// Build a registered tool from repository data, skipping
    /// validation.
    pub(crate) fn for_repository(
        code: String,
        description: String,
        client: String,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            code,
            description,
            client,
            created_at,
            updated_at,
        }
    }
}
