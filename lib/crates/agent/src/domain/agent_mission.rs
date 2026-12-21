//! The agent mission — the work the agent is set to do.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use super::agent_mission_kind::AgentMissionKind;
use super::error::DomainError;

/// A unit of work the agent is set to do inside a project.
///
/// An agent mission is named by three things — its project, its kind
/// and its code — and it carries a fourth: the agent's own account of
/// what it did.
///
/// It is not a mission. A mission is the assignment of people to
/// work, and it carries the assignees and the review findings. An
/// agent mission is the work the agent does, and it carries what the
/// agent said about it. The two answer different questions, so
/// nothing is written twice and there is never a question of which
/// record wins.
///
/// The project, the kind and the code are what the work is addressed
/// by, and they do not change once it is recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentMission {
    pub id: Uuid,
    /// The project the work belongs to.
    pub project_code: String,
    /// The kind of work.
    pub mission_kind: AgentMissionKind,
    /// The code of the thing to work on — the CRF form's code, for a
    /// CRF agent mission.
    pub mission_code: String,
    /// The agent's own account of what it did on the work.
    ///
    /// `None` while the work is still to be done: an empty summary is
    /// not a summary, and the difference between "not done yet" and
    /// "done, and said nothing" is worth keeping.
    pub mission_summary: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl AgentMission {
    /// Build an agent mission, rejecting a blank project code, a blank
    /// mission code, and a blank summary.
    pub fn new(
        id: Uuid,
        project_code: String,
        mission_kind: AgentMissionKind,
        mission_code: String,
        mission_summary: Option<String>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, DomainError> {
        if project_code.trim().is_empty() {
            return Err(DomainError::EmptyProjectCode);
        }
        if mission_code.trim().is_empty() {
            return Err(DomainError::EmptyMissionCode);
        }
        if let Some(ref summary) = mission_summary
            && summary.trim().is_empty()
        {
            return Err(DomainError::EmptyMissionSummary);
        }
        Ok(Self {
            id,
            project_code,
            mission_kind,
            mission_code,
            mission_summary,
            created_at,
            updated_at,
        })
    }

    /// Build an agent mission from repository data, skipping
    /// validation.
    pub(crate) fn for_repository(
        id: Uuid,
        project_code: String,
        mission_kind: AgentMissionKind,
        mission_code: String,
        mission_summary: Option<String>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            project_code,
            mission_kind,
            mission_code,
            mission_summary,
            created_at,
            updated_at,
        }
    }
}
