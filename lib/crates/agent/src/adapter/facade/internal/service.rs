//! Adapters that implement the `apis::agent` ports over the agent
//! crate's usecases.
//!
//! Each adapter is generic over the storage ports, so the same impl
//! serves every backend.

use apis::agent::{
    Actor, AgentApiError, AgentMissionAttemptView, AgentMissionKind, AgentMissionService,
    AgentMissionView, BatchCreateAgentMissionsRequest, ConversationList, ConversationService,
    ConversationSummaryView, ConversationView, CreateAgentMissionAttemptRequest,
    CreateAgentMissionRequest, CreateConversationRequest, CreateCredentialRequest,
    CreateCustomAgentRequest, CreateRegisteredToolRequest, CreateSummaryRequest, CredentialList,
    CredentialService, CredentialView, CustomAgentList, CustomAgentService, CustomAgentView,
    ForkRequest, ListAgentMissionsRequest, PartData, PartKind, PartView, RecordReplyRequest,
    RegisteredToolList, RegisteredToolService, RegisteredToolView, SendMessageRequest,
    SetSystemPromptRequest, SummaryView, SwitchBranchRequest, TurnRole, TurnView,
    UpdateAgentMissionSummaryRequest, UpdateCredentialRequest, UpdateCustomAgentRequest,
    UpdateRegisteredToolRequest,
};
use async_trait::async_trait;

use crate::domain::{
    AgentMissionAttemptRepository, AgentMissionRepository, ConversationRepository,
    CredentialRepository, CustomAgentRepository, DomainError, ProjectLookup,
    RegisteredToolRepository,
};
use crate::usecase::commands::{
    BatchCreateAgentMissions, CreateAgentMission, CreateAgentMissionAttempt, CreateConversation,
    CreateCredential, CreateCustomAgent, CreateRegisteredTool, CreateSummary, Fork, RecordReply,
    ReplyPart, SendMessage, SetSystemPrompt, SwitchBranch, UpdateAgentMissionSummary,
    UpdateCredential, UpdateCustomAgent, UpdateRegisteredTool,
};
use crate::usecase::error::UsecaseError;
use crate::usecase::{
    AgentMissionUsecase, ConversationUsecase, CredentialUsecase, CustomAgentUsecase,
    RegisteredToolUsecase,
};

/// Adapter that implements [`ConversationService`] over a
/// [`ConversationUsecase`].
pub struct ConversationServiceImpl<C, R> {
    usecase: ConversationUsecase<C, R>,
}

impl<C, R> ConversationServiceImpl<C, R>
where
    C: ConversationRepository,
    R: CredentialRepository,
{
    /// Build a new `ConversationServiceImpl` wrapping the supplied
    /// usecase.
    pub fn new(usecase: ConversationUsecase<C, R>) -> Self {
        Self { usecase }
    }
}

/// Adapter that implements [`CredentialService`] over a
/// [`CredentialUsecase`].
pub struct CredentialServiceImpl<C> {
    usecase: CredentialUsecase<C>,
}

impl<C> CredentialServiceImpl<C>
where
    C: CredentialRepository,
{
    /// Build a new `CredentialServiceImpl` wrapping the supplied
    /// usecase.
    pub fn new(usecase: CredentialUsecase<C>) -> Self {
        Self { usecase }
    }
}

/// Adapter that implements [`CustomAgentService`] over a
/// [`CustomAgentUsecase`].
pub struct CustomAgentServiceImpl<R> {
    usecase: CustomAgentUsecase<R>,
}

impl<R> CustomAgentServiceImpl<R>
where
    R: CustomAgentRepository,
{
    /// Build a new `CustomAgentServiceImpl` wrapping the supplied
    /// usecase.
    pub fn new(usecase: CustomAgentUsecase<R>) -> Self {
        Self { usecase }
    }
}

/// Adapter that implements [`RegisteredToolService`] over a
/// [`RegisteredToolUsecase`].
pub struct RegisteredToolServiceImpl<R> {
    usecase: RegisteredToolUsecase<R>,
}

impl<R> RegisteredToolServiceImpl<R>
where
    R: RegisteredToolRepository,
{
    /// Build a new `RegisteredToolServiceImpl` wrapping the supplied
    /// usecase.
    pub fn new(usecase: RegisteredToolUsecase<R>) -> Self {
        Self { usecase }
    }
}

/// Adapter that implements [`AgentMissionService`] over an
/// [`AgentMissionUsecase`].
pub struct AgentMissionServiceImpl<M, A, P> {
    usecase: AgentMissionUsecase<M, A, P>,
}

impl<M, A, P> AgentMissionServiceImpl<M, A, P>
where
    M: AgentMissionRepository,
    A: AgentMissionAttemptRepository,
    P: ProjectLookup,
{
    /// Build a new `AgentMissionServiceImpl` wrapping the supplied
    /// usecase.
    pub fn new(usecase: AgentMissionUsecase<M, A, P>) -> Self {
        Self { usecase }
    }
}

/// Translate a [`UsecaseError`] into the API's [`AgentApiError`].
impl From<UsecaseError> for AgentApiError {
    fn from(err: UsecaseError) -> Self {
        match err {
            UsecaseError::Validation(domain) => match domain {
                // A code that is taken is a conflict with the world,
                // however it was found: a code already stored, or a
                // code repeated in the same batch. The usecase found
                // the second one before it reached a port, but the
                // caller sees one kind of "taken".
                DomainError::DuplicateAgentMission {
                    project_code,
                    mission_kind,
                    mission_code,
                } => AgentApiError::DuplicateAgentMission {
                    project_code,
                    mission_kind: to_api_agent_mission_kind(mission_kind),
                    mission_code,
                },
                other => AgentApiError::Validation(other.to_string()),
            },
            UsecaseError::Forbidden => AgentApiError::Forbidden,
            UsecaseError::Repository(domain) => match domain {
                DomainError::ConversationNotFound
                | DomainError::TurnNotFound
                | DomainError::CredentialNotFound
                | DomainError::CustomAgentNotFound
                | DomainError::RegisteredToolNotFound
                | DomainError::AgentMissionNotFound
                | DomainError::AgentMissionAttemptNotFound
                | DomainError::NotFound => AgentApiError::NotFound,
                DomainError::NoActiveCredential => AgentApiError::NoActiveCredential,
                DomainError::DuplicateName(name) => AgentApiError::DuplicateName(name),
                DomainError::DuplicateCode(code) => AgentApiError::DuplicateCode(code),
                DomainError::DuplicateRegisteredToolCode(code) => {
                    AgentApiError::DuplicateRegisteredToolCode(code)
                }
                DomainError::DuplicateAgentMission {
                    project_code,
                    mission_kind,
                    mission_code,
                } => AgentApiError::DuplicateAgentMission {
                    project_code,
                    mission_kind: to_api_agent_mission_kind(mission_kind),
                    mission_code,
                },
                DomainError::DuplicateAgentMissionAttempt {
                    agent_mission_id,
                    owner,
                } => AgentApiError::DuplicateAgentMissionAttempt {
                    agent_mission_id,
                    owner,
                },
                DomainError::ProjectNotFound(code) => AgentApiError::ProjectNotFound(code),
                other => AgentApiError::Repository(other.to_string()),
            },
        }
    }
}

/// Map the domain's agent mission kind onto the API's.
fn to_api_agent_mission_kind(kind: crate::domain::AgentMissionKind) -> AgentMissionKind {
    match kind {
        crate::domain::AgentMissionKind::Crf => AgentMissionKind::Crf,
        crate::domain::AgentMissionKind::SdtmSpec => AgentMissionKind::SdtmSpec,
        crate::domain::AgentMissionKind::SdtmProgramming => AgentMissionKind::SdtmProgramming,
        crate::domain::AgentMissionKind::AdamSpec => AgentMissionKind::AdamSpec,
        crate::domain::AgentMissionKind::AdamProgramming => AgentMissionKind::AdamProgramming,
        crate::domain::AgentMissionKind::Tfl => AgentMissionKind::Tfl,
        crate::domain::AgentMissionKind::Assignment => AgentMissionKind::Assignment,
    }
}

/// Map the API's agent mission kind onto the domain's.
fn from_api_agent_mission_kind(kind: AgentMissionKind) -> crate::domain::AgentMissionKind {
    match kind {
        AgentMissionKind::Crf => crate::domain::AgentMissionKind::Crf,
        AgentMissionKind::SdtmSpec => crate::domain::AgentMissionKind::SdtmSpec,
        AgentMissionKind::SdtmProgramming => crate::domain::AgentMissionKind::SdtmProgramming,
        AgentMissionKind::AdamSpec => crate::domain::AgentMissionKind::AdamSpec,
        AgentMissionKind::AdamProgramming => crate::domain::AgentMissionKind::AdamProgramming,
        AgentMissionKind::Tfl => crate::domain::AgentMissionKind::Tfl,
        AgentMissionKind::Assignment => crate::domain::AgentMissionKind::Assignment,
    }
}

/// Map the domain's turn role onto the API's.
fn to_api_turn_role(role: crate::domain::TurnRole) -> TurnRole {
    match role {
        crate::domain::TurnRole::User => TurnRole::User,
        crate::domain::TurnRole::Agent => TurnRole::Agent,
        crate::domain::TurnRole::System => TurnRole::System,
    }
}

/// Map the domain's part kind onto the API's.
fn to_api_part_kind(kind: crate::domain::PartKind) -> PartKind {
    match kind {
        crate::domain::PartKind::Text => PartKind::Text,
        crate::domain::PartKind::Reasoning => PartKind::Reasoning,
        crate::domain::PartKind::ToolCall => PartKind::ToolCall,
        crate::domain::PartKind::ToolResult => PartKind::ToolResult,
        crate::domain::PartKind::Error => PartKind::Error,
    }
}

/// Map the API's part kind onto the domain's.
fn to_domain_part_kind(kind: PartKind) -> crate::domain::PartKind {
    match kind {
        PartKind::Text => crate::domain::PartKind::Text,
        PartKind::Reasoning => crate::domain::PartKind::Reasoning,
        PartKind::ToolCall => crate::domain::PartKind::ToolCall,
        PartKind::ToolResult => crate::domain::PartKind::ToolResult,
        PartKind::Error => crate::domain::PartKind::Error,
    }
}

/// Map the API's part data onto the domain's reply part.
fn to_reply_part(part: PartData) -> ReplyPart {
    ReplyPart {
        kind: to_domain_part_kind(part.kind),
        text: part.text,
        data: part.data,
    }
}

/// Project the usecase's part view onto the API's part view.
fn part_view_from(view: crate::usecase::PartView) -> PartView {
    PartView {
        id: view.id,
        ordinal: view.ordinal,
        kind: to_api_part_kind(view.kind),
        text: view.text,
        data: view.data,
    }
}

/// Project the usecase's turn view onto the API's turn view.
fn turn_view_from(view: crate::usecase::TurnView) -> TurnView {
    TurnView {
        id: view.id,
        parent_turn_id: view.parent_turn_id,
        role: to_api_turn_role(view.role),
        created_at: view.created_at,
        parts: view.parts.into_iter().map(part_view_from).collect(),
    }
}

/// Project the usecase's summary view onto the API's summary view.
fn summary_view_from(view: crate::usecase::SummaryView) -> SummaryView {
    SummaryView {
        id: view.id,
        upto_turn_id: view.upto_turn_id,
        text: view.text,
        created_at: view.created_at,
    }
}

/// Project the usecase's conversation onto the API's conversation view.
fn conversation_view_from(view: crate::usecase::ConversationView) -> ConversationView {
    ConversationView {
        id: view.id,
        owner_code: view.owner_code,
        title: view.title,
        current_leaf_turn_id: view.current_leaf_turn_id,
        created_at: view.created_at,
        updated_at: view.updated_at,
        turns: view.turns.into_iter().map(turn_view_from).collect(),
        active_path: view.active_path,
        summaries: view.summaries.into_iter().map(summary_view_from).collect(),
    }
}

/// Project the usecase's conversation summary onto the API's.
fn conversation_summary_view_from(
    view: crate::usecase::ConversationSummaryView,
) -> ConversationSummaryView {
    ConversationSummaryView {
        id: view.id,
        title: view.title,
        preview: view.preview,
        current_leaf_turn_id: view.current_leaf_turn_id,
        created_at: view.created_at,
        updated_at: view.updated_at,
    }
}

/// Project the usecase's credential onto the API's credential view.
fn credential_view_from(view: crate::usecase::CredentialView) -> CredentialView {
    CredentialView {
        id: view.id,
        name: view.name,
        base_url: view.base_url,
        api_key: view.api_key,
        model_id: view.model_id,
        context_window: view.context_window,
        is_active: view.is_active,
        created_at: view.created_at,
        updated_at: view.updated_at,
    }
}

/// Project the usecase's custom agent onto the API's custom agent view.
fn custom_agent_view_from(view: crate::usecase::CustomAgentView) -> CustomAgentView {
    CustomAgentView {
        code: view.code,
        description: view.description,
        preamble: view.preamble,
        tools: view.tools,
        created_at: view.created_at,
        updated_at: view.updated_at,
    }
}

/// Project the usecase's registered tool onto the API's registered tool
/// view.
fn registered_tool_view_from(view: crate::usecase::RegisteredToolView) -> RegisteredToolView {
    RegisteredToolView {
        code: view.code,
        description: view.description,
        client: view.client,
        created_at: view.created_at,
        updated_at: view.updated_at,
    }
}

#[async_trait]
impl<C, R> ConversationService for ConversationServiceImpl<C, R>
where
    C: ConversationRepository,
    R: CredentialRepository,
{
    async fn list_conversations(&self, actor: &Actor) -> Result<ConversationList, AgentApiError> {
        let views = self.usecase.list(actor).await?;
        Ok(ConversationList {
            conversations: views
                .into_iter()
                .map(conversation_summary_view_from)
                .collect(),
        })
    }

    async fn create_conversation(
        &self,
        actor: &Actor,
        req: CreateConversationRequest,
    ) -> Result<ConversationView, AgentApiError> {
        let view = self
            .usecase
            .create(
                actor,
                CreateConversation {
                    system_prompt: req.system_prompt,
                },
            )
            .await?;
        Ok(conversation_view_from(view))
    }

    async fn get_conversation(
        &self,
        actor: &Actor,
        conversation_id: uuid::Uuid,
    ) -> Result<ConversationView, AgentApiError> {
        let view = self.usecase.get(actor, conversation_id).await?;
        Ok(conversation_view_from(view))
    }

    async fn delete_conversation(
        &self,
        actor: &Actor,
        conversation_id: uuid::Uuid,
    ) -> Result<(), AgentApiError> {
        self.usecase.delete(actor, conversation_id).await?;
        Ok(())
    }

    async fn send_message(
        &self,
        actor: &Actor,
        conversation_id: uuid::Uuid,
        req: SendMessageRequest,
    ) -> Result<TurnView, AgentApiError> {
        let view = self
            .usecase
            .send_message(
                actor,
                conversation_id,
                SendMessage {
                    turn_id: req.turn_id,
                    text: req.text,
                },
            )
            .await?;
        Ok(turn_view_from(view))
    }

    async fn record_reply(
        &self,
        actor: &Actor,
        conversation_id: uuid::Uuid,
        req: RecordReplyRequest,
    ) -> Result<TurnView, AgentApiError> {
        let view = self
            .usecase
            .record_reply(
                actor,
                conversation_id,
                RecordReply {
                    turn_id: req.turn_id,
                    parent_turn_id: req.parent_turn_id,
                    parts: req.parts.into_iter().map(to_reply_part).collect(),
                },
            )
            .await?;
        Ok(turn_view_from(view))
    }

    async fn fork(
        &self,
        actor: &Actor,
        conversation_id: uuid::Uuid,
        req: ForkRequest,
    ) -> Result<TurnView, AgentApiError> {
        let view = self
            .usecase
            .fork(
                actor,
                conversation_id,
                Fork {
                    turn_id: req.turn_id,
                    from_turn_id: req.from_turn_id,
                    text: req.text,
                },
            )
            .await?;
        Ok(turn_view_from(view))
    }

    async fn switch_branch(
        &self,
        actor: &Actor,
        conversation_id: uuid::Uuid,
        req: SwitchBranchRequest,
    ) -> Result<(), AgentApiError> {
        self.usecase
            .switch_branch(
                actor,
                conversation_id,
                SwitchBranch {
                    leaf_turn_id: req.leaf_turn_id,
                },
            )
            .await?;
        Ok(())
    }

    async fn set_system_prompt(
        &self,
        actor: &Actor,
        conversation_id: uuid::Uuid,
        req: SetSystemPromptRequest,
    ) -> Result<(), AgentApiError> {
        self.usecase
            .set_system_prompt(
                actor,
                conversation_id,
                SetSystemPrompt {
                    system_prompt: req.system_prompt,
                },
            )
            .await?;
        Ok(())
    }

    async fn create_summary(
        &self,
        actor: &Actor,
        conversation_id: uuid::Uuid,
        req: CreateSummaryRequest,
    ) -> Result<SummaryView, AgentApiError> {
        let view = self
            .usecase
            .create_summary(
                actor,
                conversation_id,
                CreateSummary {
                    upto_turn_id: req.upto_turn_id,
                    text: req.text,
                },
            )
            .await?;
        Ok(summary_view_from(view))
    }
}

#[async_trait]
impl<C> CredentialService for CredentialServiceImpl<C>
where
    C: CredentialRepository,
{
    async fn list_credentials(&self, actor: &Actor) -> Result<CredentialList, AgentApiError> {
        let views = self.usecase.list(actor).await?;
        Ok(CredentialList {
            credentials: views.into_iter().map(credential_view_from).collect(),
        })
    }

    async fn get_credential(
        &self,
        actor: &Actor,
        credential_id: uuid::Uuid,
    ) -> Result<CredentialView, AgentApiError> {
        let view = self.usecase.get(actor, credential_id).await?;
        Ok(credential_view_from(view))
    }

    async fn get_active_credential(&self, actor: &Actor) -> Result<CredentialView, AgentApiError> {
        let view = self.usecase.get_active(actor).await?;
        Ok(credential_view_from(view))
    }

    async fn create_credential(
        &self,
        actor: &Actor,
        req: CreateCredentialRequest,
    ) -> Result<CredentialView, AgentApiError> {
        let view = self
            .usecase
            .create(
                actor,
                CreateCredential {
                    name: req.name,
                    base_url: req.base_url,
                    api_key: req.api_key,
                    model_id: req.model_id,
                    context_window: req.context_window,
                },
            )
            .await?;
        Ok(credential_view_from(view))
    }

    async fn update_credential(
        &self,
        actor: &Actor,
        credential_id: uuid::Uuid,
        req: UpdateCredentialRequest,
    ) -> Result<CredentialView, AgentApiError> {
        let view = self
            .usecase
            .update(
                actor,
                credential_id,
                UpdateCredential {
                    name: req.name,
                    base_url: req.base_url,
                    api_key: req.api_key,
                    model_id: req.model_id,
                    context_window: req.context_window,
                },
            )
            .await?;
        Ok(credential_view_from(view))
    }

    async fn delete_credential(
        &self,
        actor: &Actor,
        credential_id: uuid::Uuid,
    ) -> Result<(), AgentApiError> {
        self.usecase.delete(actor, credential_id).await?;
        Ok(())
    }

    async fn activate_credential(
        &self,
        actor: &Actor,
        credential_id: uuid::Uuid,
    ) -> Result<CredentialView, AgentApiError> {
        let view = self.usecase.activate(actor, credential_id).await?;
        Ok(credential_view_from(view))
    }

    async fn deactivate_credential(
        &self,
        actor: &Actor,
        credential_id: uuid::Uuid,
    ) -> Result<CredentialView, AgentApiError> {
        let view = self.usecase.deactivate(actor, credential_id).await?;
        Ok(credential_view_from(view))
    }
}

#[async_trait]
impl<R> CustomAgentService for CustomAgentServiceImpl<R>
where
    R: CustomAgentRepository,
{
    async fn list_custom_agents(&self, actor: &Actor) -> Result<CustomAgentList, AgentApiError> {
        let views = self.usecase.list(actor).await?;
        Ok(CustomAgentList {
            custom_agents: views.into_iter().map(custom_agent_view_from).collect(),
        })
    }

    async fn get_custom_agent(
        &self,
        actor: &Actor,
        code: &str,
    ) -> Result<CustomAgentView, AgentApiError> {
        let view = self.usecase.get(actor, code).await?;
        Ok(custom_agent_view_from(view))
    }

    async fn create_custom_agent(
        &self,
        actor: &Actor,
        req: CreateCustomAgentRequest,
    ) -> Result<CustomAgentView, AgentApiError> {
        let view = self
            .usecase
            .create(
                actor,
                CreateCustomAgent {
                    code: req.code,
                    description: req.description,
                    preamble: req.preamble,
                    tools: req.tools,
                },
            )
            .await?;
        Ok(custom_agent_view_from(view))
    }

    async fn update_custom_agent(
        &self,
        actor: &Actor,
        code: &str,
        req: UpdateCustomAgentRequest,
    ) -> Result<CustomAgentView, AgentApiError> {
        let view = self
            .usecase
            .update(
                actor,
                UpdateCustomAgent {
                    code: code.to_string(),
                    description: req.description,
                    preamble: req.preamble,
                    tools: req.tools,
                },
            )
            .await?;
        Ok(custom_agent_view_from(view))
    }

    async fn delete_custom_agent(&self, actor: &Actor, code: &str) -> Result<(), AgentApiError> {
        self.usecase.delete(actor, code).await?;
        Ok(())
    }
}

#[async_trait]
impl<R> RegisteredToolService for RegisteredToolServiceImpl<R>
where
    R: RegisteredToolRepository,
{
    async fn list_registered_tools(
        &self,
        actor: &Actor,
    ) -> Result<RegisteredToolList, AgentApiError> {
        let views = self.usecase.list(actor).await?;
        Ok(RegisteredToolList {
            registered_tools: views.into_iter().map(registered_tool_view_from).collect(),
        })
    }

    async fn get_registered_tool(
        &self,
        actor: &Actor,
        code: &str,
    ) -> Result<RegisteredToolView, AgentApiError> {
        let view = self.usecase.get(actor, code).await?;
        Ok(registered_tool_view_from(view))
    }

    async fn create_registered_tool(
        &self,
        actor: &Actor,
        req: CreateRegisteredToolRequest,
    ) -> Result<RegisteredToolView, AgentApiError> {
        let view = self
            .usecase
            .create(
                actor,
                CreateRegisteredTool {
                    code: req.code,
                    description: req.description,
                    client: req.client,
                },
            )
            .await?;
        Ok(registered_tool_view_from(view))
    }

    async fn update_registered_tool(
        &self,
        actor: &Actor,
        code: &str,
        req: UpdateRegisteredToolRequest,
    ) -> Result<RegisteredToolView, AgentApiError> {
        let view = self
            .usecase
            .update(
                actor,
                UpdateRegisteredTool {
                    code: code.to_string(),
                    description: req.description,
                    client: req.client,
                },
            )
            .await?;
        Ok(registered_tool_view_from(view))
    }

    async fn delete_registered_tool(&self, actor: &Actor, code: &str) -> Result<(), AgentApiError> {
        self.usecase.delete(actor, code).await?;
        Ok(())
    }
}

/// Project the usecase's agent mission view onto the API's.
fn agent_mission_view_from(view: crate::usecase::AgentMissionView) -> AgentMissionView {
    AgentMissionView {
        id: view.id,
        project_code: view.project_code,
        mission_kind: to_api_agent_mission_kind(view.mission_kind),
        mission_code: view.mission_code,
        mission_summary: view.mission_summary,
        created_at: view.created_at,
        updated_at: view.updated_at,
    }
}

/// Project the usecase's attempt view onto the API's.
fn agent_mission_attempt_view_from(
    view: crate::usecase::AgentMissionAttemptView,
) -> AgentMissionAttemptView {
    AgentMissionAttemptView {
        id: view.id,
        agent_mission_id: view.agent_mission_id,
        owner: view.owner,
        custom_agent_code: view.custom_agent_code,
        conversation_id: view.conversation_id,
        created_at: view.created_at,
        updated_at: view.updated_at,
    }
}

#[async_trait]
impl<M, A, P> AgentMissionService for AgentMissionServiceImpl<M, A, P>
where
    M: AgentMissionRepository,
    A: AgentMissionAttemptRepository,
    P: ProjectLookup,
{
    async fn create_agent_mission(
        &self,
        actor: &Actor,
        req: CreateAgentMissionRequest,
    ) -> Result<AgentMissionView, AgentApiError> {
        let view = self
            .usecase
            .create(
                actor,
                CreateAgentMission {
                    project_code: req.project_code,
                    mission_kind: from_api_agent_mission_kind(req.mission_kind),
                    mission_code: req.mission_code,
                },
            )
            .await?;
        Ok(agent_mission_view_from(view))
    }

    async fn get_agent_mission(
        &self,
        actor: &Actor,
        agent_mission_id: uuid::Uuid,
    ) -> Result<AgentMissionView, AgentApiError> {
        let view = self.usecase.get(actor, agent_mission_id).await?;
        Ok(agent_mission_view_from(view))
    }

    async fn batch_create_agent_missions(
        &self,
        actor: &Actor,
        req: BatchCreateAgentMissionsRequest,
    ) -> Result<Vec<AgentMissionView>, AgentApiError> {
        let views = self
            .usecase
            .batch_create_agent_missions(
                actor,
                BatchCreateAgentMissions {
                    project_code: req.project_code,
                    mission_kind: from_api_agent_mission_kind(req.mission_kind),
                    mission_codes: req.mission_codes,
                },
            )
            .await?;
        Ok(views.into_iter().map(agent_mission_view_from).collect())
    }

    async fn list_agent_missions(
        &self,
        actor: &Actor,
        req: ListAgentMissionsRequest,
    ) -> Result<Vec<AgentMissionView>, AgentApiError> {
        let views = self
            .usecase
            .list(
                actor,
                &req.project_code,
                req.mission_kind.map(from_api_agent_mission_kind),
            )
            .await?;
        Ok(views.into_iter().map(agent_mission_view_from).collect())
    }

    async fn get_agent_mission_by_natural_key(
        &self,
        actor: &Actor,
        project_code: &str,
        mission_kind: AgentMissionKind,
        mission_code: &str,
    ) -> Result<AgentMissionView, AgentApiError> {
        let view = self
            .usecase
            .get_by_natural_key(
                actor,
                project_code,
                from_api_agent_mission_kind(mission_kind),
                mission_code,
            )
            .await?;
        Ok(agent_mission_view_from(view))
    }

    async fn create_agent_mission_attempt(
        &self,
        actor: &Actor,
        req: CreateAgentMissionAttemptRequest,
    ) -> Result<AgentMissionAttemptView, AgentApiError> {
        let view = self
            .usecase
            .create_attempt(
                actor,
                CreateAgentMissionAttempt {
                    agent_mission_id: req.agent_mission_id,
                    owner: req.owner,
                    custom_agent_code: req.custom_agent_code,
                    conversation_id: req.conversation_id,
                },
            )
            .await?;
        Ok(agent_mission_attempt_view_from(view))
    }

    async fn get_agent_mission_attempt(
        &self,
        actor: &Actor,
        attempt_id: uuid::Uuid,
    ) -> Result<AgentMissionAttemptView, AgentApiError> {
        let view = self.usecase.get_attempt(actor, attempt_id).await?;
        Ok(agent_mission_attempt_view_from(view))
    }

    async fn list_agent_mission_attempts(
        &self,
        actor: &Actor,
        agent_mission_id: uuid::Uuid,
    ) -> Result<Vec<AgentMissionAttemptView>, AgentApiError> {
        let views = self.usecase.list_attempts(actor, agent_mission_id).await?;
        Ok(views
            .into_iter()
            .map(agent_mission_attempt_view_from)
            .collect())
    }

    async fn delete_agent_mission_attempt(
        &self,
        actor: &Actor,
        attempt_id: uuid::Uuid,
    ) -> Result<(), AgentApiError> {
        self.usecase.delete_attempt(actor, attempt_id).await?;
        Ok(())
    }

    async fn update_agent_mission_summary(
        &self,
        actor: &Actor,
        agent_mission_id: uuid::Uuid,
        req: UpdateAgentMissionSummaryRequest,
    ) -> Result<AgentMissionView, AgentApiError> {
        let view = self
            .usecase
            .update_summary(
                actor,
                UpdateAgentMissionSummary {
                    agent_mission_id,
                    mission_summary: req.mission_summary,
                },
            )
            .await?;
        Ok(agent_mission_view_from(view))
    }

    async fn delete_agent_mission(
        &self,
        actor: &Actor,
        agent_mission_id: uuid::Uuid,
    ) -> Result<(), AgentApiError> {
        self.usecase.delete(actor, agent_mission_id).await?;
        Ok(())
    }
}
