//! The PostgreSQL adapter for the application's LLM credentials.

use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::domain::{
    Credential, CredentialRepository, CredentialUpdate, DomainError, NewCredential,
};

use super::row::CredentialRow;

/// PostgreSQL SQLSTATE for unique-violation.
const SQLSTATE_UNIQUE_VIOLATION: &str = "23505";

#[derive(Clone)]
pub struct CredentialRepo {
    pool: PgPool,
}

impl CredentialRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CredentialRepository for CredentialRepo {
    async fn create(&self, input: NewCredential) -> Result<Credential, DomainError> {
        let row: CredentialRow = sqlx::query_as(
            "INSERT INTO agent_credentials (id, name, base_url, api_key, model_id, context_window, \
                                    is_active, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, FALSE, $7) \
             RETURNING id, name, base_url, api_key, model_id, context_window, is_active, \
                       created_at, updated_at",
        )
        .bind(input.id)
        .bind(&input.name)
        .bind(&input.base_url)
        .bind(&input.api_key)
        .bind(&input.model_id)
        .bind(input.context_window)
        .bind(input.created_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_error)?;

        Ok(Credential::try_from(row)?)
    }

    async fn find(&self, credential_id: Uuid) -> Result<Credential, DomainError> {
        let row: CredentialRow = sqlx::query_as(
            "SELECT id, name, base_url, api_key, model_id, context_window, is_active, \
                    created_at, updated_at \
             FROM agent_credentials WHERE id = $1",
        )
        .bind(credential_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?
        .ok_or(DomainError::CredentialNotFound)?;

        Ok(Credential::try_from(row)?)
    }

    async fn list(&self) -> Result<Vec<Credential>, DomainError> {
        let rows: Vec<CredentialRow> = sqlx::query_as(
            "SELECT id, name, base_url, api_key, model_id, context_window, is_active, \
                    created_at, updated_at \
             FROM agent_credentials ORDER BY name",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_error)?;

        rows.into_iter()
            .map(Credential::try_from)
            .collect::<Result<Vec<_>, _>>()
    }

    async fn find_active(&self) -> Result<Option<Credential>, DomainError> {
        let row: Option<CredentialRow> = sqlx::query_as(
            "SELECT id, name, base_url, api_key, model_id, context_window, is_active, \
                    created_at, updated_at \
             FROM agent_credentials WHERE is_active LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?;

        row.map(Credential::try_from).transpose()
    }

    async fn active_model_id(&self) -> Result<Option<String>, DomainError> {
        let model_id: Option<(String,)> =
            sqlx::query_as("SELECT model_id FROM agent_credentials WHERE is_active LIMIT 1")
                .fetch_optional(&self.pool)
                .await
                .map_err(map_db_error)?;

        Ok(model_id.map(|(model_id,)| model_id))
    }

    async fn update(&self, input: CredentialUpdate) -> Result<Credential, DomainError> {
        let mut qb = sqlx::QueryBuilder::new("UPDATE agent_credentials SET ");
        let mut first = true;
        let mut sep = |qb: &mut sqlx::QueryBuilder<sqlx::Postgres>| {
            if first {
                first = false;
            } else {
                qb.push(", ");
            }
        };
        if let Some(ref name) = input.name {
            sep(&mut qb);
            qb.push("name = ").push_bind(name);
        }
        if let Some(ref base_url) = input.base_url {
            sep(&mut qb);
            qb.push("base_url = ").push_bind(base_url);
        }
        if let Some(ref api_key) = input.api_key {
            sep(&mut qb);
            qb.push("api_key = ").push_bind(api_key);
        }
        if let Some(ref model_id) = input.model_id {
            sep(&mut qb);
            qb.push("model_id = ").push_bind(model_id);
        }
        if let Some(context_window) = input.context_window {
            sep(&mut qb);
            qb.push("context_window = ").push_bind(context_window);
        }
        if first {
            // Nothing changed: read the row back rather than issuing
            // an empty UPDATE.
            return self.find(input.id).await;
        }
        qb.push(" WHERE id = ").push_bind(input.id).push(
            " RETURNING id, name, base_url, api_key, model_id, context_window, is_active, \
                        created_at, updated_at",
        );

        let row: CredentialRow = qb
            .build_query_as::<CredentialRow>()
            .fetch_optional(&self.pool)
            .await
            .map_err(map_db_error)?
            .ok_or(DomainError::CredentialNotFound)?;

        Ok(Credential::try_from(row)?)
    }

    async fn delete(&self, credential_id: Uuid) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM agent_credentials WHERE id = $1")
            .bind(credential_id)
            .execute(&self.pool)
            .await
            .map_err(map_db_error)?;
        Ok(())
    }

    async fn activate(&self, credential_id: Uuid) -> Result<Credential, DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_db_error)?;

        // Deactivate whichever was active, then activate this one —
        // inside one transaction, so the partial unique index never
        // sees two active rows.
        sqlx::query("UPDATE agent_credentials SET is_active = FALSE WHERE is_active")
            .execute(&mut *tx)
            .await
            .map_err(map_db_error)?;

        let row: CredentialRow = sqlx::query_as(
            "UPDATE agent_credentials SET is_active = TRUE WHERE id = $1 \
             RETURNING id, name, base_url, api_key, model_id, context_window, is_active, \
                       created_at, updated_at",
        )
        .bind(credential_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_db_error)?
        .ok_or(DomainError::CredentialNotFound)?;

        tx.commit().await.map_err(map_db_error)?;

        Ok(Credential::try_from(row)?)
    }

    async fn deactivate(&self, credential_id: Uuid) -> Result<Credential, DomainError> {
        let row: CredentialRow = sqlx::query_as(
            "UPDATE agent_credentials SET is_active = FALSE WHERE id = $1 \
             RETURNING id, name, base_url, api_key, model_id, context_window, is_active, \
                       created_at, updated_at",
        )
        .bind(credential_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_error)?
        .ok_or(DomainError::CredentialNotFound)?;

        Ok(Credential::try_from(row)?)
    }
}

/// Map any `sqlx::Error` from a repository query into a `DomainError`.
fn map_db_error(err: sqlx::Error) -> DomainError {
    match err {
        sqlx::Error::RowNotFound => DomainError::NotFound,
        sqlx::Error::Database(db_err) => {
            if db_err.code().as_deref() == Some(SQLSTATE_UNIQUE_VIOLATION) {
                let constraint = db_err.constraint().unwrap_or("constraint");
                DomainError::DuplicateName(format!("(constraint {constraint})"))
            } else {
                DomainError::Repository(db_err.message().to_string())
            }
        }
        other => DomainError::Repository(other.to_string()),
    }
}
