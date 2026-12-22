//! The PostgreSQL adapter for the agent missions.

use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::{
    AgentMission, AgentMissionKind, AgentMissionRepository, DomainError, NewAgentMission,
};

use super::map_db_error as map_db_error_shared;
use super::row::AgentMissionRow;

#[derive(Clone)]
pub struct AgentMissionRepo {
    pool: PgPool,
}

impl AgentMissionRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Map any `sqlx::Error` from a repository query into a `DomainError`.
///
/// Only the insert can violate a uniqueness constraint — the natural
/// key, the project, the kind and the code together — so only the
/// insert maps a uniqueness violation onto a taken work item. The
/// statement that raised it knows which work item it wrote, so the
/// failure carries that work item.
fn map_db_error(
    err: sqlx::Error,
    natural_key: Option<(String, AgentMissionKind, String)>,
) -> DomainError {
    map_db_error_shared(err, |constraint| match natural_key {
        Some((project_code, mission_kind, mission_code)) => DomainError::DuplicateAgentMission {
            project_code,
            mission_kind,
            mission_code,
        },
        None => {
            let constraint = constraint.unwrap_or("constraint");
            DomainError::Repository(format!("a unique constraint was violated ({constraint})"))
        }
    })
}

#[async_trait]
impl AgentMissionRepository for AgentMissionRepo {
    async fn create(&self, input: NewAgentMission) -> Result<AgentMission, DomainError> {
        let project_code = input.project_code.clone();
        let mission_kind = input.mission_kind;
        let mission_code = input.mission_code.clone();

        let row: AgentMissionRow = sqlx::query_as(
            "INSERT INTO agent_missions \
             (id, project_code, mission_kind, mission_code, mission_summary, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             RETURNING id, project_code, mission_kind, mission_code, mission_summary, \
             created_at, updated_at",
        )
        .bind(input.id)
        .bind(&input.project_code)
        .bind(mission_kind.as_str())
        .bind(&input.mission_code)
        .bind(&input.mission_summary)
        .bind(input.created_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| {
            map_db_error(
                err,
                Some((project_code, mission_kind, mission_code.clone())),
            )
        })?;

        Ok(AgentMission::try_from(row)?)
    }

    async fn find_by_id(&self, id: uuid::Uuid) -> Result<AgentMission, DomainError> {
        let row: AgentMissionRow = sqlx::query_as(
            "SELECT id, project_code, mission_kind, mission_code, mission_summary, \
             created_at, updated_at \
             FROM agent_missions WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| map_db_error(err, None))?
        .ok_or(DomainError::AgentMissionNotFound)?;

        Ok(AgentMission::try_from(row)?)
    }

    async fn find_by_natural_key(
        &self,
        project_code: &str,
        mission_kind: AgentMissionKind,
        mission_code: &str,
    ) -> Result<AgentMission, DomainError> {
        let row: AgentMissionRow = sqlx::query_as(
            "SELECT id, project_code, mission_kind, mission_code, mission_summary, \
             created_at, updated_at \
             FROM agent_missions \
             WHERE project_code = $1 AND mission_kind = $2 AND mission_code = $3",
        )
        .bind(project_code)
        .bind(mission_kind.as_str())
        .bind(mission_code)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| map_db_error(err, None))?
        .ok_or(DomainError::AgentMissionNotFound)?;

        Ok(AgentMission::try_from(row)?)
    }

    async fn list_by_project(
        &self,
        project_code: &str,
        mission_kind: Option<AgentMissionKind>,
    ) -> Result<Vec<AgentMission>, DomainError> {
        // The kind is optional, so the statement is built rather than
        // written out twice.
        let mut qb = sqlx::QueryBuilder::new(
            "SELECT id, project_code, mission_kind, mission_code, mission_summary, \
             created_at, updated_at \
             FROM agent_missions WHERE project_code = ",
        );
        qb.push_bind(project_code);
        if let Some(kind) = mission_kind {
            qb.push(" AND mission_kind = ").push_bind(kind.as_str());
        }

        let rows: Vec<AgentMissionRow> = qb
            .build_query_as::<AgentMissionRow>()
            .fetch_all(&self.pool)
            .await
            .map_err(|err| map_db_error(err, None))?;

        rows.into_iter().map(AgentMission::try_from).collect()
    }

    async fn update_summary(
        &self,
        id: uuid::Uuid,
        mission_summary: String,
    ) -> Result<AgentMission, DomainError> {
        let row: AgentMissionRow = sqlx::query_as(
            "UPDATE agent_missions SET mission_summary = $2 \
             WHERE id = $1 \
             RETURNING id, project_code, mission_kind, mission_code, mission_summary, \
             created_at, updated_at",
        )
        .bind(id)
        .bind(&mission_summary)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| map_db_error(err, None))?
        .ok_or(DomainError::AgentMissionNotFound)?;

        Ok(AgentMission::try_from(row)?)
    }

    async fn delete(&self, id: uuid::Uuid) -> Result<(), DomainError> {
        let deleted = sqlx::query("DELETE FROM agent_missions WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|err| map_db_error(err, None))?
            .rows_affected();

        if deleted == 0 {
            return Err(DomainError::AgentMissionNotFound);
        }
        Ok(())
    }
}
