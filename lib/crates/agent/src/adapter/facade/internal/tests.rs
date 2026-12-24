//! Facade unit tests.
//!
//! Wires the adapters on top of the in-memory ports and drives the
//! public-facing behaviour: the DTOs that cross the port, the errors
//! that come back, and the object-safety the composition root relies
//! on.

use apis::agent::{
    Actor, AgentApiError, AgentMissionKind, AgentMissionService, BatchCreateAgentMissionsRequest,
    ConversationService, CreateAgentMissionAttemptRequest, CreateAgentMissionRequest,
    CreateConversationRequest, CreateCredentialRequest, CreateCustomAgentRequest,
    CreateRegisteredToolRequest, CredentialService, CustomAgentService, ListAgentMissionsRequest,
    PartData, PartKind, RegisteredToolService, SendMessageRequest,
    UpdateAgentMissionSummaryRequest, UpdateCustomAgentRequest,
};
use uuid::Uuid;

use crate::adapter::facade::internal::{
    AgentMissionServiceImpl, ConversationServiceImpl, CredentialServiceImpl,
    CustomAgentServiceImpl, RegisteredToolServiceImpl,
};
use crate::domain::DomainError;
use crate::usecase::error::UsecaseError;

use crate::usecase::test_support::{Harness, actor, admin, general, root};

// ---- object safety --------------------------------------------------------

fn _assert_send_sync<T: Send + Sync>() {}

#[test]
fn the_services_are_send_and_sync() {
    _assert_send_sync::<Box<dyn ConversationService>>();
    _assert_send_sync::<Box<dyn CredentialService>>();
}

// ---- error mapping --------------------------------------------------------

#[test]
fn a_refusal_maps_to_forbidden() {
    let error = AgentApiError::from(UsecaseError::Forbidden);
    assert!(matches!(error, AgentApiError::Forbidden));
}

#[test]
fn a_validation_failure_maps_to_validation() {
    let error = AgentApiError::from(UsecaseError::Validation(DomainError::EmptyText));
    assert!(matches!(error, AgentApiError::Validation(_)));
}

#[test]
fn a_missing_thing_maps_to_not_found() {
    for domain in [
        DomainError::ConversationNotFound,
        DomainError::TurnNotFound,
        DomainError::CredentialNotFound,
        DomainError::NotFound,
    ] {
        let error = AgentApiError::from(UsecaseError::Repository(domain));
        assert!(matches!(error, AgentApiError::NotFound));
    }
}

#[test]
fn having_no_active_credential_is_its_own_outcome() {
    let error = AgentApiError::from(UsecaseError::Repository(DomainError::NoActiveCredential));
    assert!(matches!(error, AgentApiError::NoActiveCredential));
}

#[test]
fn a_duplicate_name_maps_to_duplicate_name() {
    let error = AgentApiError::from(UsecaseError::Repository(DomainError::DuplicateName(
        "local".into(),
    )));
    assert!(matches!(error, AgentApiError::DuplicateName(name) if name == "local"));
}

// ---- the conversation port ------------------------------------------------

#[tokio::test]
async fn the_port_round_trips_a_conversation() {
    let harness = Harness::new();
    let service = ConversationServiceImpl::new(harness.conversation_usecase);

    let created = service
        .create_conversation(
            &general(),
            CreateConversationRequest {
                system_prompt: Some("Be brief.".into()),
            },
        )
        .await
        .unwrap();

    assert_eq!(created.turns.len(), 1);
    assert_eq!(created.turns[0].role, apis::agent::TurnRole::System);
    assert_eq!(created.turns[0].parts[0].kind, PartKind::Text);
    assert_eq!(created.turns[0].parts[0].text.as_deref(), Some("Be brief."));
    assert_eq!(created.active_path, vec![created.turns[0].id]);

    let read = service
        .get_conversation(&general(), created.id)
        .await
        .unwrap();
    assert_eq!(read.id, created.id);
    assert_eq!(read.owner_code, "user1");
}

#[tokio::test]
async fn a_conversation_of_someone_else_is_not_found_over_the_port() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    let service = ConversationServiceImpl::new(harness.conversation_usecase);

    let err = service
        .get_conversation(&actor("user2", apis::user::Role::General), conversation_id)
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::NotFound));
}

#[tokio::test]
async fn a_message_carries_its_parts_over_the_port() {
    let harness = Harness::new();
    let service = ConversationServiceImpl::new(harness.conversation_usecase);

    let created = service
        .create_conversation(&general(), CreateConversationRequest::default())
        .await
        .unwrap();

    let turn = service
        .send_message(
            &general(),
            created.id,
            SendMessageRequest {
                turn_id: None,
                text: "hello".into(),
            },
        )
        .await
        .unwrap();

    assert_eq!(turn.role, apis::agent::TurnRole::User);
    assert_eq!(turn.parts.len(), 1);
    assert_eq!(turn.parts[0].kind, PartKind::Text);
}

#[tokio::test]
async fn a_replys_parts_survive_the_crossing() {
    let harness = Harness::new();
    let service = ConversationServiceImpl::new(harness.conversation_usecase);

    let created = service
        .create_conversation(&general(), CreateConversationRequest::default())
        .await
        .unwrap();
    let question = service
        .send_message(
            &general(),
            created.id,
            SendMessageRequest {
                turn_id: None,
                text: "hello".into(),
            },
        )
        .await
        .unwrap();

    let reply = service
        .record_reply(
            &general(),
            created.id,
            apis::agent::RecordReplyRequest {
                turn_id: None,
                parent_turn_id: question.id,
                parts: vec![
                    PartData {
                        kind: PartKind::Reasoning,
                        text: Some("thinking".into()),
                        data: None,
                    },
                    PartData {
                        kind: PartKind::ToolCall,
                        text: None,
                        data: Some(serde_json::json!({"name": "search"})),
                    },
                ],
            },
        )
        .await
        .unwrap();

    assert_eq!(reply.role, apis::agent::TurnRole::Agent);
    assert_eq!(reply.parts.len(), 2);
    assert_eq!(reply.parts[0].kind, PartKind::Reasoning);
    assert_eq!(reply.parts[1].kind, PartKind::ToolCall);
    assert_eq!(
        reply.parts[1]
            .data
            .as_ref()
            .and_then(|d| d.get("name"))
            .and_then(|n| n.as_str()),
        Some("search")
    );
}

// ---- the credential port --------------------------------------------------

#[tokio::test]
async fn the_credential_port_refuses_a_general_user() {
    let harness = Harness::new();
    let service = CredentialServiceImpl::new(harness.credential_usecase);

    let err = service
        .create_credential(
            &general(),
            CreateCredentialRequest {
                name: "local".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "gpt-oss:20b".into(),
                context_window: None,
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::Forbidden));
}

#[tokio::test]
async fn the_credential_port_discloses_the_key_only_where_it_may() {
    let harness = Harness::new();
    let service = CredentialServiceImpl::new(harness.credential_usecase);

    let created = service
        .create_credential(
            &admin(),
            CreateCredentialRequest {
                name: "local".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "super-secret".into(),
                model_id: "gpt-oss:20b".into(),
                context_window: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(created.api_key.as_deref(), Some("super-secret"));

    // The list shows every caller every credential, so it does not
    // carry the key.
    let list = service.list_credentials(&admin()).await.unwrap();
    assert_eq!(list.credentials.len(), 1);
    assert_eq!(list.credentials[0].api_key, None);

    // The active credential does carry it: the desktop app needs it
    // to call the model.
    service
        .activate_credential(&root(), created.id)
        .await
        .unwrap();
    let active = service.get_active_credential(&general()).await.unwrap();
    assert_eq!(active.api_key.as_deref(), Some("super-secret"));
}

#[tokio::test]
async fn there_is_no_active_credential_before_one_is_activated() {
    let harness = Harness::new();
    let service = CredentialServiceImpl::new(harness.credential_usecase);

    let err = service.get_active_credential(&general()).await.unwrap_err();
    assert!(matches!(err, AgentApiError::NoActiveCredential));
}

#[tokio::test]
async fn an_unknown_credential_is_not_found_over_the_port() {
    let harness = Harness::new();
    let service = CredentialServiceImpl::new(harness.credential_usecase);

    let err = service
        .get_credential(&admin(), Uuid::new_v4())
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::NotFound));
}

// ---- the custom agent port ------------------------------------------------

#[tokio::test]
async fn the_custom_agent_port_refuses_a_general_user() {
    let harness = Harness::new();
    let service = CustomAgentServiceImpl::new(harness.custom_agent_usecase);

    let err = service
        .create_custom_agent(
            &general(),
            CreateCustomAgentRequest {
                code: "sdtm-reviewer".into(),
                description: "Reviews a CRF form against the SDTM variables.".into(),
                preamble: "You review CRF forms against SDTM variables.".into(),
                tools: vec!["list_projects".into()],
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::Forbidden));
}

#[tokio::test]
async fn the_custom_agent_port_carries_the_custom_agent_across() {
    let harness = Harness::new();
    let service = CustomAgentServiceImpl::new(harness.custom_agent_usecase);

    let created = service
        .create_custom_agent(
            &admin(),
            CreateCustomAgentRequest {
                code: "sdtm-reviewer".into(),
                description: "Reviews a CRF form against the SDTM variables.".into(),
                preamble: "You review CRF forms against SDTM variables.".into(),
                tools: vec!["list_projects".into()],
            },
        )
        .await
        .unwrap();
    assert_eq!(created.code, "sdtm-reviewer");
    assert_eq!(created.tools, vec!["list_projects".to_string()]);

    // The read is open to every authenticated caller.
    let read = service
        .get_custom_agent(&general(), "sdtm-reviewer")
        .await
        .unwrap();
    assert_eq!(
        read.preamble,
        "You review CRF forms against SDTM variables."
    );

    // The update carries the tool list when the caller supplies one.
    let updated = service
        .update_custom_agent(
            &root(),
            "sdtm-reviewer",
            UpdateCustomAgentRequest {
                description: None,
                preamble: None,
                tools: Some(Vec::new()),
            },
        )
        .await
        .unwrap();
    assert!(updated.tools.is_empty());
    assert_eq!(
        updated.description,
        "Reviews a CRF form against the SDTM variables."
    );
}

#[tokio::test]
async fn the_custom_agent_port_maps_a_taken_code_to_its_own_failure() {
    let harness = Harness::new();
    let service = CustomAgentServiceImpl::new(harness.custom_agent_usecase);

    let request = CreateCustomAgentRequest {
        code: "sdtm-reviewer".into(),
        description: "Reviews a CRF form against the SDTM variables.".into(),
        preamble: "You review CRF forms against SDTM variables.".into(),
        tools: Vec::new(),
    };
    service
        .create_custom_agent(&admin(), request.clone())
        .await
        .unwrap();

    let err = service
        .create_custom_agent(&admin(), request)
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::DuplicateCode(code) if code == "sdtm-reviewer"));
}

// ---- the registered tool port ----------------------------------------------

/// A registered tool to register over the port.
fn registered_tool(code: &str) -> CreateRegisteredToolRequest {
    CreateRegisteredToolRequest {
        code: code.to_string(),
        description: "List the projects in the workspace.".into(),
        client: "aegis-desktop".into(),
    }
}

#[tokio::test]
async fn the_registered_tool_port_carries_the_tool_across() {
    let harness = Harness::new();
    let service = RegisteredToolServiceImpl::new(harness.registered_tool_usecase);

    let created = service
        .create_registered_tool(&admin(), registered_tool("list_projects"))
        .await
        .unwrap();

    assert_eq!(created.code, "list_projects");
    assert_eq!(created.description, "List the projects in the workspace.");
    assert_eq!(created.client, "aegis-desktop");
}

#[tokio::test]
async fn the_registered_tool_port_refuses_a_general_caller() {
    let harness = Harness::new();
    let service = RegisteredToolServiceImpl::new(harness.registered_tool_usecase);

    let err = service
        .create_registered_tool(&general(), registered_tool("list_projects"))
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::Forbidden));
}

#[tokio::test]
async fn the_registered_tool_port_maps_a_taken_code_to_the_duplicate_failure() {
    let harness = Harness::new();
    let service = RegisteredToolServiceImpl::new(harness.registered_tool_usecase);

    service
        .create_registered_tool(&admin(), registered_tool("list_projects"))
        .await
        .unwrap();
    let err = service
        .create_registered_tool(&admin(), registered_tool("list_projects"))
        .await
        .unwrap_err();

    assert!(
        matches!(err, AgentApiError::DuplicateRegisteredToolCode(code) if code == "list_projects")
    );
}

#[tokio::test]
async fn a_missing_registered_tool_is_not_found_over_the_port() {
    let harness = Harness::new();
    let service = RegisteredToolServiceImpl::new(harness.registered_tool_usecase);

    let err = service
        .get_registered_tool(&general(), "nope")
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::NotFound));
}

// ---- the actor ------------------------------------------------------------

#[test]
fn the_actor_carries_the_caller_and_their_role() {
    let actor: Actor = general();
    assert_eq!(actor.user_code, "user1");
    assert_eq!(actor.role, apis::user::Role::General);
}

// ---- the agent mission port -----------------------------------------------

#[test]
fn the_agent_mission_service_is_send_and_sync() {
    _assert_send_sync::<Box<dyn AgentMissionService>>();
}

#[tokio::test]
async fn the_port_round_trips_an_agent_mission() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let created = service
        .create_agent_mission(
            &general(),
            CreateAgentMissionRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    assert_eq!(created.project_code, "AEGIS-1");
    assert_eq!(created.mission_kind, AgentMissionKind::SdtmProgramming);
    assert_eq!(created.mission_code, "DM");

    let read = service
        .get_agent_mission(&general(), created.id)
        .await
        .unwrap();
    assert_eq!(read, created);
}

#[tokio::test]
async fn the_port_carries_every_agent_mission_kind_across() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    for kind in crate::domain::AgentMissionKind::ALL {
        // The port's copy of the kind has to spell it the way the
        // domain does: a kind the port cannot read back is a kind the
        // two copies have drifted apart on.
        let api_kind: AgentMissionKind = kind.as_str().parse().unwrap();

        let created = service
            .create_agent_mission(
                &general(),
                CreateAgentMissionRequest {
                    project_code: "AEGIS-1".into(),
                    mission_kind: api_kind,
                    mission_code: "DM".into(),
                },
            )
            .await
            .unwrap();

        assert_eq!(created.mission_kind, api_kind);
    }
}

#[tokio::test]
async fn the_port_carries_a_batch_of_agent_missions_across() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let created = service
        .batch_create_agent_missions(
            &general(),
            BatchCreateAgentMissionsRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_codes: vec!["DM".into(), "SDV".into()],
            },
        )
        .await
        .unwrap();

    assert_eq!(created.len(), 2);
    assert_eq!(created[0].mission_code, "DM");
    assert_eq!(created[1].mission_code, "SDV");
    for view in &created {
        assert_eq!(view.project_code, "AEGIS-1");
        assert_eq!(view.mission_kind, AgentMissionKind::SdtmProgramming);
    }
}

#[tokio::test]
async fn a_repeated_code_crosses_the_port_as_a_duplicate() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let err = service
        .batch_create_agent_missions(
            &general(),
            BatchCreateAgentMissionsRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_codes: vec!["DM".into(), "DM".into()],
            },
        )
        .await
        .unwrap_err();

    // A code that is taken is a taken code, however it was taken: the
    // usecase found this one before it reached a port, and it still
    // crosses the port as a duplicate.
    match err {
        AgentApiError::DuplicateAgentMission {
            project_code,
            mission_kind,
            mission_code,
        } => {
            assert_eq!(project_code, "AEGIS-1");
            assert_eq!(mission_kind, AgentMissionKind::SdtmProgramming);
            assert_eq!(mission_code, "DM");
        }
        other => panic!("expected a duplicate, got {other:?}"),
    }
}

#[tokio::test]
async fn an_empty_batch_crosses_the_port_as_a_validation_failure() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let err = service
        .batch_create_agent_missions(
            &general(),
            BatchCreateAgentMissionsRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_codes: vec![],
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::Validation(_)));
}

#[tokio::test]
async fn a_duplicate_agent_mission_crosses_the_port_as_a_duplicate() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);
    let req = CreateAgentMissionRequest {
        project_code: "AEGIS-1".into(),
        mission_kind: AgentMissionKind::Crf,
        mission_code: "DEMOG".into(),
    };

    service
        .create_agent_mission(&general(), req.clone())
        .await
        .unwrap();

    let err = service
        .create_agent_mission(&general(), req)
        .await
        .unwrap_err();

    match err {
        AgentApiError::DuplicateAgentMission {
            project_code,
            mission_kind,
            mission_code,
        } => {
            assert_eq!(project_code, "AEGIS-1");
            assert_eq!(mission_kind, AgentMissionKind::Crf);
            assert_eq!(mission_code, "DEMOG");
        }
        other => panic!("expected a duplicate, got {other:?}"),
    }
}

#[tokio::test]
async fn a_missing_agent_mission_crosses_the_port_as_not_found() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let err = service
        .get_agent_mission(&general(), Uuid::nil())
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::NotFound));
}

#[tokio::test]
async fn a_missing_project_crosses_the_port_as_project_not_found() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let err = service
        .create_agent_mission(
            &general(),
            CreateAgentMissionRequest {
                project_code: "NOPE-1".into(),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "DEMOG".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::ProjectNotFound(code) if code == "NOPE-1"));
}

#[tokio::test]
async fn a_caller_who_does_not_lead_the_project_crosses_the_port_as_forbidden() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let err = service
        .create_agent_mission(
            &actor("stranger1", apis::user::Role::General),
            CreateAgentMissionRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "DEMOG".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::Forbidden));
}

#[tokio::test]
async fn the_port_lists_a_projects_agent_missions() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    service
        .create_agent_mission(
            &general(),
            CreateAgentMissionRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "DEMOG".into(),
            },
        )
        .await
        .unwrap();

    let list = service
        .list_agent_missions(
            &general(),
            ListAgentMissionsRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: None,
            },
        )
        .await
        .unwrap();

    assert_eq!(list.len(), 1);
    assert_eq!(list[0].mission_code, "DEMOG");
    assert_eq!(list[0].mission_kind, AgentMissionKind::Crf);
}

#[tokio::test]
async fn the_port_reads_an_agent_mission_by_its_nature() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let created = service
        .create_agent_mission(
            &general(),
            CreateAgentMissionRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    let read = service
        .get_agent_mission_by_natural_key(
            &general(),
            "AEGIS-1",
            AgentMissionKind::SdtmProgramming,
            "DM",
        )
        .await
        .unwrap();

    assert_eq!(read.id, created.id);
}

#[tokio::test]
async fn a_missing_agent_mission_by_natural_key_crosses_the_port_as_not_found() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let err = service
        .get_agent_mission_by_natural_key(&general(), "AEGIS-1", AgentMissionKind::Crf, "NOTHING")
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::NotFound));
}

#[tokio::test]
async fn the_port_round_trips_an_agent_mission_attempt() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let agent_mission = service
        .create_agent_mission(
            &general(),
            CreateAgentMissionRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    let attempt = service
        .create_agent_mission_attempt(
            &general(),
            CreateAgentMissionAttemptRequest {
                agent_mission_id: agent_mission.id,
                owner: "user1".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: Uuid::new_v4(),
            },
        )
        .await
        .unwrap();

    assert_eq!(attempt.agent_mission_id, agent_mission.id);
    assert_eq!(attempt.owner, "user1");
    assert_eq!(attempt.custom_agent_code, "sdtm-reviewer");

    let read = service
        .get_agent_mission_attempt(&general(), attempt.id)
        .await
        .unwrap();
    assert_eq!(read, attempt);
}

#[tokio::test]
async fn a_duplicate_attempt_crosses_the_port_as_a_duplicate() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let agent_mission = service
        .create_agent_mission(
            &general(),
            CreateAgentMissionRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    let req = CreateAgentMissionAttemptRequest {
        agent_mission_id: agent_mission.id,
        owner: "user1".into(),
        custom_agent_code: "sdtm-reviewer".into(),
        conversation_id: Uuid::new_v4(),
    };
    service
        .create_agent_mission_attempt(&general(), req.clone())
        .await
        .unwrap();

    let err = service
        .create_agent_mission_attempt(&general(), req)
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        AgentApiError::DuplicateAgentMissionAttempt { .. }
    ));
}

#[tokio::test]
async fn the_port_writes_the_summary_onto_the_agent_mission() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let agent_mission = service
        .create_agent_mission(
            &general(),
            CreateAgentMissionRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    let written = service
        .update_agent_mission_summary(
            &general(),
            agent_mission.id,
            UpdateAgentMissionSummaryRequest {
                mission_summary: "Wrote the programs.".into(),
            },
        )
        .await
        .unwrap();

    assert_eq!(
        written.mission_summary.as_deref(),
        Some("Wrote the programs.")
    );
}

#[tokio::test]
async fn a_blank_summary_crosses_the_port_as_a_validation_failure() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let agent_mission = service
        .create_agent_mission(
            &general(),
            CreateAgentMissionRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    let err = service
        .update_agent_mission_summary(
            &general(),
            agent_mission.id,
            UpdateAgentMissionSummaryRequest {
                mission_summary: "   ".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::Validation(_)));
}

#[tokio::test]
async fn a_refused_summary_write_crosses_the_port_as_forbidden() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let agent_mission = service
        .create_agent_mission(
            &general(),
            CreateAgentMissionRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    let err = service
        .update_agent_mission_summary(
            &actor("stranger1", apis::user::Role::General),
            agent_mission.id,
            UpdateAgentMissionSummaryRequest {
                mission_summary: "Wrote the programs.".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, AgentApiError::Forbidden));
}

#[tokio::test]
async fn the_port_withdraws_the_agent_mission() {
    let harness = Harness::new();
    let service = AgentMissionServiceImpl::new(harness.agent_mission_usecase);

    let agent_mission = service
        .create_agent_mission(
            &general(),
            CreateAgentMissionRequest {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    service
        .delete_agent_mission(&general(), agent_mission.id)
        .await
        .unwrap();

    let err = service
        .get_agent_mission(&general(), agent_mission.id)
        .await
        .unwrap_err();
    assert!(matches!(err, AgentApiError::NotFound));
}
