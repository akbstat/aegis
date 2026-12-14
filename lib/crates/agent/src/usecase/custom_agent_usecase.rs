//! The custom agent usecase.
//!
//! The custom agents are shared by the whole application. Writing one
//! — creating, editing or removing it — requires the admin or root
//! role; the rule lives here rather than in the transport layer, so it
//! is one unit-tested fact instead of a line in a handler.
//!
//! Reading is open: any authenticated caller may read a custom agent
//! or list them. A configuration nobody can read is a configuration
//! nobody can use.

use apis::agent::Actor;

use crate::domain::{CustomAgentRepository, CustomAgentUpdate, DomainError, NewCustomAgent};
use crate::usecase::authority::require_admin_or_root;
use crate::usecase::commands::{CreateCustomAgent, UpdateCustomAgent};
use crate::usecase::error::UsecaseError;
use crate::usecase::views::CustomAgentView;

/// Async orchestration for the application's custom agents.
pub struct CustomAgentUsecase<R> {
    custom_agents: R,
}

impl<R: CustomAgentRepository> CustomAgentUsecase<R> {
    /// Build a new `CustomAgentUsecase` wrapping the supplied
    /// repository.
    pub fn new(custom_agents: R) -> Self {
        Self { custom_agents }
    }

    /// Every custom agent the application holds, ordered by code.
    ///
    /// The order is the usecase's guarantee rather than the
    /// repository's: the same set is presented in the same sequence
    /// every time, whichever backend answers.
    pub async fn list(&self, _actor: &Actor) -> Result<Vec<CustomAgentView>, UsecaseError> {
        let mut custom_agents = self.custom_agents.list().await?;
        custom_agents.sort_by(|a, b| a.code.cmp(&b.code));
        Ok(custom_agents
            .into_iter()
            .map(CustomAgentView::from)
            .collect())
    }

    /// One custom agent by its code.
    pub async fn get(&self, _actor: &Actor, code: &str) -> Result<CustomAgentView, UsecaseError> {
        let custom_agent = self.custom_agents.find(code).await?;
        Ok(CustomAgentView::from(custom_agent))
    }

    /// Add a custom agent.
    pub async fn create(
        &self,
        actor: &Actor,
        cmd: CreateCustomAgent,
    ) -> Result<CustomAgentView, UsecaseError> {
        require_admin_or_root(actor)?;
        validate_create(&cmd)?;

        let custom_agent = self
            .custom_agents
            .create(NewCustomAgent {
                code: cmd.code,
                description: cmd.description,
                preamble: cmd.preamble,
                tools: cmd.tools,
                created_at: chrono::Utc::now(),
            })
            .await?;
        Ok(CustomAgentView::from(custom_agent))
    }

    /// Edit a custom agent's description, preamble or tools.
    ///
    /// The code is not among them: it is the custom agent's identity,
    /// and it does not change.
    pub async fn update(
        &self,
        actor: &Actor,
        cmd: UpdateCustomAgent,
    ) -> Result<CustomAgentView, UsecaseError> {
        require_admin_or_root(actor)?;
        validate_update(&cmd)?;

        let custom_agent = self
            .custom_agents
            .update(CustomAgentUpdate {
                code: cmd.code,
                description: cmd.description,
                preamble: cmd.preamble,
                tools: cmd.tools,
            })
            .await?;
        Ok(CustomAgentView::from(custom_agent))
    }

    /// Remove a custom agent.
    pub async fn delete(&self, actor: &Actor, code: &str) -> Result<(), UsecaseError> {
        require_admin_or_root(actor)?;
        self.custom_agents.delete(code).await?;
        Ok(())
    }
}

/// Reject empty / whitespace-only fields before any repository call.
fn validate_create(cmd: &CreateCustomAgent) -> Result<(), UsecaseError> {
    if cmd.code.trim().is_empty() {
        return Err(UsecaseError::Validation(DomainError::EmptyCode));
    }
    if cmd.description.trim().is_empty() {
        return Err(UsecaseError::Validation(DomainError::EmptyDescription));
    }
    if cmd.preamble.trim().is_empty() {
        return Err(UsecaseError::Validation(DomainError::EmptyPreamble));
    }
    Ok(())
}

/// Reject empty / whitespace-only fields before any repository call.
///
/// The code is not among them: it names the custom agent being
/// changed, and a missing one is the repository's not-found failure.
fn validate_update(cmd: &UpdateCustomAgent) -> Result<(), UsecaseError> {
    if let Some(ref description) = cmd.description
        && description.trim().is_empty()
    {
        return Err(UsecaseError::Validation(DomainError::EmptyDescription));
    }
    if let Some(ref preamble) = cmd.preamble
        && preamble.trim().is_empty()
    {
        return Err(UsecaseError::Validation(DomainError::EmptyPreamble));
    }
    Ok(())
}
