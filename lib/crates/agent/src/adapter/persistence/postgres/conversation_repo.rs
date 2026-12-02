//! The PostgreSQL adapter for the conversation tree.
//!
//! Every write that spans more than one table runs inside a single
//! transaction: creating a conversation writes three rows, appending
//! a message writes a turn, a part and the branch's new leaf, and
//! deleting a conversation writes the leaf pointer and the row itself.

use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::{
    Conversation, ConversationRepository, DomainError, NewAgentTurn, NewConversation,
    NewForkedTurn, NewPart, NewSummary, NewUserTurn, PartKind, Summary, Turn,
};

use super::row::{BranchTextRow, ConversationRow, PartRow, SummaryRow, TurnRow};

/// PostgreSQL SQLSTATE for unique-violation.
const SQLSTATE_UNIQUE_VIOLATION: &str = "23505";

/// The constraint that keeps one summary per cut point.
const SUMMARIES_CUT_CONSTRAINT: &str = "agent_summaries_conversation_cut_unique";

#[derive(Clone)]
pub struct ConversationRepo {
    pool: PgPool,
}

impl ConversationRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ConversationRepository for ConversationRepo {
    async fn create_conversation(
        &self,
        input: NewConversation,
    ) -> Result<Conversation, DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        sqlx::query(
            "INSERT INTO agent_conversations (id, owner_code, title, created_at) \
             VALUES ($1, $2, $3, $4)",
        )
        .bind(input.id)
        .bind(&input.owner_code)
        .bind(&input.title)
        .bind(input.created_at)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        // The system turn is the tree's root: no parent.
        sqlx::query(
            "INSERT INTO agent_turns (id, conversation_id, parent_turn_id, role, model_id, created_at) \
             VALUES ($1, $2, NULL, 'system', $3, $4)",
        )
        .bind(input.system_turn_id)
        .bind(input.id)
        .bind(&input.model_id)
        .bind(input.created_at)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        insert_part(
            &mut tx,
            input.system_turn_id,
            NewPart {
                id: Uuid::new_v4(),
                ordinal: 0,
                kind: PartKind::Text,
                text: Some(input.system_prompt),
                data: None,
            },
        )
        .await?;

        // A conversation with no messages has the system turn as its
        // leaf, so the first message continues from it.
        set_leaf(&mut tx, input.id, input.system_turn_id, None).await?;

        tx.commit().await.map_err(map_db_error)?;

        self.find_conversation(input.id).await
    }

    async fn append_user_turn(&self, input: NewUserTurn) -> Result<Turn, DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        sqlx::query(
            "INSERT INTO agent_turns (id, conversation_id, parent_turn_id, role, model_id, created_at) \
             VALUES ($1, $2, $3, 'user', $4, $5)",
        )
        .bind(input.id)
        .bind(input.conversation_id)
        .bind(input.parent_turn_id)
        .bind(&input.model_id)
        .bind(input.created_at)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        insert_part(
            &mut tx,
            input.id,
            NewPart {
                id: Uuid::new_v4(),
                ordinal: 0,
                kind: PartKind::Text,
                text: Some(input.text),
                data: None,
            },
        )
        .await?;

        set_leaf(
            &mut tx,
            input.conversation_id,
            input.id,
            input.title.as_deref(),
        )
        .await?;

        tx.commit().await.map_err(map_db_error)?;

        // The `INSERT` carries no parts, so reload the turn to hand
        // back the parts that were just written.
        self.find_turn(input.id).await
    }

    async fn append_agent_turn(&self, input: NewAgentTurn) -> Result<Turn, DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        sqlx::query(
            "INSERT INTO agent_turns (id, conversation_id, parent_turn_id, role, model_id, created_at) \
             VALUES ($1, $2, $3, 'agent', $4, $5)",
        )
        .bind(input.id)
        .bind(input.conversation_id)
        .bind(input.parent_turn_id)
        .bind(&input.model_id)
        .bind(input.created_at)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        for part in input.parts {
            insert_part(&mut tx, input.id, part).await?;
        }

        // The reply is the new leaf: the branch continues from it.
        set_leaf(&mut tx, input.conversation_id, input.id, None).await?;

        tx.commit().await.map_err(map_db_error)?;

        // The `INSERT` carries no parts, so reload the turn to hand
        // back the parts that were just written.
        self.find_turn(input.id).await
    }

    async fn append_forked_turn(&self, input: NewForkedTurn) -> Result<Turn, DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        sqlx::query(
            "INSERT INTO agent_turns (id, conversation_id, parent_turn_id, role, model_id, created_at) \
             VALUES ($1, $2, $3, 'user', $4, $5)",
        )
        .bind(input.id)
        .bind(input.conversation_id)
        .bind(input.parent_turn_id)
        .bind(&input.model_id)
        .bind(input.created_at)
        .execute(&mut *tx)
        .await
        .map_err(map_db_error)?;

        insert_part(
            &mut tx,
            input.id,
            NewPart {
                id: Uuid::new_v4(),
                ordinal: 0,
                kind: PartKind::Text,
                text: Some(input.text),
                data: None,
            },
        )
        .await?;

        set_leaf(&mut tx, input.conversation_id, input.id, None).await?;

        tx.commit().await.map_err(map_db_error)?;

        // The `INSERT` carries no parts, so reload the turn to hand
        // back the parts that were just written.
        self.find_turn(input.id).await
    }

    async fn set_active_leaf(
        &self,
        conversation_id: Uuid,
        leaf_turn_id: Uuid,
    ) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;
        set_leaf(&mut tx, conversation_id, leaf_turn_id, None).await?;
        tx.commit().await.map_err(map_db_error)?;
        Ok(())
    }

    async fn set_system_prompt(
        &self,
        conversation_id: Uuid,
        prompt: &str,
    ) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        let system_turn_id: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM agent_turns WHERE conversation_id = $1 AND role = 'system'",
        )
        .bind(conversation_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_db_error)?;
        let system_turn_id = system_turn_id.ok_or(DomainError::TurnNotFound)?.0;

        // The system turn holds exactly one part: the prompt.
        sqlx::query("DELETE FROM agent_parts WHERE turn_id = $1")
            .bind(system_turn_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        insert_part(
            &mut tx,
            system_turn_id,
            NewPart {
                id: Uuid::new_v4(),
                ordinal: 0,
                kind: PartKind::Text,
                text: Some(prompt.to_string()),
                data: None,
            },
        )
        .await?;

        tx.commit().await.map_err(map_db_error)?;
        Ok(())
    }

    async fn insert_summary(&self, input: NewSummary) -> Result<Summary, DomainError> {
        let row: SummaryRow = sqlx::query_as(
            "INSERT INTO agent_summaries (id, conversation_id, upto_turn_id, text, created_at) \
             VALUES ($1, $2, $3, $4, $5) \
             RETURNING id, conversation_id, upto_turn_id, text, created_at",
        )
        .bind(input.id)
        .bind(input.conversation_id)
        .bind(input.upto_turn_id)
        .bind(&input.text)
        .bind(input.created_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(Summary::try_from(row)?)
    }

    async fn delete_conversation(&self, conversation_id: Uuid) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        // Clear the pointer first, so the cascade does not have to
        // reason about the foreign key that references it.
        sqlx::query("UPDATE agent_conversations SET current_leaf_turn_id = NULL WHERE id = $1")
            .bind(conversation_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        // The cascades remove the turns, their parts and the
        // summaries.
        sqlx::query("DELETE FROM agent_conversations WHERE id = $1")
            .bind(conversation_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        tx.commit().await.map_err(map_db_error)?;
        Ok(())
    }

    async fn find_conversation(&self, conversation_id: Uuid) -> Result<Conversation, DomainError> {
        let row: ConversationRow = sqlx::query_as(
            "SELECT id, owner_code, title, current_leaf_turn_id, created_at, updated_at \
             FROM agent_conversations WHERE id = $1",
        )
        .bind(conversation_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?
        .ok_or(DomainError::ConversationNotFound)?;

        Ok(Conversation::try_from(row)?)
    }

    async fn find_conversation_for_owner(
        &self,
        conversation_id: Uuid,
        owner_code: &str,
    ) -> Result<Conversation, DomainError> {
        let row: ConversationRow = sqlx::query_as(
            "SELECT id, owner_code, title, current_leaf_turn_id, created_at, updated_at \
             FROM agent_conversations WHERE id = $1 AND owner_code = $2",
        )
        .bind(conversation_id)
        .bind(owner_code)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?
        // A conversation belonging to someone else is not found, not
        // forbidden.
        .ok_or(DomainError::ConversationNotFound)?;

        Ok(Conversation::try_from(row)?)
    }

    async fn list_conversations(&self, owner_code: &str) -> Result<Vec<Conversation>, DomainError> {
        let rows: Vec<ConversationRow> = sqlx::query_as(
            "SELECT id, owner_code, title, current_leaf_turn_id, created_at, updated_at \
             FROM agent_conversations WHERE owner_code = $1 ORDER BY updated_at DESC, id DESC",
        )
        .bind(owner_code)
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        rows.into_iter()
            .map(Conversation::try_from)
            .collect::<Result<Vec<_>, _>>()
    }

    async fn list_branch_texts(
        &self,
        owner_code: &str,
    ) -> Result<Vec<(Uuid, Option<String>)>, DomainError> {
        // The recursive CTE walks up from each conversation's leaf, so
        // the text found is the most recent thing said *on that
        // branch* — a turn on an abandoned branch does not count.
        let rows: Vec<BranchTextRow> = sqlx::query_as(
            "WITH RECURSIVE chain AS ( \
                 SELECT c.id AS conversation_id, t.id, t.parent_turn_id, t.role, 1 AS depth \
                   FROM agent_conversations c \
                   JOIN agent_turns t ON t.id = c.current_leaf_turn_id \
                  WHERE c.owner_code = $1 \
                 UNION ALL \
                 SELECT ch.conversation_id, t.id, t.parent_turn_id, t.role, ch.depth + 1 \
                   FROM chain ch \
                   JOIN agent_turns t ON t.id = ch.parent_turn_id \
             ) \
             SELECT c.id AS conversation_id, \
                    (SELECT p.text \
                       FROM chain ch2 \
                       JOIN agent_parts p ON p.turn_id = ch2.id \
                      WHERE ch2.conversation_id = c.id \
                        AND ch2.role <> 'system' \
                        AND p.kind = 'text' \
                        AND p.text IS NOT NULL \
                      ORDER BY ch2.depth ASC, p.ordinal DESC \
                      LIMIT 1) AS preview \
               FROM agent_conversations c \
              WHERE c.owner_code = $1",
        )
        .bind(owner_code)
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(rows
            .into_iter()
            .map(|row| (row.conversation_id, row.preview))
            .collect())
    }

    async fn list_turns(&self, conversation_id: Uuid) -> Result<Vec<Turn>, DomainError> {
        let rows: Vec<TurnRow> = sqlx::query_as(
            "SELECT id, conversation_id, parent_turn_id, role, model_id, created_at \
             FROM agent_turns WHERE conversation_id = $1 ORDER BY created_at, id",
        )
        .bind(conversation_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        let parts = self.parts_of(&rows).await?;

        rows.into_iter()
            .map(|row| -> Result<Turn, DomainError> {
                let mut turn = Turn::try_from(row)?;
                turn.parts = parts.get(&turn.id).cloned().unwrap_or_default();
                Ok(turn)
            })
            .collect::<Result<Vec<_>, DomainError>>()
    }

    async fn find_turn(&self, turn_id: Uuid) -> Result<Turn, DomainError> {
        let row: TurnRow = sqlx::query_as(
            "SELECT id, conversation_id, parent_turn_id, role, model_id, created_at \
             FROM agent_turns WHERE id = $1",
        )
        .bind(turn_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?
        .ok_or(DomainError::TurnNotFound)?;

        let parts = self.parts_of(std::slice::from_ref(&row)).await?;

        let mut turn = Turn::try_from(row)?;
        turn.parts = parts.get(&turn.id).cloned().unwrap_or_default();
        Ok(turn)
    }

    async fn list_summaries(&self, conversation_id: Uuid) -> Result<Vec<Summary>, DomainError> {
        let rows: Vec<SummaryRow> = sqlx::query_as(
            "SELECT id, conversation_id, upto_turn_id, text, created_at \
             FROM agent_summaries WHERE conversation_id = $1 ORDER BY created_at, id",
        )
        .bind(conversation_id)
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        rows.into_iter()
            .map(Summary::try_from)
            .collect::<Result<Vec<_>, _>>()
    }
}

impl ConversationRepo {
    /// The parts of the given turns, keyed by turn id.
    async fn parts_of(
        &self,
        turns: &[TurnRow],
    ) -> Result<std::collections::HashMap<Uuid, Vec<crate::domain::Part>>, DomainError> {
        if turns.is_empty() {
            return Ok(std::collections::HashMap::new());
        }
        let turn_ids: Vec<Uuid> = turns.iter().map(|turn| turn.id).collect();

        let rows: Vec<PartRow> = sqlx::query_as(
            "SELECT id, turn_id, ordinal, kind, text, data \
             FROM agent_parts WHERE turn_id = ANY($1) ORDER BY turn_id, ordinal",
        )
        .bind(&turn_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        let mut parts: std::collections::HashMap<Uuid, Vec<crate::domain::Part>> =
            std::collections::HashMap::new();
        for row in rows {
            parts
                .entry(row.turn_id)
                .or_default()
                .push(crate::domain::Part::try_from(row)?);
        }
        Ok(parts)
    }
}

/// Insert one part of a turn.
async fn insert_part(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    turn_id: Uuid,
    part: NewPart,
) -> Result<(), DomainError> {
    sqlx::query(
        "INSERT INTO agent_parts (id, turn_id, ordinal, kind, text, data) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(part.id)
    .bind(turn_id)
    .bind(part.ordinal)
    .bind(part.kind.as_str())
    .bind(part.text)
    .bind(part.data.map(sqlx::types::Json))
    .execute(&mut **tx)
    .await
    .map_err(map_db_error)?;
    Ok(())
}

/// Point a conversation at a new leaf, optionally renaming it.
async fn set_leaf(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    conversation_id: Uuid,
    leaf_turn_id: Uuid,
    title: Option<&str>,
) -> Result<(), DomainError> {
    let mut qb = sqlx::QueryBuilder::new("UPDATE agent_conversations SET current_leaf_turn_id = ");
    qb.push_bind(leaf_turn_id);
    if let Some(title) = title {
        qb.push(", title = ").push_bind(title);
    }
    qb.push(" WHERE id = ").push_bind(conversation_id);
    qb.build().execute(&mut **tx).await.map_err(map_db_error)?;
    Ok(())
}

/// Map any `sqlx::Error` from a repository query into a `DomainError`.
fn map_db_error(err: sqlx::Error) -> DomainError {
    match err {
        sqlx::Error::RowNotFound => DomainError::NotFound,
        sqlx::Error::Database(db_err) => {
            if db_err.code().as_deref() == Some(SQLSTATE_UNIQUE_VIOLATION) {
                let constraint = db_err.constraint().unwrap_or("constraint");
                if constraint == SUMMARIES_CUT_CONSTRAINT {
                    DomainError::DuplicateSummary
                } else {
                    DomainError::DuplicateName(format!("(constraint {constraint})"))
                }
            } else {
                DomainError::Repository(db_err.message().to_string())
            }
        }
        other => DomainError::Repository(other.to_string()),
    }
}
