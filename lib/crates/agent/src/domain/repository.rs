//! Outbound ports for persistence.
//!
//! The write methods are shaped around the *atomic* operations the
//! conversation tree needs, rather than one method per table. A
//! conversation is one aggregate: creating it writes a row, a system
//! turn and that turn's prompt; appending a message writes a turn, a
//! part and the branch's new leaf. Each of those must land together
//! or not at all, so each is one method — and one transaction in the
//! adapter that implements it.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use super::{
    Conversation, Credential, CustomAgent, DomainError, PartKind, RegisteredTool, Summary, Turn,
};

/// A conversation to create, together with its system turn.
#[derive(Debug, Clone)]
pub struct NewConversation {
    pub id: Uuid,
    pub owner_code: String,
    pub title: String,
    /// The id of the system turn, which is the tree's root.
    pub system_turn_id: Uuid,
    pub system_prompt: String,
    pub created_at: DateTime<Utc>,
}

/// A user turn to append to the active branch.
#[derive(Debug, Clone)]
pub struct NewUserTurn {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub parent_turn_id: Uuid,
    pub text: String,
    /// The conversation's new title, when this message names it.
    pub title: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// The agent's reply: a turn and all of its parts.
#[derive(Debug, Clone)]
pub struct NewAgentTurn {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub parent_turn_id: Uuid,
    pub parts: Vec<NewPart>,
    pub created_at: DateTime<Utc>,
}

/// A forked user turn — a *sibling* of the turn it forks from.
#[derive(Debug, Clone)]
pub struct NewForkedTurn {
    pub id: Uuid,
    pub conversation_id: Uuid,
    /// The forked turn's parent. The forked turn and its reply leave
    /// the branch.
    pub parent_turn_id: Uuid,
    pub text: String,
    pub created_at: DateTime<Utc>,
}

/// One part of a new turn.
#[derive(Debug, Clone)]
pub struct NewPart {
    pub id: Uuid,
    pub ordinal: i32,
    pub kind: PartKind,
    pub text: Option<String>,
    pub data: Option<Value>,
}

/// A summary to store.
#[derive(Debug, Clone)]
pub struct NewSummary {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub upto_turn_id: Uuid,
    pub text: String,
    pub created_at: DateTime<Utc>,
}

/// A credential to create.
#[derive(Debug, Clone)]
pub struct NewCredential {
    pub id: Uuid,
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    pub model_id: String,
    pub context_window: Option<i32>,
    pub created_at: DateTime<Utc>,
}

/// The fields of a credential that may change.
///
/// Every field is optional so only the fields that actually changed
/// need to be supplied. `context_window` uses `Option<Option<i32>>`
/// so the caller can distinguish "don't change" from "clear it".
#[derive(Debug, Clone, Default)]
pub struct CredentialUpdate {
    pub id: Uuid,
    pub name: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub model_id: Option<String>,
    pub context_window: Option<Option<i32>>,
}

/// A custom agent to create.
///
/// The code is the custom agent's only identity, so it is part of the
/// write and not minted here.
#[derive(Debug, Clone)]
pub struct NewCustomAgent {
    pub code: String,
    pub description: String,
    pub preamble: String,
    /// The names of the tools this custom agent may call. An empty
    /// list is a custom agent that names no tools.
    pub tools: Vec<String>,
    pub created_at: DateTime<Utc>,
}

/// The fields of a custom agent that may change.
///
/// Every field is optional so only the fields that actually changed
/// need to be supplied. `tools` is a collection, so `None` leaves the
/// tools alone and `Some(vec![])` names no tools.
///
/// The code is the custom agent's identity and does not change; it is
/// here only to say which custom agent is being changed.
#[derive(Debug, Clone, Default)]
pub struct CustomAgentUpdate {
    pub code: String,
    pub description: Option<String>,
    pub preamble: Option<String>,
    pub tools: Option<Vec<String>>,
}

/// A registered tool to create.
#[derive(Debug, Clone)]
pub struct NewRegisteredTool {
    pub code: String,
    pub description: String,
    /// The client app that owns the tool.
    pub client: String,
    pub created_at: DateTime<Utc>,
}

/// The fields of a registered tool that may change.
///
/// Every field is optional so only the fields that actually changed
/// need to be supplied.
///
/// The code is the registered tool's identity and does not change; it is
/// here only to say which registered tool is being changed.
#[derive(Debug, Clone, Default)]
pub struct RegisteredToolUpdate {
    pub code: String,
    pub description: Option<String>,
    pub client: Option<String>,
}

/// Outbound port for the conversation tree.
#[async_trait]
pub trait ConversationRepository: Send + Sync {
    /// Create a conversation with its system turn and the system
    /// turn's single text part, in one transaction.
    async fn create_conversation(
        &self,
        input: NewConversation,
    ) -> Result<Conversation, DomainError>;

    /// Append a user turn to the active branch: the turn, its text
    /// part, the advance of the branch's leaf, and — when the message
    /// names the conversation — its new title. One transaction.
    async fn append_user_turn(&self, input: NewUserTurn) -> Result<Turn, DomainError>;

    /// Append the agent's reply: the turn and every one of its
    /// parts. One transaction.
    async fn append_agent_turn(&self, input: NewAgentTurn) -> Result<Turn, DomainError>;

    /// Append a forked user turn and advance the branch's leaf to it.
    /// One transaction.
    async fn append_forked_turn(&self, input: NewForkedTurn) -> Result<Turn, DomainError>;

    /// Point the conversation at a different leaf, switching to
    /// another branch.
    async fn set_active_leaf(
        &self,
        conversation_id: Uuid,
        leaf_turn_id: Uuid,
    ) -> Result<(), DomainError>;

    /// Rewrite the text part of the conversation's system turn.
    async fn set_system_prompt(
        &self,
        conversation_id: Uuid,
        prompt: &str,
    ) -> Result<(), DomainError>;

    /// Store a summary against the turn it covers through.
    async fn insert_summary(&self, input: NewSummary) -> Result<Summary, DomainError>;

    /// Delete the conversation, its turns, their parts and its
    /// summaries.
    async fn delete_conversation(&self, conversation_id: Uuid) -> Result<(), DomainError>;

    /// One conversation by id.
    async fn find_conversation(&self, conversation_id: Uuid) -> Result<Conversation, DomainError>;

    /// One conversation by id, but only when the owner matches.
    ///
    /// A conversation belonging to someone else is *not found* — the
    /// server does not confirm that it exists.
    async fn find_conversation_for_owner(
        &self,
        conversation_id: Uuid,
        owner_code: &str,
    ) -> Result<Conversation, DomainError>;

    /// Every conversation owned by a user, most recently updated
    /// first.
    async fn list_conversations(&self, owner_code: &str) -> Result<Vec<Conversation>, DomainError>;

    /// The most recent text part on each of the owner's active
    /// branches, as `(conversation id, text)`.
    ///
    /// The text is untruncated — the caller decides how much of it to
    /// show.
    async fn list_branch_texts(
        &self,
        owner_code: &str,
    ) -> Result<Vec<(Uuid, Option<String>)>, DomainError>;

    /// Every turn in a conversation, with their parts.
    async fn list_turns(&self, conversation_id: Uuid) -> Result<Vec<Turn>, DomainError>;

    /// One turn by id, with its parts.
    async fn find_turn(&self, turn_id: Uuid) -> Result<Turn, DomainError>;

    /// Every summary in a conversation.
    async fn list_summaries(&self, conversation_id: Uuid) -> Result<Vec<Summary>, DomainError>;
}

/// Outbound port for the application's LLM credentials.
#[async_trait]
pub trait CredentialRepository: Send + Sync {
    /// Add a credential. It starts out inactive.
    async fn create(&self, input: NewCredential) -> Result<Credential, DomainError>;

    /// One credential by id.
    async fn find(&self, credential_id: Uuid) -> Result<Credential, DomainError>;

    /// Every credential the application holds.
    async fn list(&self) -> Result<Vec<Credential>, DomainError>;

    /// The credential the application is using, if there is one.
    async fn find_active(&self) -> Result<Option<Credential>, DomainError>;

    /// The model of the credential the application is using, if there
    /// is one.
    ///
    /// A narrower read than [`CredentialRepository::find_active`], so
    /// that a caller who only needs the model never sees the API key.
    async fn active_model_id(&self) -> Result<Option<String>, DomainError>;

    /// Edit a credential.
    async fn update(&self, input: CredentialUpdate) -> Result<Credential, DomainError>;

    /// Remove a credential.
    async fn delete(&self, credential_id: Uuid) -> Result<(), DomainError>;

    /// Make a credential the one the application uses, deactivating
    /// whichever was active. One transaction.
    async fn activate(&self, credential_id: Uuid) -> Result<Credential, DomainError>;

    /// Stop using a credential.
    async fn deactivate(&self, credential_id: Uuid) -> Result<Credential, DomainError>;
}

/// Outbound port for the application's custom agents.
///
/// The custom agents are shared by the whole application: they belong
/// to no user, and every operation here is unscoped by one.
///
/// A custom agent is named by its code, and the code is its only
/// identity — so it, and not an id, is what these operations address
/// it by.
#[async_trait]
pub trait CustomAgentRepository: Send + Sync {
    /// Add a custom agent. Its code must not already be taken.
    async fn create(&self, input: NewCustomAgent) -> Result<CustomAgent, DomainError>;

    /// One custom agent by its code.
    async fn find(&self, code: &str) -> Result<CustomAgent, DomainError>;

    /// Every custom agent the application holds, ordered by code.
    async fn list(&self) -> Result<Vec<CustomAgent>, DomainError>;

    /// Edit a custom agent.
    async fn update(&self, input: CustomAgentUpdate) -> Result<CustomAgent, DomainError>;

    /// Remove a custom agent.
    async fn delete(&self, code: &str) -> Result<(), DomainError>;
}

/// Outbound port for the application's registered tools.
///
/// The registered tools are shared by the whole application: they belong
/// to no user, and every operation here is unscoped by one.
///
/// A registered tool is named by its code, and the code is its only
/// identity — so it, and not an id, is what these operations address
/// it by.
#[async_trait]
pub trait RegisteredToolRepository: Send + Sync {
    /// Add a registered tool. Its code must not already be taken.
    async fn create(&self, input: NewRegisteredTool) -> Result<RegisteredTool, DomainError>;

    /// One registered tool by its code.
    async fn find(&self, code: &str) -> Result<RegisteredTool, DomainError>;

    /// Every registered tool the application holds, ordered by code.
    async fn list(&self) -> Result<Vec<RegisteredTool>, DomainError>;

    /// Edit a registered tool.
    async fn update(&self, input: RegisteredToolUpdate) -> Result<RegisteredTool, DomainError>;

    /// Remove a registered tool.
    async fn delete(&self, code: &str) -> Result<(), DomainError>;
}
