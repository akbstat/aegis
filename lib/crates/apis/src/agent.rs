//! Outbound port for the agent context.
//!
//! The agent context stores two things: the conversation tree the
//! desktop app renders, and the LLM credentials the application calls
//! a model with. Both are exposed here as two independent port
//! traits — [`ConversationService`] and [`CredentialService`].
//!
//! They are separate traits because the two have different
//! permission surfaces and different lifecycles. A conversation
//! belongs to one user and is scoped to them on every read and
//! write. A credential belongs to the application: shared by
//! everyone, writable only by an admin or a root, and read by a
//! general user only through the one active credential.
//!
//! All supporting types (`Actor`, `AgentApiError`, the request /
//! view DTOs) are defined alongside the traits so a single
//! `use apis::agent::*;` brings the whole contract into scope.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use thiserror::Error;
use uuid::Uuid;

use crate::user::Role;

/// The authenticated caller.
///
/// Built by the transport layer from the JWT claims — the subject is
/// the user's code, the role is the user's role — and passed to every
/// method that needs to know who is calling. The `user_code` scopes a
/// conversation to its owner; the `role` decides who may write a
/// credential.
///
/// A caller may not pass a `user_code` of their own choosing: the
/// transport layer derives it from the token, never from the request
/// body or the URL.
#[derive(Debug, Clone)]
pub struct Actor {
    pub user_code: String,
    pub role: Role,
}

/// Error surface returned by every [`ConversationService`] and
/// [`CredentialService`] method.
///
/// Adapters map backend-specific errors (e.g. `agent::UsecaseError`)
/// into this type at the implementation boundary.
///
/// Note the deliberate split between [`AgentApiError::NotFound`] and
/// [`AgentApiError::Forbidden`]. A conversation belonging to someone
/// else is *not found* — the server does not confirm that it exists.
/// A credential write by a caller without the admin or root role is
/// *forbidden* — the credential is shared, so its existence is not a
/// secret.
#[derive(Debug, Clone, Error)]
pub enum AgentApiError {
    #[error("validation failed: {0}")]
    Validation(String),

    #[error("not found")]
    NotFound,

    #[error("forbidden")]
    Forbidden,

    #[error("no active credential")]
    NoActiveCredential,

    #[error("credential name already exists: {0}")]
    DuplicateName(String),

    #[error("repository error: {0}")]
    Repository(String),
}

/// Role of a turn in the conversation tree.
///
/// The tree alternates strictly `user → agent → user → agent`, and
/// every conversation is rooted in a single `system` turn that holds
/// the system prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TurnRole {
    User,
    Agent,
    System,
}

/// Kind of a part within a turn.
///
/// A turn is read as a whole set of parts. Prose kinds carry `text`;
/// structured kinds carry `data`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartKind {
    Text,
    Reasoning,
    ToolCall,
    ToolResult,
    Error,
}

/// One ordered component of a turn.
///
/// Exactly one of `text` and `data` is populated: `text` for the
/// prose kinds, `data` for the structured ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartView {
    pub id: Uuid,
    pub ordinal: i32,
    pub kind: PartKind,
    pub text: Option<String>,
    pub data: Option<serde_json::Value>,
}

/// One node in the conversation tree.
///
/// `parent_turn_id` is `None` only for the system turn, which is the
/// root of the tree. A turn's model id is a *snapshot* of the model
/// that produced it, taken when the turn was made — it is `None`
/// when no credential was active at that moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnView {
    pub id: Uuid,
    pub parent_turn_id: Option<Uuid>,
    pub role: TurnRole,
    pub model_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub parts: Vec<PartView>,
}

/// The agent's account of the turns below a point on a branch.
///
/// Keyed by the turn the summary covers *through*. A summary is valid
/// for every branch that passes through that turn, and for no other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryView {
    pub id: Uuid,
    pub upto_turn_id: Uuid,
    pub text: String,
    pub created_at: DateTime<Utc>,
}

/// A conversation as the sidebar shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationSummaryView {
    pub id: Uuid,
    pub title: String,
    /// The most recent thing said on the active branch, truncated.
    /// The system turn is never the preview — it holds a setting,
    /// not something that was said.
    pub preview: Option<String>,
    pub current_leaf_turn_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A conversation and its whole tree.
///
/// `turns` holds every turn in the conversation, not only the active
/// branch — the client needs the other branches so the user can
/// switch back to one. `active_path` names the turns of the active
/// branch, ordered root to leaf. `summaries` holds only the
/// summaries valid for that branch, ordered shallowest cut first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationView {
    pub id: Uuid,
    pub owner_code: String,
    pub title: String,
    pub current_leaf_turn_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub turns: Vec<TurnView>,
    pub active_path: Vec<Uuid>,
    pub summaries: Vec<SummaryView>,
}

/// List of a caller's conversations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationList {
    pub conversations: Vec<ConversationSummaryView>,
}

/// One LLM service's name, endpoint, API key and model.
///
/// `api_key` is populated only on the responses that are allowed to
/// disclose it — the single credential and the active credential. It
/// is `None` on the list response, where every caller sees every
/// credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialView {
    pub id: Uuid,
    pub name: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub model_id: String,
    /// Tokens the model holds at once. `None` when it has not been
    /// measured; the application then assumes a conservative window
    /// rather than none.
    pub context_window: Option<i32>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// List of the application's credentials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialList {
    pub credentials: Vec<CredentialView>,
}

/// Input for [`ConversationService::create_conversation`].
///
/// A missing or blank prompt resolves to the default; there is no
/// state in which the agent has no preamble.
#[derive(Debug, Clone, Default)]
pub struct CreateConversationRequest {
    pub system_prompt: Option<String>,
}

/// Input for [`ConversationService::send_message`].
///
/// `turn_id` is the caller's own id for the turn it is about to
/// render. Supplying it makes the write idempotent: a repeated id
/// is a retry and returns the turn that already exists rather than
/// failing. When it is `None` the server mints one.
#[derive(Debug, Clone)]
pub struct SendMessageRequest {
    pub turn_id: Option<Uuid>,
    pub text: String,
}

/// One part of a reply, as the client produced it.
#[derive(Debug, Clone)]
pub struct PartData {
    pub kind: PartKind,
    pub text: Option<String>,
    pub data: Option<serde_json::Value>,
}

/// Input for [`ConversationService::record_reply`].
///
/// The reply is written as one unit — the turn and all of its parts —
/// so a half-written reply is never visible.
#[derive(Debug, Clone)]
pub struct RecordReplyRequest {
    pub turn_id: Option<Uuid>,
    /// The user turn this reply answers.
    pub parent_turn_id: Uuid,
    pub parts: Vec<PartData>,
}

/// Input for [`ConversationService::fork`].
///
/// The new turn is a *sibling* of `from_turn_id`: it shares
/// everything above it, and the forked turn and its reply leave the
/// branch.
#[derive(Debug, Clone)]
pub struct ForkRequest {
    pub turn_id: Option<Uuid>,
    pub from_turn_id: Uuid,
    pub text: String,
}

/// Input for [`ConversationService::switch_branch`].
#[derive(Debug, Clone)]
pub struct SwitchBranchRequest {
    pub leaf_turn_id: Uuid,
}

/// Input for [`ConversationService::set_system_prompt`].
///
/// A missing prompt leaves the stored one alone; a blank prompt
/// resolves to the default.
#[derive(Debug, Clone, Default)]
pub struct SetSystemPromptRequest {
    pub system_prompt: Option<String>,
}

/// Input for [`ConversationService::create_summary`].
///
/// The summary is written by the caller — the agent runs in the
/// desktop app — and stored here against the turn it covers through.
#[derive(Debug, Clone)]
pub struct CreateSummaryRequest {
    pub upto_turn_id: Uuid,
    pub text: String,
}

/// Input for [`CredentialService::create_credential`].
#[derive(Debug, Clone)]
pub struct CreateCredentialRequest {
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    pub model_id: String,
    pub context_window: Option<i32>,
}

/// Input for [`CredentialService::update_credential`].
///
/// Every field is optional, so only the fields that actually changed
/// need to be supplied. `context_window` uses `Option<Option<i32>>`
/// so the caller can distinguish "don't change" from "clear it".
#[derive(Debug, Clone, Default)]
pub struct UpdateCredentialRequest {
    pub name: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub model_id: Option<String>,
    pub context_window: Option<Option<i32>>,
}

/// Outbound port for the conversation tree.
///
/// Every method is scoped to the caller's own conversations. A
/// conversation belonging to someone else is *not found*, never
/// forbidden.
#[async_trait]
pub trait ConversationService: Send + Sync {
    /// The caller's conversations, most recently updated first.
    async fn list_conversations(&self, actor: &Actor) -> Result<ConversationList, AgentApiError>;

    /// Create a conversation with its system turn and the system
    /// prompt.
    async fn create_conversation(
        &self,
        actor: &Actor,
        req: CreateConversationRequest,
    ) -> Result<ConversationView, AgentApiError>;

    /// Read a conversation: its whole tree, its active branch, and
    /// the summaries valid for that branch.
    async fn get_conversation(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
    ) -> Result<ConversationView, AgentApiError>;

    /// Delete a conversation, its turns, their parts and its
    /// summaries.
    async fn delete_conversation(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
    ) -> Result<(), AgentApiError>;

    /// Append a user turn to the active branch and advance the
    /// branch's leaf to it.
    async fn send_message(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        req: SendMessageRequest,
    ) -> Result<TurnView, AgentApiError>;

    /// Record the agent's reply: one turn and all of its parts.
    async fn record_reply(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        req: RecordReplyRequest,
    ) -> Result<TurnView, AgentApiError>;

    /// Fork a user turn into a sibling, creating a second branch
    /// that shares everything above it.
    async fn fork(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        req: ForkRequest,
    ) -> Result<TurnView, AgentApiError>;

    /// Point the conversation at a different leaf, switching to
    /// another branch. Nothing is created.
    async fn switch_branch(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        req: SwitchBranchRequest,
    ) -> Result<(), AgentApiError>;

    /// Rewrite the system prompt held by the conversation's system
    /// turn.
    async fn set_system_prompt(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        req: SetSystemPromptRequest,
    ) -> Result<(), AgentApiError>;

    /// Store a summary against the turn it covers through.
    async fn create_summary(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        req: CreateSummaryRequest,
    ) -> Result<SummaryView, AgentApiError>;
}

/// Outbound port for the application's LLM credentials.
///
/// Credentials are shared by the whole application. At most one is
/// active at a time; the application may have none.
///
/// Writing a credential — creating, editing, removing, activating or
/// deactivating one — requires the admin or root role. Reading one
/// requires it too, except for the active credential: any
/// authenticated caller may fetch it, because the desktop app needs
/// it to call the model.
#[async_trait]
pub trait CredentialService: Send + Sync {
    /// Every credential the application holds. The API key is not
    /// disclosed here.
    async fn list_credentials(&self, actor: &Actor) -> Result<CredentialList, AgentApiError>;

    /// One credential by id, with its API key.
    async fn get_credential(
        &self,
        actor: &Actor,
        credential_id: Uuid,
    ) -> Result<CredentialView, AgentApiError>;

    /// The credential the application is using, with its API key.
    /// Fails with [`AgentApiError::NoActiveCredential`] when there is
    /// none.
    async fn get_active_credential(&self, actor: &Actor) -> Result<CredentialView, AgentApiError>;

    /// Add a credential. It starts out inactive.
    async fn create_credential(
        &self,
        actor: &Actor,
        req: CreateCredentialRequest,
    ) -> Result<CredentialView, AgentApiError>;

    /// Edit a credential.
    async fn update_credential(
        &self,
        actor: &Actor,
        credential_id: Uuid,
        req: UpdateCredentialRequest,
    ) -> Result<CredentialView, AgentApiError>;

    /// Remove a credential. Removing the active one leaves the
    /// application with no active credential.
    async fn delete_credential(
        &self,
        actor: &Actor,
        credential_id: Uuid,
    ) -> Result<(), AgentApiError>;

    /// Make a credential the one the application uses, deactivating
    /// whichever was active.
    async fn activate_credential(
        &self,
        actor: &Actor,
        credential_id: Uuid,
    ) -> Result<CredentialView, AgentApiError>;

    /// Stop using a credential, leaving the application with none.
    async fn deactivate_credential(
        &self,
        actor: &Actor,
        credential_id: Uuid,
    ) -> Result<CredentialView, AgentApiError>;
}
