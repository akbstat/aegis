//! The PostgreSQL storage adapters.
//!
//! The SQL is written against the SQLx runtime API (`query_as`,
//! `QueryBuilder`) rather than the compile-time-checked macros,
//! because the workspace ships no `sqlx-data.json` cache and no
//! `DATABASE_URL` at build time. Switch to the macros when the cache
//! is wired in.

pub(crate) mod row;

mod conversation_repo;
mod credential_repo;

#[cfg(test)]
mod tests;

pub use conversation_repo::ConversationRepo;
pub use credential_repo::CredentialRepo;
