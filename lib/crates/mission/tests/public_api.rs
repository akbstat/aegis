//! Public-API compile test for the `mission` crate.
//!
//! Does NOT run any I/O. Locks the documented trait surface and the
//! in-crate type names so a regression in any layer is caught at
//! `cargo test -p mission` time.

use apis::mission::{
    Actor, AgentNoteSummaryView as ApiAgentNoteSummaryView, AgentNoteView as ApiAgentNoteView,
    AppendCommentRequest, AssigneeData, AssigneeView as ApiAssigneeView,
    BatchCreateMissionsRequest, CloseIssueRequest, CreateAgentNoteRequest, CreateIssueRequest,
    CreateMissionRequest, IssueCommentView as ApiIssueCommentView, IssueState as ApiIssueState,
    IssueView as ApiIssueView, ListAgentNotesByMissionRequest, ListIssuesByMissionRequest,
    MissionApiError, MissionKind as ApiMissionKind, MissionRole as ApiMissionRole, MissionService,
    MissionView as ApiMissionView, ReopenIssueRequest, UpdateAgentNoteRequest,
    UpdateIssueDescriptionRequest,
};
use chrono::{TimeZone, Utc};
use mission::{
    AgentNoteRepo, AgentNoteSummaryView, AgentNoteView, Assignee, AssigneeRepo, AssigneeRepository,
    BatchCreateMissions, CreateAgentNote, CreateIssue, DomainError, IssueComment, IssueRepo,
    IssueState, Mission, MissionAgentNote, MissionAgentNoteNew, MissionAgentNoteRepository,
    MissionAgentNoteUsecase, MissionAgentNoteUsecaseConfig, MissionIssue, MissionIssueRepository,
    MissionIssueUsecase, MissionIssueUsecaseConfig, MissionKind, MissionRepo, MissionRepository,
    MissionRole, MissionServiceImpl, MissionUsecase, MissionUsecaseConfig, ProjectLookup,
    ProjectLookupImpl, UsecaseError, UserLookup, UserLookupImpl,
};
use sqlx::PgPool;
use uuid::Uuid;

#[test]
fn domain_types_are_nameable_from_crate_root() {
    fn assert_mission(_: Mission) {}
    fn assert_assignee(_: Assignee) {}
    fn assert_mission_issue(_: MissionIssue) {}
    fn assert_issue_comment(_: IssueComment) {}
    fn assert_mission_kind(_: MissionKind) {}
    fn assert_mission_role(_: MissionRole) {}
    fn assert_issue_state(_: IssueState) {}
    fn assert_mission_agent_note(_: MissionAgentNote) {}

    assert_mission_kind(MissionKind::Crf);
    assert_mission_kind(MissionKind::Sdtm);
    assert_mission_kind(MissionKind::Adam);
    assert_mission_kind(MissionKind::Tfl);
    assert_mission_role(MissionRole::Dev);
    assert_mission_role(MissionRole::Qc);
    assert_issue_state(IssueState::Opened);
    assert_issue_state(IssueState::Closed);
    let _ = assert_mission;
    let _ = assert_assignee;
    let _ = assert_mission_issue;
    let _ = assert_issue_comment;
    let _ = assert_mission_agent_note;
}

#[test]
fn domain_error_variants_are_nameable() {
    fn assert_dom(_: DomainError) {}
    assert_dom(DomainError::EmptyMissionCode);
    assert_dom(DomainError::EmptyMissionCodeAtPosition(0));
    assert_dom(DomainError::EmptyMissionBatch);
    assert_dom(DomainError::EmptyUserCode);
    assert_dom(DomainError::UnknownMissionKind("crf".into()));
    assert_dom(DomainError::UnknownMissionRole("dev".into()));
    assert_dom(DomainError::NotFound);
    assert_dom(DomainError::AssigneeNotFound);
    assert_dom(DomainError::MissionIssueNotFound);
    assert_dom(DomainError::EmptyIssueDescription);
    assert_dom(DomainError::EmptyIssueIssuer);
    assert_dom(DomainError::EmptyCommentContent);
    assert_dom(DomainError::EmptyAgentNoteContent);
    assert_dom(DomainError::AgentNoteNotFound);
    assert_dom(DomainError::ProjectNotFound("p1".into()));
    assert_dom(DomainError::UserNotFound("u1".into()));
    assert_dom(DomainError::Repository("boom".into()));
}

#[test]
fn usecase_error_wraps_domain_error() {
    fn assert_us(_: UsecaseError) {}
    assert_us(UsecaseError::Domain(DomainError::NotFound));
    assert_us(UsecaseError::Forbidden {
        user_code: "u1".into(),
        project_code: "p1".into(),
    });
}

#[test]
fn usecase_config_has_expected_field_shape() {
    // Lock the field names of MissionUsecaseConfig so any
    // misnamed-field rename downstream breaks the build here, not
    // at the call site in run.rs.
    let _assert_config_shape: fn(
        MissionUsecaseConfig<MissionRepo, AssigneeRepo, ProjectLookupImpl, UserLookupImpl>,
    ) = |cfg| {
        let _: &MissionRepo = &cfg.mission_repo;
        let _: &AssigneeRepo = &cfg.assignee_repo;
        let _: &ProjectLookupImpl = &cfg.project_lookup;
        let _: &UserLookupImpl = &cfg.user_lookup;
    };
}

#[test]
fn issue_usecase_config_has_expected_field_shape() {
    let _assert_config_shape: fn(
        MissionIssueUsecaseConfig<MissionRepo, AssigneeRepo, ProjectLookupImpl, IssueRepo>,
    ) = |cfg| {
        let _: &MissionRepo = &cfg.mission_repo;
        let _: &AssigneeRepo = &cfg.assignee_repo;
        let _: &ProjectLookupImpl = &cfg.project_lookup;
        let _: &IssueRepo = &cfg.issue_repo;
    };
}

#[test]
fn repo_constructors_accept_a_pg_pool() {
    let ctor_m: fn(PgPool) -> MissionRepo = MissionRepo::new;
    let ctor_a: fn(PgPool) -> AssigneeRepo = AssigneeRepo::new;
    let ctor_i: fn(PgPool) -> IssueRepo = IssueRepo::new;
    let ctor_n: fn(PgPool) -> AgentNoteRepo = AgentNoteRepo::new;
    let _ = (ctor_m, ctor_a, ctor_i, ctor_n);
}

#[test]
fn ports_can_be_dispatched_dynamically() {
    fn assert_box_dyn_mr<R: MissionRepository + 'static>() {}
    fn assert_box_dyn_ar<R: AssigneeRepository + 'static>() {}
    fn assert_box_dyn_ir<R: MissionIssueRepository + 'static>() {}
    fn assert_box_dyn_nr<R: MissionAgentNoteRepository + 'static>() {}
    fn assert_box_dyn_pl<P: ProjectLookup + 'static>() {}
    fn assert_box_dyn_ul<U: UserLookup + 'static>() {}
    assert_box_dyn_mr::<MissionRepo>();
    assert_box_dyn_ar::<AssigneeRepo>();
    assert_box_dyn_ir::<IssueRepo>();
    assert_box_dyn_nr::<AgentNoteRepo>();
    assert_box_dyn_pl::<ProjectLookupImpl>();
    assert_box_dyn_ul::<UserLookupImpl>();
}

#[test]
fn api_view_dtos_are_nameable() {
    fn assert_mission(_: ApiMissionView) {}
    fn assert_assignee(_: ApiAssigneeView) {}
    fn assert_issue(_: ApiIssueView) {}
    fn assert_issue_comment(_: ApiIssueCommentView) {}
    fn assert_agent_note(_: ApiAgentNoteView) {}
    fn assert_agent_note_summary(_: ApiAgentNoteSummaryView) {}
    fn assert_kind(_: ApiMissionKind) {}
    fn assert_role(_: ApiMissionRole) {}
    fn assert_state(_: ApiIssueState) {}
    let now = Utc.timestamp_opt(0, 0).unwrap();
    assert_kind(ApiMissionKind::Crf);
    assert_role(ApiMissionRole::Qc);
    assert_state(ApiIssueState::Opened);
    assert_state(ApiIssueState::Closed);
    assert_mission(ApiMissionView {
        id: 1,
        project_code: "p1".into(),
        mission_kind: ApiMissionKind::Sdtm,
        mission_code: "m1".into(),
        assignees: vec![],
        created_at: now,
        updated_at: now,
    });
    assert_assignee(ApiAssigneeView {
        id: 1,
        user_code: "u1".into(),
        role: ApiMissionRole::Qc,
        created_at: now,
        updated_at: now,
    });
    assert_issue(ApiIssueView {
        id: 1,
        mission_id: 1,
        target_item: None,
        issuer: "u1".into(),
        description: "d".into(),
        state: ApiIssueState::Opened,
        comments: vec![ApiIssueCommentView {
            user: "u2".into(),
            content: "c".into(),
            created_at: now,
        }],
        created_at: now,
        updated_at: now,
    });
    assert_agent_note(ApiAgentNoteView {
        id: 1,
        mission_id: 1,
        conversation_id: Uuid::new_v4(),
        content: "c".into(),
        created_at: now,
        updated_at: now,
    });
    assert_agent_note_summary(ApiAgentNoteSummaryView {
        id: 1,
        mission_id: 1,
        conversation_id: Uuid::new_v4(),
        created_at: now,
        updated_at: now,
    });
    let _ = assert_issue_comment;
}

#[test]
fn api_error_variants_are_nameable() {
    fn assert_err(_: MissionApiError) {}
    assert_err(MissionApiError::Validation("bad".into()));
    assert_err(MissionApiError::NotFound);
    assert_err(MissionApiError::AssigneeNotFound);
    assert_err(MissionApiError::IssueNotFound);
    assert_err(MissionApiError::AgentNoteNotFound);
    assert_err(MissionApiError::MissionNotFoundForIssue(1));
    assert_err(MissionApiError::ProjectNotFound("p1".into()));
    assert_err(MissionApiError::UserNotFound("u1".into()));
    assert_err(MissionApiError::Forbidden {
        user_code: "u1".into(),
        project_code: "p1".into(),
    });
    assert_err(MissionApiError::DuplicateMission {
        project_code: "p1".into(),
        mission_kind: ApiMissionKind::Adam,
        mission_code: "m1".into(),
    });
    assert_err(MissionApiError::DuplicateAssignee {
        mission_id: 1,
        user_code: "u1".into(),
        role: ApiMissionRole::Dev,
    });
    assert_err(MissionApiError::Repository("boom".into()));
}

#[test]
fn api_requests_have_expected_field_shape() {
    let _create = CreateMissionRequest {
        project_code: "p1".into(),
        mission_kind: ApiMissionKind::Tfl,
        mission_code: "m1".into(),
        assignees: vec![AssigneeData {
            user_code: "u1".into(),
            role: ApiMissionRole::Dev,
        }],
    };
    let _create_note = CreateAgentNoteRequest {
        mission_id: 1,
        conversation_id: Uuid::new_v4(),
        content: "c".into(),
    };
    let _update_note = UpdateAgentNoteRequest {
        content: "c".into(),
    };
    let _list_notes = ListAgentNotesByMissionRequest { mission_id: 1 };
    let _actor = Actor {
        user_code: "u1".into(),
    };
    let _create_issue = CreateIssueRequest {
        mission_id: 1,
        target_item: Some("dm.x".into()),
        description: "d".into(),
    };
    let _close = CloseIssueRequest::default();
    let _reopen = ReopenIssueRequest::default();
    let _upd_desc = UpdateIssueDescriptionRequest {
        description: "d".into(),
    };
    let _append = AppendCommentRequest {
        content: "c".into(),
    };
    let _list = ListIssuesByMissionRequest {
        mission_id: 1,
        state: Some(ApiIssueState::Closed),
    };
    // Lock the field shape of CreateIssue inside the usecase layer.
    let _uc: fn(CreateIssue) -> (i64, Option<String>, String) =
        |c| (c.mission_id, c.target_item, c.description);
    // Lock the field shape of CreateAgentNote inside the usecase
    // layer — it names the conversation the note came from.
    let _uc: fn(CreateAgentNote) -> (i64, Uuid, String) =
        |c| (c.mission_id, c.conversation_id, c.content);
}

#[test]
#[allow(clippy::type_complexity)]
fn mission_service_impl_is_object_safe() {
    // Pin the trait surface through a function pointer so
    // object-safety is checked at compile time without ever
    // constructing an instance.
    let _: fn(
        MissionServiceImpl<
            MissionRepo,
            AssigneeRepo,
            ProjectLookupImpl,
            UserLookupImpl,
            IssueRepo,
            AgentNoteRepo,
        >,
    ) -> Box<dyn MissionService> = |s| Box::new(s);
}

#[test]
fn the_port_declares_a_batch_method_that_takes_the_actor_and_returns_the_missions() {
    // The batch method takes the actor — the authority rule travels
    // with the operation — and returns the missions it created rather
    // than a count. Never called; it exists to pin the signature.
    async fn call(
        service: &dyn MissionService,
        actor: Actor,
        req: BatchCreateMissionsRequest,
    ) -> Result<Vec<ApiMissionView>, MissionApiError> {
        service.batch_create_missions(&actor, req).await
    }
    let _ = call;
}

#[test]
fn the_batch_request_has_its_documented_shape() {
    let req = BatchCreateMissionsRequest {
        project_code: "p1".into(),
        mission_kind: ApiMissionKind::Crf,
        mission_codes: vec!["m1".into(), "m2".into()],
    };
    assert_eq!(req.project_code, "p1");
    assert_eq!(req.mission_kind, ApiMissionKind::Crf);
    assert_eq!(req.mission_codes, vec!["m1".to_string(), "m2".to_string()]);
}

#[test]
fn the_batch_command_has_its_documented_shape() {
    let cmd = BatchCreateMissions {
        project_code: "p1".into(),
        mission_kind: MissionKind::Crf,
        mission_codes: vec!["m1".into()],
    };
    assert_eq!(cmd.project_code, "p1");
    assert_eq!(cmd.mission_kind, MissionKind::Crf);
    assert_eq!(cmd.mission_codes, vec!["m1".to_string()]);
}

#[test]
#[allow(clippy::type_complexity)]
fn mission_usecase_can_be_built_from_config() {
    // Lock the MissionUsecase generic shape so a future type-param
    // rename breaks the build here, not at the call site.
    let _: fn(
        MissionUsecaseConfig<MissionRepo, AssigneeRepo, ProjectLookupImpl, UserLookupImpl>,
    ) -> MissionUsecase<MissionRepo, AssigneeRepo, ProjectLookupImpl, UserLookupImpl> =
        |cfg| MissionUsecase::new(cfg);
}

#[test]
#[allow(clippy::type_complexity)]
fn agent_note_usecase_can_be_built_from_config() {
    let _: fn(
        MissionAgentNoteUsecaseConfig<MissionRepo, AssigneeRepo, ProjectLookupImpl, AgentNoteRepo>,
    ) -> MissionAgentNoteUsecase<
        MissionRepo,
        AssigneeRepo,
        ProjectLookupImpl,
        AgentNoteRepo,
    > = |cfg| MissionAgentNoteUsecase::new(cfg);
}

#[test]
#[allow(clippy::type_complexity)]
fn issue_usecase_can_be_built_from_config() {
    let _: fn(
        MissionIssueUsecaseConfig<MissionRepo, AssigneeRepo, ProjectLookupImpl, IssueRepo>,
    ) -> MissionIssueUsecase<MissionRepo, AssigneeRepo, ProjectLookupImpl, IssueRepo> =
        |cfg| MissionIssueUsecase::new(cfg);
}

#[test]
fn agent_note_new_has_expected_field_shape() {
    // Lock the persistence-input shape: the conversation identifier
    // travels with the note, naming the conversation it came from.
    let _new: fn(MissionAgentNoteNew) -> (i64, Uuid, String) =
        |n| (n.mission_id, n.conversation_id, n.content);
}

#[test]
#[allow(clippy::type_complexity)]
fn agent_note_usecase_config_has_expected_field_shape() {
    let _assert_config_shape: fn(
        MissionAgentNoteUsecaseConfig<MissionRepo, AssigneeRepo, ProjectLookupImpl, AgentNoteRepo>,
    ) = |cfg| {
        let _: &MissionRepo = &cfg.mission_repo;
        let _: &AssigneeRepo = &cfg.assignee_repo;
        let _: &ProjectLookupImpl = &cfg.project_lookup;
        let _: &AgentNoteRepo = &cfg.note_repo;
    };
}

#[test]
fn agent_note_usecase_views_are_nameable() {
    // The usecase projects a note two ways: a summary without the
    // content for the list, and the full note for the single read.
    fn assert_summary(_: AgentNoteSummaryView) {}
    fn assert_full(_: AgentNoteView) {}
    let now = Utc.timestamp_opt(0, 0).unwrap();
    assert_summary(AgentNoteSummaryView {
        id: 1,
        mission_id: 1,
        conversation_id: Uuid::new_v4(),
        created_at: now,
        updated_at: now,
    });
    assert_full(AgentNoteView {
        id: 1,
        mission_id: 1,
        conversation_id: Uuid::new_v4(),
        content: "c".into(),
        created_at: now,
        updated_at: now,
    });
}
