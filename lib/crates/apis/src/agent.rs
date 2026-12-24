//! Outbound port for the agent context.
//!
//! The agent context stores four things: the conversation tree the
//! desktop app renders, the LLM credentials the application calls a
//! model with, the custom agents the application initialises an
//! agent from, and the register of the tools the client apps offer.
//! They are exposed here as four independent port traits —
//! [`ConversationService`], [`CredentialService`],
//! [`CustomAgentService`] and [`RegisteredToolService`].
//!
//! They are separate traits because they have different permission
//! surfaces and different lifecycles. A conversation belongs to one
//! user and is scoped to them on every read and write. A credential
//! belongs to the application: shared by everyone, writable only by
//! an admin or a root, and read by a general user only through the
//! one active credential. A custom agent also belongs to the
//! application, and writing one requires the admin or root role —
//! but every authenticated caller may read one, because a
//! configuration nobody can read is a configuration nobody can use.
//! The registered tools are shared the same way, for the same reason:
//! a catalogue of the application's tools that nobody can read is one
//! nobody can use.
//!
//! All supporting types (`Actor`, `AgentApiError`, the request /
//! view DTOs) are defined alongside the traits so a single
//! `use apis::agent::*;` brings the whole contract into scope.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::str::FromStr;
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

/// Error surface returned by every [`ConversationService`],
/// [`CredentialService`] and [`CustomAgentService`] method.
///
/// Adapters map backend-specific errors (e.g. `agent::UsecaseError`)
/// into this type at the implementation boundary.
///
/// Note the deliberate split between [`AgentApiError::NotFound`] and
/// [`AgentApiError::Forbidden`]. A conversation belonging to someone
/// else is *not found* — the server does not confirm that it exists.
/// A credential write by a caller without the admin or root role is
/// *forbidden* — the credential is shared, so its existence is not a
/// secret. The same holds for a custom agent write.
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

    #[error("custom agent code already exists: {0}")]
    DuplicateCode(String),

    #[error("registered tool code already exists: {0}")]
    DuplicateRegisteredToolCode(String),

    #[error("agent mission already exists for {project_code}/{mission_kind}/{mission_code}")]
    DuplicateAgentMission {
        project_code: String,
        mission_kind: AgentMissionKind,
        mission_code: String,
    },

    #[error("an agent mission attempt already exists for {agent_mission_id}/{owner}")]
    DuplicateAgentMissionAttempt {
        agent_mission_id: Uuid,
        owner: String,
    },

    #[error("project not found: {0}")]
    ProjectNotFound(String),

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
/// root of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnView {
    pub id: Uuid,
    pub parent_turn_id: Option<Uuid>,
    pub role: TurnRole,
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

/// A named, reusable configuration of the agent.
///
/// A custom agent carries a preamble — the instructions an agent is
/// started from — and the names of the tools it may call. It has no
/// identifier but its `code`: the code names it, and nothing else
/// does.
///
/// The tool names are names and nothing more. A tool's description
/// and argument schema already have an owner — the desktop, where
/// the tool's body lives — and the registry carries no copy of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomAgentView {
    pub code: String,
    pub description: String,
    pub preamble: String,
    /// The names of the tools this custom agent may call. An empty
    /// list is a custom agent that names no tools, not a missing one.
    pub tools: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// List of the application's custom agents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomAgentList {
    pub custom_agents: Vec<CustomAgentView>,
}

/// A record of a tool one client app registered.
///
/// A registered tool carries the code the model calls the tool by, the
/// description the model reads to decide whether to call it, and the
/// client app that owns it. It has no identifier but its `code`: the
/// code names it, and nothing else does.
///
/// It is a record of a capability, not the capability. The tool's body
/// is a closure in the client app, and it never travels; the
/// description does travel, and the client app that owns the tool is
/// its producer — so the register is where the description is kept. The
/// desktop carries its own copy of the description until it reads the
/// register, and that copy is the duplicate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredToolView {
    pub code: String,
    pub description: String,
    /// The client app that owns the tool.
    pub client: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// List of the application's registered tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredToolList {
    pub registered_tools: Vec<RegisteredToolView>,
}

/// The kind of work an agent mission covers.
///
/// The kinds are finer than the kinds a *mission* covers: writing a
/// specification and writing the programs that follow it are different
/// work, done from different prompts, and the agent is set to one of
/// them at a time. There is no plain "sdtm" agent mission and no plain
/// "adam" one.
///
/// Mirrors `agent::domain::AgentMissionKind`. The two enums are kept
/// in sync layer by layer — adapter implementations convert losslessly
/// via the matching `From` impls in the agent crate.
///
/// The assignment is the one kind that is not a family of work: it is
/// the work of changing who is on a mission, and its mission code
/// names what the work applies to rather than one piece of work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AgentMissionKind {
    Crf,
    SdtmSpec,
    SdtmProgramming,
    AdamSpec,
    AdamProgramming,
    Tfl,
    Assignment,
}

impl AgentMissionKind {
    /// The kind as it is written down: in the database column, and on
    /// the wire.
    pub const fn as_str(self) -> &'static str {
        match self {
            AgentMissionKind::Crf => "crf",
            AgentMissionKind::SdtmSpec => "sdtm_spec",
            AgentMissionKind::SdtmProgramming => "sdtm_programming",
            AgentMissionKind::AdamSpec => "adam_spec",
            AgentMissionKind::AdamProgramming => "adam_programming",
            AgentMissionKind::Tfl => "tfl",
            AgentMissionKind::Assignment => "assignment",
        }
    }
}

impl std::fmt::Display for AgentMissionKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AgentMissionKind {
    type Err = AgentApiError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "crf" => Ok(AgentMissionKind::Crf),
            "sdtm_spec" => Ok(AgentMissionKind::SdtmSpec),
            "sdtm_programming" => Ok(AgentMissionKind::SdtmProgramming),
            "adam_spec" => Ok(AgentMissionKind::AdamSpec),
            "adam_programming" => Ok(AgentMissionKind::AdamProgramming),
            "tfl" => Ok(AgentMissionKind::Tfl),
            "assignment" => Ok(AgentMissionKind::Assignment),
            other => Err(AgentApiError::Validation(format!(
                "unknown agent mission kind: {}",
                other
            ))),
        }
    }
}

/// A unit of work the agent is set to do inside a project.
///
/// An agent mission is named by its project, its kind and its code,
/// and it carries the agent's own account of what it did. The summary
/// is absent while the work is still to be done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentMissionView {
    pub id: Uuid,
    pub project_code: String,
    pub mission_kind: AgentMissionKind,
    pub mission_code: String,
    /// The agent's own account of what it did on the work. `None`
    /// while the work is still to be done.
    pub mission_summary: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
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

/// Input for [`CustomAgentService::create_custom_agent`].
///
/// All four fields are required. `code` names the custom agent and
/// cannot be changed afterwards; `tools` may be empty, which is a
/// custom agent that names no tools.
#[derive(Debug, Clone)]
pub struct CreateCustomAgentRequest {
    pub code: String,
    pub description: String,
    pub preamble: String,
    pub tools: Vec<String>,
}

/// Input for [`CustomAgentService::update_custom_agent`].
///
/// Every field is optional, so only the fields that actually changed
/// need to be supplied. `tools` is a collection, so `None` means
/// "leave the tools alone" and `Some(vec![])` means "this custom
/// agent names no tools".
///
/// The code is absent: it is the custom agent's identity, and it does
/// not change.
#[derive(Debug, Clone, Default)]
pub struct UpdateCustomAgentRequest {
    pub description: Option<String>,
    pub preamble: Option<String>,
    pub tools: Option<Vec<String>>,
}

/// Input for [`RegisteredToolService::create_registered_tool`].
///
/// All three fields are required. `code` names the registered tool and
/// cannot be changed afterwards.
#[derive(Debug, Clone)]
pub struct CreateRegisteredToolRequest {
    pub code: String,
    pub description: String,
    /// The client app that owns the tool.
    pub client: String,
}

/// Input for [`RegisteredToolService::update_registered_tool`].
///
/// Every field is optional, so only the fields that actually changed
/// need to be supplied.
///
/// The code is absent: it is the registered tool's identity, and it does
/// not change.
#[derive(Debug, Clone, Default)]
pub struct UpdateRegisteredToolRequest {
    pub description: Option<String>,
    pub client: Option<String>,
}

/// Input for [`AgentMissionService::create_agent_mission`].
///
/// The summary is absent: the work has not been done yet, and the
/// account of it is written when it is.
#[derive(Debug, Clone)]
pub struct CreateAgentMissionRequest {
    pub project_code: String,
    pub mission_kind: AgentMissionKind,
    pub mission_code: String,
}

/// Input for [`AgentMissionService::batch_create_agent_missions`].
///
/// Every agent mission in the batch shares one project and one kind,
/// and differs only in its mission code. The summary is absent: the
/// work has not been done yet, and the account of it is written when
/// it is.
#[derive(Debug, Clone)]
pub struct BatchCreateAgentMissionsRequest {
    pub project_code: String,
    pub mission_kind: AgentMissionKind,
    pub mission_codes: Vec<String>,
}

/// One attempt at an agent mission.
///
/// An attempt is the record of work actually done: who did it, under
/// which custom agent, and in which conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentMissionAttemptView {
    pub id: Uuid,
    /// The work being attempted.
    pub agent_mission_id: Uuid,
    /// Who owns the attempt: a user's code, or the reserved `system`
    /// word for the work the application does on its own.
    pub owner: String,
    /// The custom agent the work ran under.
    pub custom_agent_code: String,
    /// The conversation the work happened in.
    pub conversation_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Query for [`AgentMissionService::list_agent_missions`].
///
/// The kind narrows the list to one kind of work. It is absent for
/// every kind the project holds.
#[derive(Debug, Clone)]
pub struct ListAgentMissionsRequest {
    pub project_code: String,
    pub mission_kind: Option<AgentMissionKind>,
}

/// Input for [`AgentMissionService::update_agent_mission_summary`].
///
/// The summary is the agent's own account of what it did on the work.
/// It is written when the work is done; it is not a placeholder
/// filled in at the start.
#[derive(Debug, Clone)]
pub struct UpdateAgentMissionSummaryRequest {
    pub mission_summary: String,
}

/// Input for [`AgentMissionService::create_agent_mission_attempt`].
///
/// The owner is the caller's own code, or the reserved `system` word
/// for the work the application does on its own — and only an admin or
/// a root may record work under that word.
#[derive(Debug, Clone)]
pub struct CreateAgentMissionAttemptRequest {
    pub agent_mission_id: Uuid,
    pub owner: String,
    pub custom_agent_code: String,
    pub conversation_id: Uuid,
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

/// Outbound port for the application's custom agents.
///
/// Custom agents are shared by the whole application: they belong to
/// no user. Every authenticated caller may read one — a
/// configuration nobody can read is a configuration nobody can use —
/// but writing one requires the admin or root role.
///
/// A custom agent is named by its code, and the code is its only
/// identity. It cannot be changed, and it is what every operation
/// here addresses it by.
#[async_trait]
pub trait CustomAgentService: Send + Sync {
    /// Every custom agent the application holds, ordered by code.
    async fn list_custom_agents(&self, actor: &Actor) -> Result<CustomAgentList, AgentApiError>;

    /// One custom agent by its code.
    async fn get_custom_agent(
        &self,
        actor: &Actor,
        code: &str,
    ) -> Result<CustomAgentView, AgentApiError>;

    /// Add a custom agent. Its code must not already be taken.
    async fn create_custom_agent(
        &self,
        actor: &Actor,
        req: CreateCustomAgentRequest,
    ) -> Result<CustomAgentView, AgentApiError>;

    /// Edit a custom agent's description, preamble or tools.
    async fn update_custom_agent(
        &self,
        actor: &Actor,
        code: &str,
        req: UpdateCustomAgentRequest,
    ) -> Result<CustomAgentView, AgentApiError>;

    /// Remove a custom agent.
    async fn delete_custom_agent(&self, actor: &Actor, code: &str) -> Result<(), AgentApiError>;
}

/// Outbound port for the application's registered tools.
///
/// The registered tools are shared by the whole application: they belong
/// to no user. Every authenticated caller may read one — a catalogue of
/// the application's tools nobody can read is one nobody can use — but
/// writing one requires the admin or root role.
///
/// A registered tool is named by its code, and the code is its only
/// identity. It cannot be changed, and it is what every operation here
/// addresses it by.
#[async_trait]
pub trait RegisteredToolService: Send + Sync {
    /// Every registered tool the application holds, ordered by code.
    async fn list_registered_tools(
        &self,
        actor: &Actor,
    ) -> Result<RegisteredToolList, AgentApiError>;

    /// One registered tool by its code.
    async fn get_registered_tool(
        &self,
        actor: &Actor,
        code: &str,
    ) -> Result<RegisteredToolView, AgentApiError>;

    /// Add a registered tool. Its code must not already be taken.
    async fn create_registered_tool(
        &self,
        actor: &Actor,
        req: CreateRegisteredToolRequest,
    ) -> Result<RegisteredToolView, AgentApiError>;

    /// Edit a registered tool's description or client.
    async fn update_registered_tool(
        &self,
        actor: &Actor,
        code: &str,
        req: UpdateRegisteredToolRequest,
    ) -> Result<RegisteredToolView, AgentApiError>;

    /// Remove a registered tool.
    async fn delete_registered_tool(&self, actor: &Actor, code: &str) -> Result<(), AgentApiError>;
}

/// Outbound port for the agent missions — the work the agent is set to
/// do.
///
/// An agent mission belongs to a project, not to a person. Writing one
/// — creating it, correcting it or withdrawing it — requires the
/// leader of that project, the same rule the mission crate keeps for
/// the missions of a project. Reading one is open to every
/// authenticated caller: the agent mission is the project's work, and
/// its existence is not a secret.
///
/// An agent mission is named by its project, its kind and its code,
/// and those three are unique together.
#[async_trait]
pub trait AgentMissionService: Send + Sync {
    /// Add an agent mission: the work the agent is set to do inside a
    /// project.
    ///
    /// Fails with [`AgentApiError::DuplicateAgentMission`] when the
    /// project, the kind and the code are already taken.
    async fn create_agent_mission(
        &self,
        actor: &Actor,
        req: CreateAgentMissionRequest,
    ) -> Result<AgentMissionView, AgentApiError>;

    /// Add several agent missions at once: the work the agent is set
    /// to do, sharing one project and one kind and differing only in
    /// their mission code.
    ///
    /// The batch is atomic: either every code lands or none of them
    /// does. A code that is already taken — against a stored agent
    /// mission or against another code in the same batch — fails the
    /// whole batch and names the offending code.
    async fn batch_create_agent_missions(
        &self,
        actor: &Actor,
        req: BatchCreateAgentMissionsRequest,
    ) -> Result<Vec<AgentMissionView>, AgentApiError>;

    /// One agent mission by its id.
    async fn get_agent_mission(
        &self,
        actor: &Actor,
        agent_mission_id: Uuid,
    ) -> Result<AgentMissionView, AgentApiError>;

    /// The agent missions of a project, optionally of one kind only.
    ///
    /// The list is ordered the same way every time: by project, then
    /// kind, then code.
    async fn list_agent_missions(
        &self,
        actor: &Actor,
        req: ListAgentMissionsRequest,
    ) -> Result<Vec<AgentMissionView>, AgentApiError>;

    /// One agent mission by the project, the kind and the code that
    /// name it.
    async fn get_agent_mission_by_natural_key(
        &self,
        actor: &Actor,
        project_code: &str,
        mission_kind: AgentMissionKind,
        mission_code: &str,
    ) -> Result<AgentMissionView, AgentApiError>;

    /// Record an attempt: the work that has been started on an agent
    /// mission.
    ///
    /// The owner must be the caller's own code, or the reserved
    /// `system` word — which only an admin or a root may record work
    /// under. One owner holds one attempt on one agent mission.
    async fn create_agent_mission_attempt(
        &self,
        actor: &Actor,
        req: CreateAgentMissionAttemptRequest,
    ) -> Result<AgentMissionAttemptView, AgentApiError>;

    /// One attempt by its id.
    async fn get_agent_mission_attempt(
        &self,
        actor: &Actor,
        attempt_id: Uuid,
    ) -> Result<AgentMissionAttemptView, AgentApiError>;

    /// The attempts made on one agent mission.
    ///
    /// A leader of the project sees all of them; anybody else sees
    /// only their own.
    async fn list_agent_mission_attempts(
        &self,
        actor: &Actor,
        agent_mission_id: Uuid,
    ) -> Result<Vec<AgentMissionAttemptView>, AgentApiError>;

    /// Remove an attempt.
    async fn delete_agent_mission_attempt(
        &self,
        actor: &Actor,
        attempt_id: Uuid,
    ) -> Result<(), AgentApiError>;

    /// Write the agent's account of what it did onto the agent mission.
    ///
    /// A leader of the project may write it, and so may the owner of
    /// an attempt on it.
    async fn update_agent_mission_summary(
        &self,
        actor: &Actor,
        agent_mission_id: Uuid,
        req: UpdateAgentMissionSummaryRequest,
    ) -> Result<AgentMissionView, AgentApiError>;

    /// Withdraw the work: remove the agent mission and its attempts.
    ///
    /// Requires the leader of the project, the same rule the create
    /// obeys.
    async fn delete_agent_mission(
        &self,
        actor: &Actor,
        agent_mission_id: Uuid,
    ) -> Result<(), AgentApiError>;
}
