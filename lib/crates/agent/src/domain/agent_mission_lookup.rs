//! Persistence port for the agent mission.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::agent_mission::AgentMission;
use super::agent_mission_attempt::AgentMissionAttempt;
use super::agent_mission_kind::AgentMissionKind;
use super::error::DomainError;

/// Persistence-input DTO for [`AgentMissionRepository::create`].
///
/// The id is minted by the usecase, not by the database: every table
/// in this crate is keyed by a UUID the usecase chose.
#[derive(Debug, Clone)]
pub struct NewAgentMission {
    pub id: Uuid,
    pub project_code: String,
    pub mission_kind: AgentMissionKind,
    pub mission_code: String,
    pub mission_summary: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Persistence-input DTO for
/// [`AgentMissionRepository::bulk_create`].
///
/// The id is minted by the usecase, as it is for every other agent
/// mission, so the batch arrives here already prepared. The project
/// and the kind are stated once for the whole batch, so they do not
/// travel here.
#[derive(Debug, Clone)]
pub struct NewBatchedAgentMission {
    pub id: Uuid,
    pub mission_code: String,
    /// The moment the batch was made. Every agent mission in a batch
    /// carries the same one, because they were made together.
    pub created_at: DateTime<Utc>,
}

/// Storage port for the agent missions.
#[async_trait]
pub trait AgentMissionRepository: Send + Sync {
    /// Record a new agent mission.
    ///
    /// Fails with [`DomainError::DuplicateAgentMission`] when the
    /// project, kind and code are already taken.
    async fn create(&self, input: NewAgentMission) -> Result<AgentMission, DomainError>;

    /// Create several agent missions that share one project and one
    /// kind, differing only in their mission code.
    ///
    /// The project's code and the kind are stated once, for the whole
    /// batch, so the port itself cannot vary them from one agent
    /// mission to the next.
    ///
    /// The write is atomic: a code that is already taken — against the
    /// stored agent missions or against another code in the same batch
    /// — fails the whole batch with
    /// [`DomainError::DuplicateAgentMission`], naming the offending
    /// code.
    ///
    /// The rows come back in whatever order the backend answers in;
    /// the order the usecase presents them in is the usecase's own.
    async fn bulk_create(
        &self,
        project_code: &str,
        mission_kind: AgentMissionKind,
        missions: &[NewBatchedAgentMission],
    ) -> Result<Vec<AgentMission>, DomainError>;

    /// One agent mission by its id.
    async fn find_by_id(&self, id: Uuid) -> Result<AgentMission, DomainError>;

    /// One agent mission by the project, the kind and the code that
    /// name it.
    async fn find_by_natural_key(
        &self,
        project_code: &str,
        mission_kind: AgentMissionKind,
        mission_code: &str,
    ) -> Result<AgentMission, DomainError>;

    /// The agent missions of a project, optionally of one kind only.
    ///
    /// The rows come back in whatever order the backend answers in;
    /// the order the usecase presents them in is the usecase's own.
    async fn list_by_project(
        &self,
        project_code: &str,
        mission_kind: Option<AgentMissionKind>,
    ) -> Result<Vec<AgentMission>, DomainError>;

    /// Replace the agent's account of what it did.
    async fn update_summary(
        &self,
        id: Uuid,
        mission_summary: String,
    ) -> Result<AgentMission, DomainError>;

    /// Remove an agent mission and the attempts made on it.
    async fn delete(&self, id: Uuid) -> Result<(), DomainError>;
}

/// Persistence-input DTO for
/// [`AgentMissionAttemptRepository::create`].
#[derive(Debug, Clone)]
pub struct NewAgentMissionAttempt {
    pub id: Uuid,
    pub agent_mission_id: Uuid,
    pub owner: String,
    pub custom_agent_code: String,
    pub conversation_id: Uuid,
    pub created_at: DateTime<Utc>,
}

/// Storage port for the attempts made on agent missions.
#[async_trait]
pub trait AgentMissionAttemptRepository: Send + Sync {
    /// Record a new attempt.
    ///
    /// Fails with [`DomainError::DuplicateAgentMissionAttempt`] when
    /// the owner already holds an attempt on the same agent mission.
    async fn create(
        &self,
        input: NewAgentMissionAttempt,
    ) -> Result<AgentMissionAttempt, DomainError>;

    /// One attempt by its id.
    async fn find_by_id(&self, id: Uuid) -> Result<AgentMissionAttempt, DomainError>;

    /// The attempts made on one agent mission, oldest first.
    async fn list_by_mission(
        &self,
        agent_mission_id: Uuid,
    ) -> Result<Vec<AgentMissionAttempt>, DomainError>;

    /// Remove an attempt.
    async fn delete(&self, id: Uuid) -> Result<(), DomainError>;
}
