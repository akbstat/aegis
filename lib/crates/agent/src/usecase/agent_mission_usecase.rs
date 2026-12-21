//! The agent mission usecase.
//!
//! An agent mission is the work the agent is set to do inside a
//! project. It belongs to the project rather than to a person, so
//! writing one — creating it, correcting it or withdrawing it —
//! requires the leader of that project. The rule lives here rather
//! than in the transport layer, so it is one unit-tested fact instead
//! of a line in a handler.
//!
//! Reading one is open: any authenticated caller may read an agent
//! mission. It is the project's work, and its existence is not a
//! secret.

use apis::agent::Actor;
use uuid::Uuid;

use crate::domain::{AgentMissionRepository, DomainError, NewAgentMission, ProjectLookup};
use crate::usecase::commands::CreateAgentMission;
use crate::usecase::error::UsecaseError;
use crate::usecase::views::AgentMissionView;

/// Async orchestration for the agent missions.
pub struct AgentMissionUsecase<M, P> {
    missions: M,
    projects: P,
}

impl<M: AgentMissionRepository, P: ProjectLookup> AgentMissionUsecase<M, P> {
    /// Build a new `AgentMissionUsecase` wrapping the supplied
    /// repositories.
    pub fn new(missions: M, projects: P) -> Self {
        Self { missions, projects }
    }

    /// One agent mission by its id.
    pub async fn get(
        &self,
        _actor: &Actor,
        agent_mission_id: Uuid,
    ) -> Result<AgentMissionView, UsecaseError> {
        let agent_mission = self.missions.find_by_id(agent_mission_id).await?;
        Ok(AgentMissionView::from(agent_mission))
    }

    /// Add an agent mission: the work the agent is set to do.
    pub async fn create(
        &self,
        actor: &Actor,
        cmd: CreateAgentMission,
    ) -> Result<AgentMissionView, UsecaseError> {
        validate_create(&cmd)?;
        self.ensure_project_exists(&cmd.project_code).await?;
        self.ensure_leader(&cmd.project_code, &actor.user_code)
            .await?;

        let agent_mission = self
            .missions
            .create(NewAgentMission {
                id: Uuid::new_v4(),
                project_code: cmd.project_code,
                mission_kind: cmd.mission_kind,
                mission_code: cmd.mission_code,
                // The work has not been done yet, and the account of
                // it is written when it is.
                mission_summary: None,
                created_at: chrono::Utc::now(),
            })
            .await?;
        Ok(AgentMissionView::from(agent_mission))
    }

    /// The project the work belongs to must be there.
    async fn ensure_project_exists(&self, project_code: &str) -> Result<(), UsecaseError> {
        self.projects.get_by_code(project_code).await?;
        Ok(())
    }

    /// Only a leader of the project may set the agent to work.
    async fn ensure_leader(&self, project_code: &str, user_code: &str) -> Result<(), UsecaseError> {
        if self.projects.is_leader(project_code, user_code).await? {
            return Ok(());
        }
        Err(UsecaseError::Forbidden)
    }
}

/// Reject empty / whitespace-only fields before any repository call.
fn validate_create(cmd: &CreateAgentMission) -> Result<(), UsecaseError> {
    if cmd.project_code.trim().is_empty() {
        return Err(UsecaseError::Validation(DomainError::EmptyProjectCode));
    }
    if cmd.mission_code.trim().is_empty() {
        return Err(UsecaseError::Validation(DomainError::EmptyMissionCode));
    }
    Ok(())
}
