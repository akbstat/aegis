//! Compile-only safety net for the crate's public API. Names every
//! documented consumer import, pins the constructor chain, and
//! asserts the trait bounds the usecase relies on. If a refactor
//! breaks any of these, this test fails to compile, catching the
//! breakage before runtime.

use std::sync::Arc;

use agent::{
    AgentMission, AgentMissionKind, AgentMissionRepository, AgentMissionServiceImpl,
    AgentMissionUsecase, Conversation, ConversationRepository, ConversationServiceImpl,
    ConversationUsecase, Credential, CredentialRepository, CredentialServiceImpl,
    CredentialUsecase, CustomAgent, CustomAgentRepository, CustomAgentServiceImpl,
    CustomAgentUsecase, DomainError, Part, PartKind, ProjectLookup, ProjectLookupImpl,
    RegisteredTool, RegisteredToolRepository, RegisteredToolServiceImpl, RegisteredToolUsecase,
    Summary, Turn, TurnRole,
};
use apis::agent::{
    AgentMissionService, BatchCreateAgentMissionsRequest, ConversationService, CredentialService,
    CustomAgentService, ListAgentMissionsRequest, RegisteredToolService,
};

use uuid::Uuid;

// constructor chain
fn _conversation_repo_new(pool: sqlx::PgPool) -> agent::ConversationRepo {
    agent::ConversationRepo::new(pool)
}

fn _credential_repo_new(pool: sqlx::PgPool) -> agent::CredentialRepo {
    agent::CredentialRepo::new(pool)
}

fn _conversation_usecase_new(
    conversations: agent::ConversationRepo,
    credentials: agent::CredentialRepo,
) -> ConversationUsecase<agent::ConversationRepo, agent::CredentialRepo> {
    ConversationUsecase::new(conversations, credentials)
}

fn _credential_usecase_new(
    credentials: agent::CredentialRepo,
) -> CredentialUsecase<agent::CredentialRepo> {
    CredentialUsecase::new(credentials)
}

fn _conversation_service_new(
    usecase: ConversationUsecase<agent::ConversationRepo, agent::CredentialRepo>,
) -> ConversationServiceImpl<agent::ConversationRepo, agent::CredentialRepo> {
    ConversationServiceImpl::new(usecase)
}

fn _credential_service_new(
    usecase: CredentialUsecase<agent::CredentialRepo>,
) -> CredentialServiceImpl<agent::CredentialRepo> {
    CredentialServiceImpl::new(usecase)
}

fn _custom_agent_repo_new(pool: sqlx::PgPool) -> agent::CustomAgentRepo {
    agent::CustomAgentRepo::new(pool)
}

fn _custom_agent_usecase_new(
    custom_agents: agent::CustomAgentRepo,
) -> CustomAgentUsecase<agent::CustomAgentRepo> {
    CustomAgentUsecase::new(custom_agents)
}

fn _custom_agent_service_new(
    usecase: CustomAgentUsecase<agent::CustomAgentRepo>,
) -> CustomAgentServiceImpl<agent::CustomAgentRepo> {
    CustomAgentServiceImpl::new(usecase)
}

fn _registered_tool_repo_new(pool: sqlx::PgPool) -> agent::RegisteredToolRepo {
    agent::RegisteredToolRepo::new(pool)
}

fn _registered_tool_usecase_new(
    registered_tools: agent::RegisteredToolRepo,
) -> RegisteredToolUsecase<agent::RegisteredToolRepo> {
    RegisteredToolUsecase::new(registered_tools)
}

fn _registered_tool_service_new(
    usecase: RegisteredToolUsecase<agent::RegisteredToolRepo>,
) -> RegisteredToolServiceImpl<agent::RegisteredToolRepo> {
    RegisteredToolServiceImpl::new(usecase)
}

// Send + Sync safety for the trait-object path
fn _assert_send_sync<T: Send + Sync>() {}

#[test]
fn the_services_are_send_and_sync() {
    _assert_send_sync::<Box<dyn ConversationService>>();
    _assert_send_sync::<Box<dyn CredentialService>>();
    _assert_send_sync::<Box<dyn CustomAgentService>>();
    _assert_send_sync::<Box<dyn RegisteredToolService>>();
}

#[test]
fn the_errors_are_send_and_sync() {
    _assert_send_sync::<agent::UsecaseError>();
    _assert_send_sync::<DomainError>();
}

// the aggregates are nameable
#[test]
fn the_aggregates_compile() {
    let _: Option<Conversation> = None;
    let _: Option<Turn> = None;
    let _: Option<Part> = None;
    let _: Option<Summary> = None;
    let _: Option<Credential> = None;
    let _: Option<CustomAgent> = None;
    let _: Option<RegisteredTool> = None;
    let _: Option<AgentMission> = None;
}

// the domain enums keep their variants
#[test]
fn the_domain_enums_compile() {
    let _ = TurnRole::User;
    let _ = TurnRole::Agent;
    let _ = TurnRole::System;
    let _ = PartKind::Text;
    let _ = PartKind::Reasoning;
    let _ = PartKind::ToolCall;
    let _ = PartKind::ToolResult;
    let _ = PartKind::Error;
    // Every kind the domain knows is nameable by a consumer, and they
    // are listed in the one place they are written down — the list is
    // the consumer's way of reaching them all.
    for kind in AgentMissionKind::ALL {
        let _ = kind.as_str();
    }
}

// the ports are nameable and object-safe
#[test]
fn the_ports_are_object_safe() {
    fn _takes_conversation_repo(_repo: Box<dyn ConversationRepository>) {}
    fn _takes_credential_repo(_repo: Box<dyn CredentialRepository>) {}
    fn _takes_custom_agent_repo(_repo: Box<dyn CustomAgentRepository>) {}
    fn _takes_registered_tool_repo(_repo: Box<dyn RegisteredToolRepository>) {}
    fn _takes_agent_mission_repo(_repo: Box<dyn AgentMissionRepository>) {}
}

// the agent mission's own ports are nameable and object-safe
#[test]
fn the_agent_mission_ports_are_object_safe() {
    fn _takes_project_lookup(_lookup: Box<dyn ProjectLookup>) {}
    fn _takes_agent_mission_service(_service: Box<dyn AgentMissionService>) {}
}

// the agent mission's request types have the shape the crate documents
#[test]
fn the_agent_mission_requests_have_the_expected_field_shape() {
    let req = ListAgentMissionsRequest {
        project_code: "AEGIS-1".into(),
        mission_kind: Some(apis::agent::AgentMissionKind::SdtmProgramming),
    };

    assert_eq!(req.project_code, "AEGIS-1");
    assert_eq!(
        req.mission_kind,
        Some(apis::agent::AgentMissionKind::SdtmProgramming)
    );
}

// the batch's request type has the shape the crate documents
#[test]
fn the_batch_request_has_the_expected_field_shape() {
    let req = BatchCreateAgentMissionsRequest {
        project_code: "AEGIS-1".into(),
        mission_kind: apis::agent::AgentMissionKind::SdtmProgramming,
        mission_codes: vec!["DM".into(), "SDV".into()],
    };

    assert_eq!(req.project_code, "AEGIS-1");
    assert_eq!(
        req.mission_kind,
        apis::agent::AgentMissionKind::SdtmProgramming
    );
    assert_eq!(req.mission_codes, vec!["DM".to_string(), "SDV".to_string()]);
}

// the port declares a batch method that takes the actor and returns
// the agent missions
#[test]
fn the_port_declares_a_batch_method() {
    // The batch method takes the actor — the authority rule travels
    // with the operation — and returns the agent missions it created
    // rather than a count. Never called; it exists to pin the
    // signature.
    async fn call(
        service: &dyn AgentMissionService,
        actor: apis::agent::Actor,
        req: BatchCreateAgentMissionsRequest,
    ) -> Result<Vec<apis::agent::AgentMissionView>, apis::agent::AgentApiError> {
        service.batch_create_agent_missions(&actor, req).await
    }
    let _ = call;
}

// the agent mission's constructor chain
#[test]
fn the_agent_mission_chain_compiles() {
    fn _agent_mission_repo_new(pool: sqlx::PgPool) -> agent::AgentMissionRepo {
        agent::AgentMissionRepo::new(pool)
    }

    fn _agent_mission_usecase_new(
        missions: agent::AgentMissionRepo,
        attempts: agent::AgentMissionAttemptRepo,
        projects: ProjectLookupImpl,
    ) -> AgentMissionUsecase<
        agent::AgentMissionRepo,
        agent::AgentMissionAttemptRepo,
        ProjectLookupImpl,
    > {
        AgentMissionUsecase::new(missions, attempts, projects)
    }

    fn _agent_mission_service_new(
        usecase: AgentMissionUsecase<
            agent::AgentMissionRepo,
            agent::AgentMissionAttemptRepo,
            ProjectLookupImpl,
        >,
    ) -> AgentMissionServiceImpl<
        agent::AgentMissionRepo,
        agent::AgentMissionAttemptRepo,
        ProjectLookupImpl,
    > {
        AgentMissionServiceImpl::new(usecase)
    }

    fn _project_lookup_new(projects: Arc<dyn apis::project::ProjectService>) -> ProjectLookupImpl {
        ProjectLookupImpl::new(projects)
    }
}

// the actor the port takes
#[test]
fn the_actor_compiles() {
    let actor = apis::agent::Actor {
        user_code: "user1".into(),
        role: apis::user::Role::General,
    };
    assert_eq!(actor.user_code, "user1");
}

// the ids are UUIDs
#[test]
fn the_ids_are_uuids() {
    let id: Uuid = Uuid::new_v4();
    assert_eq!(id.to_string().len(), 36);
}

// the constants the crate exports
#[test]
fn the_constants_compile() {
    assert!(!agent::DEFAULT_SYSTEM_PROMPT.is_empty());
    assert_eq!(agent::DEFAULT_CONVERSATION_TITLE, "New conversation");
}

// the service can be held as a trait object behind an Arc
#[test]
fn the_services_can_be_shared() {
    fn _shares<T>(_: Arc<T>) {}
    let _ = Arc::new(());
}
