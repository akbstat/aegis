//! The registered tool usecase.
//!
//! The registered tools are shared by the whole application. Writing one
//! — creating, editing or removing it — requires the admin or root
//! role; the rule lives here rather than in the transport layer, so it
//! is one unit-tested fact instead of a line in a handler.
//!
//! Reading is open: any authenticated caller may read a registered tool
//! or list them. A catalogue of the application's tools that nobody can
//! read is one nobody can use.

use apis::agent::Actor;

use crate::domain::{
    DomainError, NewRegisteredTool, RegisteredToolRepository, RegisteredToolUpdate,
};
use crate::usecase::authority::require_admin_or_root;
use crate::usecase::commands::{CreateRegisteredTool, UpdateRegisteredTool};
use crate::usecase::error::UsecaseError;
use crate::usecase::views::RegisteredToolView;

/// Async orchestration for the application's registered tools.
pub struct RegisteredToolUsecase<R> {
    registered_tools: R,
}

impl<R: RegisteredToolRepository> RegisteredToolUsecase<R> {
    /// Build a new `RegisteredToolUsecase` wrapping the supplied
    /// repository.
    pub fn new(registered_tools: R) -> Self {
        Self { registered_tools }
    }

    /// Every registered tool the application holds, ordered by code.
    ///
    /// The order is the usecase's guarantee rather than the
    /// repository's: the same set is presented in the same sequence
    /// every time, whichever backend answers.
    pub async fn list(&self, _actor: &Actor) -> Result<Vec<RegisteredToolView>, UsecaseError> {
        let mut registered_tools = self.registered_tools.list().await?;
        registered_tools.sort_by(|a, b| a.code.cmp(&b.code));
        Ok(registered_tools
            .into_iter()
            .map(RegisteredToolView::from)
            .collect())
    }

    /// One registered tool by its code.
    pub async fn get(
        &self,
        _actor: &Actor,
        code: &str,
    ) -> Result<RegisteredToolView, UsecaseError> {
        let registered_tool = self.registered_tools.find(code).await?;
        Ok(RegisteredToolView::from(registered_tool))
    }

    /// Add a registered tool.
    pub async fn create(
        &self,
        actor: &Actor,
        cmd: CreateRegisteredTool,
    ) -> Result<RegisteredToolView, UsecaseError> {
        require_admin_or_root(actor)?;
        validate_create(&cmd)?;

        let registered_tool = self
            .registered_tools
            .create(NewRegisteredTool {
                code: cmd.code,
                description: cmd.description,
                client: cmd.client,
                created_at: chrono::Utc::now(),
            })
            .await?;
        Ok(RegisteredToolView::from(registered_tool))
    }

    /// Edit a registered tool's description or client.
    ///
    /// The code is not among them: it is the registered tool's identity,
    /// and it does not change.
    pub async fn update(
        &self,
        actor: &Actor,
        cmd: UpdateRegisteredTool,
    ) -> Result<RegisteredToolView, UsecaseError> {
        require_admin_or_root(actor)?;
        validate_update(&cmd)?;

        let registered_tool = self
            .registered_tools
            .update(RegisteredToolUpdate {
                code: cmd.code,
                description: cmd.description,
                client: cmd.client,
            })
            .await?;
        Ok(RegisteredToolView::from(registered_tool))
    }

    /// Remove a registered tool.
    pub async fn delete(&self, actor: &Actor, code: &str) -> Result<(), UsecaseError> {
        require_admin_or_root(actor)?;
        self.registered_tools.delete(code).await?;
        Ok(())
    }
}

/// Reject empty / whitespace-only fields before any repository call.
fn validate_create(cmd: &CreateRegisteredTool) -> Result<(), UsecaseError> {
    if cmd.code.trim().is_empty() {
        return Err(UsecaseError::Validation(
            DomainError::EmptyRegisteredToolCode,
        ));
    }
    if cmd.description.trim().is_empty() {
        return Err(UsecaseError::Validation(
            DomainError::EmptyRegisteredToolDescription,
        ));
    }
    if cmd.client.trim().is_empty() {
        return Err(UsecaseError::Validation(
            DomainError::EmptyRegisteredToolClient,
        ));
    }
    Ok(())
}

/// Reject empty / whitespace-only fields before any repository call.
///
/// The code is not among them: it names the registered tool being
/// changed, and a missing one is the repository's not-found failure.
fn validate_update(cmd: &UpdateRegisteredTool) -> Result<(), UsecaseError> {
    if let Some(ref description) = cmd.description
        && description.trim().is_empty()
    {
        return Err(UsecaseError::Validation(
            DomainError::EmptyRegisteredToolDescription,
        ));
    }
    if let Some(ref client) = cmd.client
        && client.trim().is_empty()
    {
        return Err(UsecaseError::Validation(
            DomainError::EmptyRegisteredToolClient,
        ));
    }
    Ok(())
}
