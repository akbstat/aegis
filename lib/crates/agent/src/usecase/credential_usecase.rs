//! The credential usecase.
//!
//! The credentials are shared by the whole application. Writing one
//! — creating, editing, removing, activating or deactivating it —
//! requires the admin or root role; the rule lives here rather than
//! in the transport layer, so it is one unit-tested fact instead of a
//! line in a handler.
//!
//! Reading is narrower: any authenticated caller may fetch the active
//! credential, because the desktop app needs it to call the model.

use apis::agent::Actor;
use apis::user::Role;
use uuid::Uuid;

use crate::domain::{
    Credential, CredentialRepository, CredentialUpdate, DomainError, NewCredential,
};
use crate::usecase::commands::{CreateCredential, UpdateCredential};
use crate::usecase::error::UsecaseError;
use crate::usecase::views::CredentialView;

/// Accept only `Root` or `Admin` callers. Other roles — including
/// `General` — receive a refusal, which the transport renders as
/// `403 forbidden`.
fn require_admin_or_root(actor: &Actor) -> Result<(), UsecaseError> {
    match actor.role {
        Role::Root | Role::Admin => Ok(()),
        Role::General => Err(UsecaseError::Forbidden),
    }
}

/// Async orchestration for the application's LLM credentials.
pub struct CredentialUsecase<C> {
    credentials: C,
}

impl<C: CredentialRepository> CredentialUsecase<C> {
    /// Build a new `CredentialUsecase` wrapping the supplied
    /// repository.
    pub fn new(credentials: C) -> Self {
        Self { credentials }
    }

    /// Every credential the application holds. The API key is not
    /// disclosed here — every caller sees every credential, so the key
    /// is not secret in this listing.
    pub async fn list(&self, actor: &Actor) -> Result<Vec<CredentialView>, UsecaseError> {
        require_admin_or_root(actor)?;
        let credentials = self.credentials.list().await?;
        Ok(credentials.into_iter().map(view_without_key).collect())
    }

    /// One credential by id, with its API key.
    pub async fn get(
        &self,
        actor: &Actor,
        credential_id: Uuid,
    ) -> Result<CredentialView, UsecaseError> {
        require_admin_or_root(actor)?;
        let credential = self.credentials.find(credential_id).await?;
        Ok(view_with_key(credential))
    }

    /// The credential the application is using, with its API key.
    ///
    /// Any authenticated caller may fetch it: the desktop app needs
    /// the key to call the model.
    pub async fn get_active(&self, _actor: &Actor) -> Result<CredentialView, UsecaseError> {
        let credential = self
            .credentials
            .find_active()
            .await?
            .ok_or(UsecaseError::Repository(DomainError::NoActiveCredential))?;
        Ok(view_with_key(credential))
    }

    /// Add a credential. It starts out inactive — a credential only
    /// becomes the one the application uses when it is activated.
    pub async fn create(
        &self,
        actor: &Actor,
        cmd: CreateCredential,
    ) -> Result<CredentialView, UsecaseError> {
        require_admin_or_root(actor)?;
        validate_create(&cmd)?;

        let credential = self
            .credentials
            .create(NewCredential {
                id: Uuid::new_v4(),
                name: cmd.name,
                base_url: cmd.base_url,
                api_key: cmd.api_key,
                model_id: cmd.model_id,
                context_window: cmd.context_window,
                created_at: chrono::Utc::now(),
            })
            .await?;
        Ok(view_with_key(credential))
    }

    /// Edit a credential.
    pub async fn update(
        &self,
        actor: &Actor,
        credential_id: Uuid,
        cmd: UpdateCredential,
    ) -> Result<CredentialView, UsecaseError> {
        require_admin_or_root(actor)?;
        validate_update(&cmd)?;

        let credential = self
            .credentials
            .update(CredentialUpdate {
                id: credential_id,
                name: cmd.name,
                base_url: cmd.base_url,
                api_key: cmd.api_key,
                model_id: cmd.model_id,
                context_window: cmd.context_window,
            })
            .await?;
        Ok(view_with_key(credential))
    }

    /// Remove a credential. Removing the active one leaves the
    /// application with no active credential — a state the desktop app
    /// reports as "no LLM configured".
    pub async fn delete(&self, actor: &Actor, credential_id: Uuid) -> Result<(), UsecaseError> {
        require_admin_or_root(actor)?;
        self.credentials.delete(credential_id).await?;
        Ok(())
    }

    /// Make a credential the one the application uses, deactivating
    /// whichever was active.
    pub async fn activate(
        &self,
        actor: &Actor,
        credential_id: Uuid,
    ) -> Result<CredentialView, UsecaseError> {
        require_admin_or_root(actor)?;
        let credential = self.credentials.activate(credential_id).await?;
        Ok(view_with_key(credential))
    }

    /// Stop using a credential, leaving the application with none.
    pub async fn deactivate(
        &self,
        actor: &Actor,
        credential_id: Uuid,
    ) -> Result<CredentialView, UsecaseError> {
        require_admin_or_root(actor)?;
        let credential = self.credentials.deactivate(credential_id).await?;
        Ok(view_with_key(credential))
    }
}

/// Project a credential, keeping its API key.
fn view_with_key(credential: Credential) -> CredentialView {
    CredentialView {
        id: credential.id,
        name: credential.name,
        base_url: credential.base_url,
        api_key: Some(credential.api_key),
        model_id: credential.model_id,
        context_window: credential.context_window,
        is_active: credential.is_active,
        created_at: credential.created_at,
        updated_at: credential.updated_at,
    }
}

/// Project a credential without its API key.
fn view_without_key(credential: Credential) -> CredentialView {
    CredentialView {
        api_key: None,
        ..view_with_key(credential)
    }
}

/// Reject empty / whitespace-only fields before any repository call.
fn validate_create(cmd: &CreateCredential) -> Result<(), UsecaseError> {
    if cmd.name.trim().is_empty() {
        return Err(UsecaseError::Validation(DomainError::EmptyName));
    }
    if cmd.base_url.trim().is_empty() {
        return Err(UsecaseError::Validation(DomainError::EmptyBaseUrl));
    }
    if cmd.api_key.trim().is_empty() {
        return Err(UsecaseError::Validation(DomainError::EmptyApiKey));
    }
    if cmd.model_id.trim().is_empty() {
        return Err(UsecaseError::Validation(DomainError::EmptyModelId));
    }
    Ok(())
}

/// Reject empty / whitespace-only fields before any repository call.
fn validate_update(cmd: &UpdateCredential) -> Result<(), UsecaseError> {
    if let Some(ref name) = cmd.name
        && name.trim().is_empty()
    {
        return Err(UsecaseError::Validation(DomainError::EmptyName));
    }
    if let Some(ref base_url) = cmd.base_url
        && base_url.trim().is_empty()
    {
        return Err(UsecaseError::Validation(DomainError::EmptyBaseUrl));
    }
    if let Some(ref api_key) = cmd.api_key
        && api_key.trim().is_empty()
    {
        return Err(UsecaseError::Validation(DomainError::EmptyApiKey));
    }
    if let Some(ref model_id) = cmd.model_id
        && model_id.trim().is_empty()
    {
        return Err(UsecaseError::Validation(DomainError::EmptyModelId));
    }
    Ok(())
}
