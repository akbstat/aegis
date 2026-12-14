//! The PostgreSQL adapter for the application's registered tools.

use async_trait::async_trait;
use sqlx::PgPool;

use crate::domain::{
    DomainError, NewRegisteredTool, RegisteredTool, RegisteredToolRepository, RegisteredToolUpdate,
};

use super::map_db_error as map_db_error_shared;
use super::row::RegisteredToolRow;

#[derive(Clone)]
pub struct RegisteredToolRepo {
    pool: PgPool,
}

impl RegisteredToolRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Map any `sqlx::Error` from a repository query into a `DomainError`.
///
/// Only the insert can violate a uniqueness constraint — the primary
/// key, the code itself — so only the insert maps a uniqueness
/// violation onto a taken code. The statement that raised it knows
/// which code it wrote, so the failure carries that code. Everywhere
/// else a uniqueness violation would mean the schema and this adapter
/// disagree, and it is reported as what it is: an infrastructure
/// failure.
fn map_db_error(err: sqlx::Error, code: Option<&str>) -> DomainError {
    map_db_error_shared(err, |constraint| match code {
        Some(code) => DomainError::DuplicateRegisteredToolCode(code.to_string()),
        None => {
            let constraint = constraint.unwrap_or("constraint");
            DomainError::Repository(format!("a unique constraint was violated ({constraint})"))
        }
    })
}

#[async_trait]
impl RegisteredToolRepository for RegisteredToolRepo {
    async fn create(&self, input: NewRegisteredTool) -> Result<RegisteredTool, DomainError> {
        let row: RegisteredToolRow = sqlx::query_as(
            "INSERT INTO agent_registered_tools (code, description, client, created_at) \
             VALUES ($1, $2, $3, $4) \
             RETURNING code, description, client, created_at, updated_at",
        )
        .bind(&input.code)
        .bind(&input.description)
        .bind(&input.client)
        .bind(input.created_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|err| map_db_error(err, Some(&input.code)))?;

        Ok(RegisteredTool::try_from(row)?)
    }

    async fn find(&self, code: &str) -> Result<RegisteredTool, DomainError> {
        let row: RegisteredToolRow = sqlx::query_as(
            "SELECT code, description, client, created_at, updated_at \
             FROM agent_registered_tools WHERE code = $1",
        )
        .bind(code)
        .fetch_optional(&self.pool)
        .await
        .map_err(|err| map_db_error(err, None))?
        .ok_or(DomainError::RegisteredToolNotFound)?;

        Ok(RegisteredTool::try_from(row)?)
    }

    async fn list(&self) -> Result<Vec<RegisteredTool>, DomainError> {
        let rows: Vec<RegisteredToolRow> = sqlx::query_as(
            "SELECT code, description, client, created_at, updated_at \
             FROM agent_registered_tools ORDER BY code",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|err| map_db_error(err, None))?;

        rows.into_iter()
            .map(RegisteredTool::try_from)
            .collect::<Result<Vec<_>, _>>()
    }

    async fn update(&self, input: RegisteredToolUpdate) -> Result<RegisteredTool, DomainError> {
        let mut qb = sqlx::QueryBuilder::new("UPDATE agent_registered_tools SET ");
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
        if let Some(ref client) = input.client {
            sep(&mut qb);
            qb.push("client = ").push_bind(client);
        }
        if first {
            // Nothing changed: read the row back rather than issuing
            // an empty UPDATE.
            return self.find(&input.code).await;
        }
        qb.push(" WHERE code = ")
            .push_bind(&input.code)
            .push(" RETURNING code, description, client, created_at, updated_at");

        let row: RegisteredToolRow = qb
            .build_query_as::<RegisteredToolRow>()
            .fetch_optional(&self.pool)
            .await
            .map_err(|err| map_db_error(err, None))?
            .ok_or(DomainError::RegisteredToolNotFound)?;

        Ok(RegisteredTool::try_from(row)?)
    }

    async fn delete(&self, code: &str) -> Result<(), DomainError> {
        let deleted = sqlx::query("DELETE FROM agent_registered_tools WHERE code = $1")
            .bind(code)
            .execute(&self.pool)
            .await
            .map_err(|err| map_db_error(err, None))?
            .rows_affected();

        if deleted == 0 {
            return Err(DomainError::RegisteredToolNotFound);
        }
        Ok(())
    }
}
