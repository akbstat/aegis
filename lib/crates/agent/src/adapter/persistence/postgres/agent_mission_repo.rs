//! The PostgreSQL adapter for the agent missions.

use async_trait::async_trait;
use sqlx::PgPool;

use std::collections::HashMap;

use crate::domain::{
    AgentMission, AgentMissionKind, AgentMissionRepository, DomainError, NewAgentMission,
    NewBatchedAgentMission,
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

/// The code the batch asked for that the insert did not make.
///
/// Counts occurrences rather than presence: a code that appears twice
/// in the batch is inserted once and skipped once, and is still the
/// code to report. The first such code in the order the caller asked
/// for is the one named.
///
/// `None` means every requested code was made — which the caller has
/// already ruled out, since it asks this only when the insert
/// returned fewer rows than it was asked for.
pub(crate) fn first_skipped_code<'a>(
    requested: &'a [NewBatchedAgentMission],
    inserted: &[AgentMissionRow],
) -> Option<&'a str> {
    let mut wanted: HashMap<&str, usize> = HashMap::new();
    for mission in requested {
        *wanted.entry(mission.mission_code.as_str()).or_default() += 1;
    }
    let mut made: HashMap<&str, usize> = HashMap::new();
    for row in inserted {
        *made.entry(row.mission_code.as_str()).or_default() += 1;
    }

    requested
        .iter()
        .find(|mission| {
            wanted
                .get(mission.mission_code.as_str())
                .copied()
                .unwrap_or(0)
                > made
                    .get(mission.mission_code.as_str())
                    .copied()
                    .unwrap_or(0)
        })
        .map(|mission| mission.mission_code.as_str())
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

    /// The whole batch is one statement inside one transaction.
    ///
    /// The insert does not fail on a code that is already taken — it
    /// skips the conflicting row and returns the rows it did insert.
    /// Comparing what came back against what was asked for tells the
    /// adapter which code was taken, so the failure names it; the
    /// transaction is rolled back, so the batch lands whole or not at
    /// all.
    async fn bulk_create(
        &self,
        project_code: &str,
        mission_kind: AgentMissionKind,
        missions: &[NewBatchedAgentMission],
    ) -> Result<Vec<AgentMission>, DomainError> {
        if missions.is_empty() {
            return Ok(vec![]);
        }

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|err| map_db_error(err, None))?;

        let mut qb = sqlx::QueryBuilder::new(
            "INSERT INTO agent_missions \
             (id, project_code, mission_kind, mission_code, mission_summary, created_at) ",
        );
        qb.push_values(missions, |mut b, mission| {
            b.push_bind(mission.id)
                .push_bind(project_code)
                .push_bind(mission_kind.as_str())
                .push_bind(&mission.mission_code)
                // The work has not been done yet, and the account of it
                // is written when it is.
                .push_bind(None::<Option<String>>)
                .push_bind(mission.created_at);
        });
        qb.push(
            " ON CONFLICT (project_code, mission_kind, mission_code) DO NOTHING \
             RETURNING id, project_code, mission_kind, mission_code, mission_summary, \
             created_at, updated_at",
        );

        let rows: Vec<AgentMissionRow> = qb
            .build_query_as::<AgentMissionRow>()
            .fetch_all(&mut *tx)
            .await
            .map_err(|err| map_db_error(err, None))?;

        if rows.len() != missions.len() {
            let duplicate = first_skipped_code(missions, &rows).map(str::to_string);
            tx.rollback().await.map_err(|err| map_db_error(err, None))?;
            return Err(match duplicate {
                Some(mission_code) => DomainError::DuplicateAgentMission {
                    project_code: project_code.to_string(),
                    mission_kind,
                    mission_code,
                },
                // Unreachable: the insert returned fewer rows than were
                // asked for, so some code was made fewer times than it
                // was asked for. Naming a code that may not be the taken
                // one would be a lie, so report the adapter's own broken
                // invariant instead.
                None => DomainError::Repository(
                    "bulk create returned fewer rows than it was asked for".into(),
                ),
            });
        }

        tx.commit().await.map_err(|err| map_db_error(err, None))?;

        rows.into_iter().map(AgentMission::try_from).collect()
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
