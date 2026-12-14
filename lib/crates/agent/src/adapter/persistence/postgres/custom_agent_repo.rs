//! The PostgreSQL adapter for the application's custom agents.

use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::{
    CustomAgent, CustomAgentRepository, CustomAgentUpdate, DomainError, NewCustomAgent,
};

use super::map_db_error as map_db_error_shared;
use super::row::CustomAgentRow;

#[derive(Clone)]
pub struct CustomAgentRepo {
    pool: PgPool,
}

impl CustomAgentRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Map any `sqlx::Error` from a repository query into a `DomainError`.
///
/// The only unique constraint on this table is the primary key — the
/// code itself — so a uniqueness violation is a taken code. The
/// statement that raised it knows which code it wrote, so the failure
/// carries that code; where no code is in hand, the failure names the
/// constraint instead.
fn map_db_error(err: sqlx::Error, code: Option<&str>) -> DomainError {
    map_db_error_shared(err, |constraint| match code {
        Some(code) => DomainError::DuplicateCode(code.to_string()),
        None => {
            let constraint = constraint.unwrap_or("constraint");
            DomainError::DuplicateCode(format!("(constraint {constraint})"))
        }
    })
}

#[async_trait]
impl CustomAgentRepository for CustomAgentRepo {
    async fn create(&self, input: NewCustomAgent) -> Result<CustomAgent, DomainError> {
        let row: CustomAgentRow = sqlx::query_as(
            "INSERT INTO agent_custom_agents (code, description, preamble, tools, created_at) \
             VALUES ($1, $2, $3, $4, $5) \
             RETURNING code, description, preamble, tools, created_at, updated_at",
        )
        .bind(&input.code)
        .bind(&input.description)
        .bind(&input.preamble)
        .bind(&input.tools)
        .bind(input.created_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| map_db_error(err, Some(&input.code)))?;

        Ok(CustomAgent::try_from(row)?)
    }

    async fn find(&self, code: &str) -> Result<CustomAgent, DomainError> {
        let row: CustomAgentRow = sqlx::query_as(
            "SELECT code, description, preamble, tools, created_at, updated_at \
             FROM agent_custom_agents WHERE code = $1",
        )
        .bind(code)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| map_db_error(err, Some(code)))?
        .ok_or(DomainError::CustomAgentNotFound)?;

        Ok(CustomAgent::try_from(row)?)
    }

    async fn list(&self) -> Result<Vec<CustomAgent>, DomainError> {
        let rows: Vec<CustomAgentRow> = sqlx::query_as(
            "SELECT code, description, preamble, tools, created_at, updated_at \
             FROM agent_custom_agents ORDER BY code",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|err| map_db_error(err, None))?;

        rows.into_iter()
            .map(CustomAgent::try_from)
            .collect::<Result<Vec<_>, _>>()
    }

    async fn update(&self, input: CustomAgentUpdate) -> Result<CustomAgent, DomainError> {
        let mut qb = sqlx::QueryBuilder::new("UPDATE agent_custom_agents SET ");
        let mut first = true;
        let mut sep = |qb: &mut sqlx::QueryBuilder<sqlx::Postgres>| {
            if first {
                first = false;
            } else {
                qb.push(", ");
            }
        };
        if let Some(ref description) = input.description {
            sep(&mut qb);
            qb.push("description = ").push_bind(description);
        }
        if let Some(ref preamble) = input.preamble {
            sep(&mut qb);
            qb.push("preamble = ").push_bind(preamble);
        }
        if let Some(ref tools) = input.tools {
            sep(&mut qb);
            qb.push("tools = ").push_bind(tools);
        }
        if first {
            // Nothing changed: read the row back rather than issuing
            // an empty UPDATE.
            return self.find(&input.code).await;
        }
        qb.push(" WHERE code = ")
            .push_bind(&input.code)
            .push(" RETURNING code, description, preamble, tools, created_at, updated_at");

        let row: CustomAgentRow = qb
            .build_query_as::<CustomAgentRow>()
            .fetch_optional(&self.pool)
            .await
            .map_err(|err| map_db_error(err, Some(&input.code)))?
            .ok_or(DomainError::CustomAgentNotFound)?;

        Ok(CustomAgent::try_from(row)?)
    }

    async fn delete(&self, code: &str) -> Result<(), DomainError> {
        let deleted = sqlx::query("DELETE FROM agent_custom_agents WHERE code = $1")
            .bind(code)
            .execute(&self.pool)
            .await
            .map_err(|err| map_db_error(err, Some(code)))?
            .rows_affected();

        if deleted == 0 {
            return Err(DomainError::CustomAgentNotFound);
        }
        Ok(())
    }
}
