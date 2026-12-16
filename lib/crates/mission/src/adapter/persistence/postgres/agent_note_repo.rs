use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::{DomainError, MissionAgentNote, MissionAgentNoteNew};

use super::map_db_error;
use super::row::AgentNoteRow;

#[derive(Clone)]
pub struct AgentNoteRepo {
    pool: PgPool,
}

impl AgentNoteRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl crate::domain::MissionAgentNoteRepository for AgentNoteRepo {
    async fn create(&self, input: MissionAgentNoteNew) -> Result<MissionAgentNote, DomainError> {
        // Reject blank content here so the repo reports the same
        // validation error as the in-memory fake. The table's CHECK
        // constraint is the safety net behind this, not the first
        // line of defence — a constraint violation would surface as
        // a repository error rather than a validation one.
        //
        // The conversation identifier is not checked: the crate treats
        // it as opaque, and a UUID cannot be blank.
        if input.content.trim().is_empty() {
            return Err(DomainError::EmptyAgentNoteContent);
        }
        let row: AgentNoteRow = sqlx::QueryBuilder::new(
            "INSERT INTO mission_agent_notes (mission_id, conversation_id, content) VALUES (",
        )
        .push_bind(input.mission_id)
        .push(", ")
        .push_bind(input.conversation_id)
        .push(", ")
        .push_bind(&input.content)
        .push(") RETURNING id, mission_id, conversation_id, content, created_at, updated_at")
        .build_query_as::<AgentNoteRow>()
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;
        MissionAgentNote::try_from(row)
    }

    async fn find_by_id(&self, id: i64) -> Result<MissionAgentNote, DomainError> {
        let row: AgentNoteRow = sqlx::QueryBuilder::new(
            "SELECT id, mission_id, conversation_id, content, created_at, updated_at \
             FROM mission_agent_notes WHERE id = ",
        )
        .push_bind(id)
        .build_query_as::<AgentNoteRow>()
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?
        .ok_or(DomainError::AgentNoteNotFound)?;
        MissionAgentNote::try_from(row)
    }

    async fn list_by_mission(&self, mission_id: i64) -> Result<Vec<MissionAgentNote>, DomainError> {
        let rows: Vec<AgentNoteRow> = sqlx::QueryBuilder::new(
            "SELECT id, mission_id, conversation_id, content, created_at, updated_at \
             FROM mission_agent_notes WHERE mission_id = ",
        )
        .push_bind(mission_id)
        .push(" ORDER BY id ASC")
        .build_query_as::<AgentNoteRow>()
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;
        rows.into_iter().map(MissionAgentNote::try_from).collect()
    }

    async fn update_content(
        &self,
        id: i64,
        content: String,
    ) -> Result<MissionAgentNote, DomainError> {
        // Reject empty content here so the repo reports the same
        // validation error as the in-memory fake. The table's CHECK
        // constraint is the safety net behind this, not the first
        // line of defence — a constraint violation would surface as
        // a repository error rather than a validation one.
        if content.trim().is_empty() {
            return Err(DomainError::EmptyAgentNoteContent);
        }
        // Only `content` moves. The `conversation_id` and the
        // `mission_id` are deliberately left alone — the link names
        // the conversation the note came from, which is a fact about
        // the moment the note was written.
        let row: AgentNoteRow =
            sqlx::QueryBuilder::new("UPDATE mission_agent_notes SET content = ")
                .push_bind(&content)
                .push(", updated_at = NOW() WHERE id = ")
                .push_bind(id)
                .push(" RETURNING id, mission_id, conversation_id, content, created_at, updated_at")
                .build_query_as::<AgentNoteRow>()
                .fetch_optional(&self.pool)
                .await
                .map_err(map_db_error)?
                .ok_or(DomainError::AgentNoteNotFound)?;
        MissionAgentNote::try_from(row)
    }

    async fn delete(&self, id: i64) -> Result<(), DomainError> {
        let rows = sqlx::QueryBuilder::new("DELETE FROM mission_agent_notes WHERE id = ")
            .push_bind(id)
            .build()
            .execute(&self.pool)
            .await
            .map_err(map_db_error)?;
        if rows.rows_affected() == 0 {
            return Err(DomainError::AgentNoteNotFound);
        }
        Ok(())
    }
}
