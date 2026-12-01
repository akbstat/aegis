//! The credential — one LLM service the application can call.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::DomainError;

/// One LLM service's name, endpoint, API key and model.
///
/// A credential serves exactly one model: the model id is part of the
/// credential rather than a separate catalogue row, so switching the
/// application to a different model means activating a different
/// credential.
///
/// The credentials are shared by the whole application — they belong
/// to no user — and at most one is active at a time.
#[derive(Clone, PartialEq, Eq)]
pub struct Credential {
    pub id: Uuid,
    pub name: String,
    pub base_url: String,
    /// The API key. `pub(crate)` so it cannot be read outside the
    /// crate, and redacted in the `Debug` impl below.
    pub(crate) api_key: String,
    pub model_id: String,
    /// Tokens the model holds at once. `None` when it has not been
    /// measured; the application then assumes a conservative window
    /// rather than none.
    pub context_window: Option<i32>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Hand-rolled `Debug` impl that omits the API key.
///
/// The key is a secret: it is written to the log file by nothing, and
/// printed by nothing. Every other field is safe to log.
impl std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credential")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("base_url", &self.base_url)
            .field("api_key", &"[redacted]")
            .field("model_id", &self.model_id)
            .field("context_window", &self.context_window)
            .field("is_active", &self.is_active)
            .field("created_at", &self.created_at)
            .field("updated_at", &self.updated_at)
            .finish()
    }
}

impl Credential {
    /// Build a credential, rejecting blank fields.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: Uuid,
        name: String,
        base_url: String,
        api_key: String,
        model_id: String,
        context_window: Option<i32>,
        is_active: bool,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if name.trim().is_empty() {
            return Err(DomainError::EmptyName);
        }
        if base_url.trim().is_empty() {
            return Err(DomainError::EmptyBaseUrl);
        }
        if api_key.trim().is_empty() {
            return Err(DomainError::EmptyApiKey);
        }
        if model_id.trim().is_empty() {
            return Err(DomainError::EmptyModelId);
        }
        Ok(Self {
            id,
            name,
            base_url,
            api_key,
            model_id,
            context_window,
            is_active,
            created_at,
            updated_at,
        })
    }

    /// Build a credential from repository data, skipping validation.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn for_repository(
        id: Uuid,
        name: String,
        base_url: String,
        api_key: String,
        model_id: String,
        context_window: Option<i32>,
        is_active: bool,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            name,
            base_url,
            api_key,
            model_id,
            context_window,
            is_active,
            created_at,
            updated_at,
        }
    }
}
