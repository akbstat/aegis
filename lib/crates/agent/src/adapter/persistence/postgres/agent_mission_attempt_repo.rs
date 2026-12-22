//! The PostgreSQL adapter for the attempts made on agent missions.

use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::{
    AgentMissionAttempt, AgentMissionAttemptRepository, DomainError, NewAgentMissionAttempt,
};

use super::row::AgentMissionAttemptRow;

/// PostgreSQL SQLSTATE for foreign-key violation.
const SQLSTATE_FOREIGN_KEY_VIOLATION: &str = "23503";

#[derive(Clone)]
pub struct AgentMissionAttemptRepo {
    pool: PgPool,
}

impl AgentMissionAttemptRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Map any `sqlx::Error` from a repository query into a `DomainError`.
///
/// Two constraint families matter here. The natural key — one owner,
/// one attempt, one agent mission — says the attempt is already
/// there. The three foreign keys the attempt carries each say what is
/// missing, and each is named by the constraint that refused it: the
/// work, the conversation, or the custom agent.
fn map_db_error(err: sqlx::Error, natural_key: Option<(Uuid, String)>) -> DomainError {
    match err {
        sqlx::Error::RowNotFound => DomainError::NotFound,
        sqlx::Error::Database(ref db) => match db.code().as_deref() {
            Some("23505") => match natural_key {
                Some((agent_mission_id, owner)) => DomainError::DuplicateAgentMissionAttempt {
                    agent_mission_id,
                    owner,
                },
                None => DomainError::Repository(format!(
                    "a unique constraint was violated ({})",
                    db.constraint().unwrap_or("constraint")
                )),
            },
            Some(SQLSTATE_FOREIGN_KEY_VIOLATION) => match db.constraint() {
                Some("agent_mission_attempts_agent_mission_id_fkey") => {
                    DomainError::AgentMissionNotFound
                }
                Some("agent_mission_attempts_conversation_id_fkey") => {
                    DomainError::ConversationNotFound
                }
                Some("agent_mission_attempts_custom_agent_code_fkey") => {
                    DomainError::CustomAgentNotFound
                }
                _ => DomainError::Repository(db.message().to_string()),
            },
            _ => DomainError::Repository(db.message().to_string()),
        },
        other => DomainError::Repository(other.to_string()),
    }
}

#[async_trait]
impl AgentMissionAttemptRepository for AgentMissionAttemptRepo {
    async fn create(
        &self,
        input: NewAgentMissionAttempt,
    ) -> Result<AgentMissionAttempt, DomainError> {
        let agent_mission_id = input.agent_mission_id;
        let owner = input.owner.clone();

        let row: AgentMissionAttemptRow = sqlx::query_as(
            "INSERT INTO agent_mission_attempts \
             (id, agent_mission_id, owner, custom_agent_code, conversation_id, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             RETURNING id, agent_mission_id, owner, custom_agent_code, conversation_id, \
             created_at, updated_at",
        )
        .bind(input.id)
        .bind(input.agent_mission_id)
        .bind(&input.owner)
        .bind(&input.custom_agent_code)
        .bind(input.conversation_id)
        .bind(input.created_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| map_db_error(err, Some((agent_mission_id, owner))))?;

        Ok(AgentMissionAttempt::try_from(row)?)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<AgentMissionAttempt, DomainError> {
        let row: AgentMissionAttemptRow = sqlx::query_as(
            "SELECT id, agent_mission_id, owner, custom_agent_code, conversation_id, \
             created_at, updated_at \
             FROM agent_mission_attempts WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| map_db_error(err, None))?
        .ok_or(DomainError::AgentMissionAttemptNotFound)?;

        Ok(AgentMissionAttempt::try_from(row)?)
    }

    async fn list_by_mission(
        &self,
        agent_mission_id: Uuid,
    ) -> Result<Vec<AgentMissionAttempt>, DomainError> {
        let rows: Vec<AgentMissionAttemptRow> = sqlx::query_as(
            "SELECT id, agent_mission_id, owner, custom_agent_code, conversation_id, \
             created_at, updated_at \
             FROM agent_mission_attempts WHERE agent_mission_id = $1 \
             ORDER BY created_at, id",
        )
        .bind(agent_mission_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|err| map_db_error(err, None))?;

        rows.into_iter()
            .map(AgentMissionAttempt::try_from)
            .collect()
    }

    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        let deleted = sqlx::query("DELETE FROM agent_mission_attempts WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|err| map_db_error(err, None))?
            .rows_affected();

        if deleted == 0 {
            return Err(DomainError::AgentMissionAttemptNotFound);
        }
        Ok(())
    }
}
