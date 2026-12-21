//! Persistence port for the agent mission.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::agent_mission::AgentMission;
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

/// Storage port for the agent missions.
#[async_trait]
pub trait AgentMissionRepository: Send + Sync {
    /// Record a new agent mission.
    ///
    /// Fails with [`DomainError::DuplicateAgentMission`] when the
    /// project, kind and code are already taken.
    async fn create(&self, input: NewAgentMission) -> Result<AgentMission, DomainError>;

    /// One agent mission by its id.
    async fn find_by_id(&self, id: Uuid) -> Result<AgentMission, DomainError>;
}
