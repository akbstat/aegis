use apis::mission::Actor;
use uuid::Uuid;

use crate::domain::{Assignee, AssigneeNew, DomainError, IssueState, MissionKind, MissionRole};
use crate::usecase::{
    BatchCreateMissions, CreateAgentNote, CreateIssue, CreateMission, MissionAgentNoteUsecase,
    MissionAgentNoteUsecaseConfig, MissionIssueUsecase, MissionIssueUsecaseConfig, MissionUsecase,
    MissionUsecaseConfig, UsecaseError,
};

#[path = "../test_support.rs"]
#[allow(clippy::duplicate_mod)]
mod test_support;
use test_support::{
    FakeAgentNoteRepo, FakeAssigneeRepo, FakeIssueRepo, FakeMissionRepo, FakeProject, FakeUser,
};

fn usecase() -> MissionUsecase<FakeMissionRepo, FakeAssigneeRepo, FakeProject, FakeUser> {
    MissionUsecase::new(MissionUsecaseConfig {
        mission_repo: FakeMissionRepo::default(),
        assignee_repo: FakeAssigneeRepo::default(),
        project_lookup: FakeProject {
            leader_for: vec!["alice"],
            ..Default::default()
        },
        user_lookup: FakeUser,
    })
}

#[tokio::test]
async fn create_mission_enforces_leadership() {
    let uc = usecase();
    let err = uc
        .create_mission(
            &Actor {
                user_code: "carol".into(),
            },
            CreateMission {
                project_code: "p1".into(),
                mission_kind: MissionKind::Crf,
                mission_code: "c1".into(),
                assignees: vec![],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden { .. }));
}

#[tokio::test]
async fn create_mission_succeeds_for_leader() {
    let uc = usecase();
    let view = uc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMission {
                project_code: "p1".into(),
                mission_kind: MissionKind::Sdtm,
                mission_code: "c1".into(),
                assignees: vec![crate::usecase::AssigneeData {
                    user_code: "u1".into(),
                    role: MissionRole::Dev,
                }],
            },
        )
        .await
        .unwrap();
    assert_eq!(view.project_code, "p1");
    assert_eq!(view.assignees.len(), 1);
}

#[tokio::test]
async fn create_mission_rejects_unknown_user_in_assignees() {
    let uc = usecase();
    let err = uc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMission {
                project_code: "p1".into(),
                mission_kind: MissionKind::Crf,
                mission_code: "c1".into(),
                assignees: vec![crate::usecase::AssigneeData {
                    user_code: "ghost".into(),
                    role: MissionRole::Dev,
                }],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::UserNotFound(_))
    ));
}

#[tokio::test]
async fn batch_create_missions_creates_one_mission_per_code() {
    let uc = usecase();
    let views = uc
        .batch_create_missions(
            &Actor {
                user_code: "alice".into(),
            },
            BatchCreateMissions {
                project_code: "p1".into(),
                mission_kind: MissionKind::Crf,
                mission_codes: vec!["c1".into(), "c2".into()],
            },
        )
        .await
        .unwrap();
    assert_eq!(views.len(), 2);
    assert_eq!(views[0].mission_code, "c1");
    assert_eq!(views[1].mission_code, "c2");
    assert!(views.iter().all(|v| v.project_code == "p1"));
    assert!(views.iter().all(|v| v.mission_kind == MissionKind::Crf));
    assert!(views.iter().all(|v| v.assignees.is_empty()));
}

#[tokio::test]
async fn batch_create_missions_enforces_leadership() {
    let uc = usecase();
    let err = uc
        .batch_create_missions(
            &Actor {
                user_code: "carol".into(),
            },
            BatchCreateMissions {
                project_code: "p1".into(),
                mission_kind: MissionKind::Crf,
                mission_codes: vec!["c1".into()],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden { .. }));
}

#[tokio::test]
async fn batch_create_missions_refuses_an_empty_batch() {
    let uc = usecase();
    let err = uc
        .batch_create_missions(
            &Actor {
                user_code: "alice".into(),
            },
            BatchCreateMissions {
                project_code: "p1".into(),
                mission_kind: MissionKind::Crf,
                mission_codes: vec![],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::EmptyMissionBatch)
    ));
}

#[tokio::test]
async fn batch_create_missions_refuses_a_blank_code_and_names_its_position() {
    let uc = usecase();
    let err = uc
        .batch_create_missions(
            &Actor {
                user_code: "alice".into(),
            },
            BatchCreateMissions {
                project_code: "p1".into(),
                mission_kind: MissionKind::Crf,
                mission_codes: vec!["c1".into(), "   ".into()],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::EmptyMissionCodeAtPosition(1))
    ));
}

#[tokio::test]
async fn batch_create_missions_refuses_a_code_repeated_in_the_batch() {
    let uc = usecase();
    let err = uc
        .batch_create_missions(
            &Actor {
                user_code: "alice".into(),
            },
            BatchCreateMissions {
                project_code: "p1".into(),
                mission_kind: MissionKind::Crf,
                mission_codes: vec!["c1".into(), "c2".into(), "c1".into()],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::DuplicateMission { mission_code, .. })
            if mission_code == "c1"
    ));
}

#[tokio::test]
async fn batch_create_missions_refuses_a_code_already_taken() {
    let uc = usecase();
    uc.create_mission(
        &Actor {
            user_code: "alice".into(),
        },
        CreateMission {
            project_code: "p1".into(),
            mission_kind: MissionKind::Crf,
            mission_code: "c1".into(),
            assignees: vec![],
        },
    )
    .await
    .unwrap();

    let err = uc
        .batch_create_missions(
            &Actor {
                user_code: "alice".into(),
            },
            BatchCreateMissions {
                project_code: "p1".into(),
                mission_kind: MissionKind::Crf,
                mission_codes: vec!["c2".into(), "c1".into()],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::DuplicateMission { mission_code, .. })
            if mission_code == "c1"
    ));
}

/// A usecase whose project lookup knows a project that does not
/// exist but records the caller as its leader — the state that lets a
/// test reach the project-exists check.
fn usecase_with_a_missing_project()
-> MissionUsecase<FakeMissionRepo, FakeAssigneeRepo, FakeProject, FakeUser> {
    MissionUsecase::new(MissionUsecaseConfig {
        mission_repo: FakeMissionRepo::default(),
        assignee_repo: FakeAssigneeRepo::default(),
        project_lookup: FakeProject {
            leader_for: vec!["alice"],
            missing: vec!["p2"],
        },
        user_lookup: FakeUser,
    })
}

#[tokio::test]
async fn batch_create_missions_tells_the_caller_the_project_does_not_exist() {
    let uc = usecase_with_a_missing_project();
    let err = uc
        .batch_create_missions(
            &Actor {
                user_code: "alice".into(),
            },
            BatchCreateMissions {
                project_code: "p2".into(),
                mission_kind: MissionKind::Crf,
                mission_codes: vec!["c1".into()],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::ProjectNotFound(code)) if code == "p2"
    ));
}

#[tokio::test]
async fn batch_create_missions_refuses_a_non_leader_before_it_looks_the_project_up() {
    let uc = usecase_with_a_missing_project();
    let err = uc
        .batch_create_missions(
            &Actor {
                user_code: "carol".into(),
            },
            BatchCreateMissions {
                project_code: "p2".into(),
                mission_kind: MissionKind::Crf,
                mission_codes: vec!["c1".into()],
            },
        )
        .await
        .unwrap_err();
    // The authority rule speaks first: a caller who is not a leader is
    // refused, and is not told whether the project exists.
    assert!(matches!(err, UsecaseError::Forbidden { .. }));
}

#[tokio::test]
async fn list_missions_by_project_filters_by_kind() {
    let uc = usecase();
    for (kind, code) in [(MissionKind::Crf, "c1"), (MissionKind::Sdtm, "s1")] {
        uc.create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMission {
                project_code: "p1".into(),
                mission_kind: kind,
                mission_code: code.into(),
                assignees: vec![],
            },
        )
        .await
        .unwrap();
    }
    let only_crf = uc
        .list_missions_by_project("p1", Some(MissionKind::Crf))
        .await
        .unwrap();
    assert_eq!(only_crf.len(), 1);
    assert_eq!(only_crf[0].mission_kind, MissionKind::Crf);
}

#[tokio::test]
async fn delete_mission_requires_leader() {
    let uc = usecase();
    let m = uc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMission {
                project_code: "p1".into(),
                mission_kind: MissionKind::Adam,
                mission_code: "a1".into(),
                assignees: vec![],
            },
        )
        .await
        .unwrap();
    let err = uc
        .delete_mission(
            &Actor {
                user_code: "carol".into(),
            },
            m.id,
        )
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden { .. }));
}

// ---- issue usecase ----

struct Shared {
    mission_repo: FakeMissionRepo,
    assignee_repo: FakeAssigneeRepo,
}

impl Shared {
    fn new() -> Self {
        // Share the same Arc<Mutex<Vec<(i64, Assignee)>>> between
        // the mission repo (which pushes initial assignees on
        // create) and the assignee repo (which the issue usecase
        // reads via is_assignee). Mirrors what the live Postgres
        // MissionRepo::create transaction does in one statement.
        let assignee_store: std::sync::Arc<std::sync::Mutex<Vec<(i64, Assignee)>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mission_repo = FakeMissionRepo {
            assignee_repo: Some(assignee_store.clone()),
            ..FakeMissionRepo::default()
        };
        let assignee_repo = FakeAssigneeRepo {
            assignees: assignee_store,
            ..FakeAssigneeRepo::default()
        };
        Self {
            mission_repo,
            assignee_repo,
        }
    }
    fn mission_usecase(
        &self,
    ) -> MissionUsecase<FakeMissionRepo, FakeAssigneeRepo, FakeProject, FakeUser> {
        MissionUsecase::new(MissionUsecaseConfig {
            mission_repo: self.mission_repo.clone(),
            assignee_repo: self.assignee_repo.clone(),
            project_lookup: FakeProject {
                leader_for: vec!["alice"],
                ..Default::default()
            },
            user_lookup: FakeUser,
        })
    }
    fn issue_usecase(
        &self,
    ) -> MissionIssueUsecase<FakeMissionRepo, FakeAssigneeRepo, FakeProject, FakeIssueRepo> {
        MissionIssueUsecase::new(MissionIssueUsecaseConfig {
            mission_repo: self.mission_repo.clone(),
            assignee_repo: self.assignee_repo.clone(),
            project_lookup: FakeProject {
                leader_for: vec!["alice"],
                ..Default::default()
            },
            issue_repo: FakeIssueRepo::default(),
        })
    }
    fn agent_note_usecase(
        &self,
    ) -> MissionAgentNoteUsecase<FakeMissionRepo, FakeAssigneeRepo, FakeProject, FakeAgentNoteRepo>
    {
        MissionAgentNoteUsecase::new(MissionAgentNoteUsecaseConfig {
            mission_repo: self.mission_repo.clone(),
            assignee_repo: self.assignee_repo.clone(),
            project_lookup: FakeProject {
                leader_for: vec!["alice"],
                ..Default::default()
            },
            note_repo: FakeAgentNoteRepo::default(),
        })
    }
}

async fn seed_mission_with_assignees(shared: &Shared, pairs: &[(&str, MissionRole)]) -> i64 {
    let uc = shared.mission_usecase();
    let mut assignees = Vec::new();
    for (i, (user, role)) in pairs.iter().enumerate() {
        if i == 0 {
            assignees.push(crate::usecase::AssigneeData {
                user_code: (*user).into(),
                role: *role,
            });
        }
    }
    let m = uc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMission {
                project_code: "p1".into(),
                mission_kind: MissionKind::Crf,
                mission_code: format!("c{}", pairs.len()),
                assignees,
            },
        )
        .await
        .unwrap();
    for (user, role) in pairs.iter().skip(1) {
        uc.add_assignee(
            &Actor {
                user_code: "alice".into(),
            },
            m.id,
            crate::usecase::AssigneeData {
                user_code: (*user).into(),
                role: *role,
            },
        )
        .await
        .unwrap();
    }
    let _ = AssigneeNew {
        user_code: String::new(),
        role: MissionRole::Dev,
    };
    m.id
}

#[tokio::test]
async fn issue_create_close_reopen_by_leader() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let iuc = shared.issue_usecase();

    let view = iuc
        .create_issue(
            &Actor {
                user_code: "alice".into(),
            },
            CreateIssue {
                mission_id,
                target_item: Some("form AE".into()),
                description: "first".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(view.state, IssueState::Opened);
    let closed = iuc
        .close_issue(
            &Actor {
                user_code: "alice".into(),
            },
            view.id,
        )
        .await
        .unwrap();
    assert_eq!(closed.state, IssueState::Closed);
    let reopened = iuc
        .reopen_issue(
            &Actor {
                user_code: "alice".into(),
            },
            view.id,
        )
        .await
        .unwrap();
    assert_eq!(reopened.state, IssueState::Opened);
}

#[tokio::test]
async fn issue_qc_assignee_can_create_and_close() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Qc)]).await;
    let iuc = shared.issue_usecase();
    let view = iuc
        .create_issue(
            &Actor {
                user_code: "u1".into(),
            },
            CreateIssue {
                mission_id,
                target_item: None,
                description: "first".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(view.issuer, "u1");
    iuc.close_issue(
        &Actor {
            user_code: "u1".into(),
        },
        view.id,
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn issue_dev_assignee_can_only_comment() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let iuc = shared.issue_usecase();

    let issue = iuc
        .create_issue(
            &Actor {
                user_code: "alice".into(),
            },
            CreateIssue {
                mission_id,
                target_item: None,
                description: "first".into(),
            },
        )
        .await
        .unwrap();

    let dev = Actor {
        user_code: "u1".into(),
    };
    iuc.append_comment(&dev, issue.id, "hello".into())
        .await
        .unwrap();
    let err = iuc
        .create_issue(
            &dev,
            CreateIssue {
                mission_id,
                target_item: None,
                description: "second".into(),
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden { .. }));
    let err = iuc.close_issue(&dev, issue.id).await.unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden { .. }));
    let err = iuc.reopen_issue(&dev, issue.id).await.unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden { .. }));
    let err = iuc
        .update_issue_description(&dev, issue.id, "new".into())
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden { .. }));
}

#[tokio::test]
async fn issue_close_is_idempotent() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let iuc = shared.issue_usecase();
    let issue = iuc
        .create_issue(
            &Actor {
                user_code: "alice".into(),
            },
            CreateIssue {
                mission_id,
                target_item: None,
                description: "first".into(),
            },
        )
        .await
        .unwrap();
    iuc.append_comment(
        &Actor {
            user_code: "alice".into(),
        },
        issue.id,
        "before close".into(),
    )
    .await
    .unwrap();
    let once = iuc
        .close_issue(
            &Actor {
                user_code: "alice".into(),
            },
            issue.id,
        )
        .await
        .unwrap();
    let twice = iuc
        .close_issue(
            &Actor {
                user_code: "alice".into(),
            },
            issue.id,
        )
        .await
        .unwrap();
    assert_eq!(once.state, IssueState::Closed);
    assert_eq!(twice.state, IssueState::Closed);
    assert_eq!(twice.comments.len(), 1);
}

#[tokio::test]
async fn issue_reopen_is_idempotent() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let iuc = shared.issue_usecase();
    let issue = iuc
        .create_issue(
            &Actor {
                user_code: "alice".into(),
            },
            CreateIssue {
                mission_id,
                target_item: None,
                description: "first".into(),
            },
        )
        .await
        .unwrap();
    let first = iuc
        .reopen_issue(
            &Actor {
                user_code: "alice".into(),
            },
            issue.id,
        )
        .await
        .unwrap();
    let second = iuc
        .reopen_issue(
            &Actor {
                user_code: "alice".into(),
            },
            issue.id,
        )
        .await
        .unwrap();
    assert_eq!(first.state, IssueState::Opened);
    assert_eq!(second.state, IssueState::Opened);
}

#[tokio::test]
async fn issue_update_description_allowed_on_closed() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let iuc = shared.issue_usecase();
    let issue = iuc
        .create_issue(
            &Actor {
                user_code: "alice".into(),
            },
            CreateIssue {
                mission_id,
                target_item: None,
                description: "first".into(),
            },
        )
        .await
        .unwrap();
    iuc.close_issue(
        &Actor {
            user_code: "alice".into(),
        },
        issue.id,
    )
    .await
    .unwrap();
    let updated = iuc
        .update_issue_description(
            &Actor {
                user_code: "alice".into(),
            },
            issue.id,
            "second".into(),
        )
        .await
        .unwrap();
    assert_eq!(updated.description, "second");
    assert_eq!(updated.state, IssueState::Closed);
}

#[tokio::test]
async fn issue_update_description_rejects_whitespace() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let iuc = shared.issue_usecase();
    let issue = iuc
        .create_issue(
            &Actor {
                user_code: "alice".into(),
            },
            CreateIssue {
                mission_id,
                target_item: None,
                description: "first".into(),
            },
        )
        .await
        .unwrap();
    let err = iuc
        .update_issue_description(
            &Actor {
                user_code: "alice".into(),
            },
            issue.id,
            "   ".into(),
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::EmptyIssueDescription)
    ));
}

#[tokio::test]
async fn issue_append_comment_rejects_whitespace() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let iuc = shared.issue_usecase();
    let issue = iuc
        .create_issue(
            &Actor {
                user_code: "alice".into(),
            },
            CreateIssue {
                mission_id,
                target_item: None,
                description: "first".into(),
            },
        )
        .await
        .unwrap();
    let err = iuc
        .append_comment(
            &Actor {
                user_code: "u1".into(),
            },
            issue.id,
            "  ".into(),
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::EmptyCommentContent)
    ));
}

// ===========================================================================
// Mission agent notes
// ===========================================================================

#[tokio::test]
async fn agent_note_records_the_conversation_it_names() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();
    let conversation_id = Uuid::new_v4();

    let view = nuc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id,
                content: "Filled the AE form's date picker.".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(view.conversation_id, conversation_id);
    assert_eq!(view.content, "Filled the AE form's date picker.");
    assert_eq!(view.mission_id, mission_id);
}

#[tokio::test]
async fn agent_note_stores_a_conversation_the_server_knows_nothing_about() {
    // The mission crate treats the conversation identifier as opaque:
    // it does not check that the conversation exists, and it does not
    // resolve its owner. A note is never dropped over a lookup.
    //
    // The nil UUID is the sharpest case of that: it can never be a
    // real conversation's id, so if anything were going to refuse it,
    // this is where it would show.
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();
    let conversation_id = Uuid::nil();

    let view = nuc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id,
                content: "note".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(view.conversation_id, conversation_id);

    let one = nuc.get_agent_note_by_id(view.id).await.unwrap();
    assert_eq!(one.conversation_id, conversation_id);
}

#[tokio::test]
async fn agent_note_create_is_allowed_for_a_dev_assignee() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    nuc.create_agent_note(
        &Actor {
            user_code: "u1".into(),
        },
        CreateAgentNote {
            mission_id,
            conversation_id: Uuid::new_v4(),
            content: "note".into(),
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn agent_note_create_is_allowed_for_a_qc_assignee() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Qc)]).await;
    let nuc = shared.agent_note_usecase();

    nuc.create_agent_note(
        &Actor {
            user_code: "u1".into(),
        },
        CreateAgentNote {
            mission_id,
            conversation_id: Uuid::new_v4(),
            content: "note".into(),
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn agent_note_create_is_allowed_for_a_project_leader() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    nuc.create_agent_note(
        &Actor {
            user_code: "alice".into(),
        },
        CreateAgentNote {
            mission_id,
            conversation_id: Uuid::new_v4(),
            content: "note".into(),
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn agent_note_create_is_refused_for_an_outsider() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    let err = nuc
        .create_agent_note(
            &Actor {
                user_code: "carol".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id: Uuid::new_v4(),
                content: "note".into(),
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden { .. }));
}

#[tokio::test]
async fn agent_note_create_rejects_empty_content() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    let err = nuc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id: Uuid::new_v4(),
                content: "   ".into(),
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::EmptyAgentNoteContent)
    ));
}

#[tokio::test]
async fn agent_note_list_omits_the_content_and_read_returns_it() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    let created = nuc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id: Uuid::new_v4(),
                content: "a long note".into(),
            },
        )
        .await
        .unwrap();

    let list = nuc.list_agent_notes_by_mission(mission_id).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].conversation_id, created.conversation_id);
    assert_eq!(list[0].id, created.id);

    let one = nuc.get_agent_note_by_id(created.id).await.unwrap();
    assert_eq!(one.content, "a long note");
}

#[tokio::test]
async fn agent_note_read_is_open_to_any_caller() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    let created = nuc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id: Uuid::new_v4(),
                content: "note".into(),
            },
        )
        .await
        .unwrap();

    // "carol" is neither an assignee nor a leader, but reading is
    // open to any authenticated user.
    let one = nuc.get_agent_note_by_id(created.id).await.unwrap();
    assert_eq!(one.id, created.id);
    let list = nuc.list_agent_notes_by_mission(mission_id).await.unwrap();
    assert_eq!(list.len(), 1);
}

#[tokio::test]
async fn agent_note_update_changes_only_the_content() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    let created = nuc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id: Uuid::new_v4(),
                content: "wrong".into(),
            },
        )
        .await
        .unwrap();

    let updated = nuc
        .update_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            created.id,
            "right".into(),
        )
        .await
        .unwrap();
    assert_eq!(updated.content, "right");
    assert_eq!(updated.conversation_id, created.conversation_id);
    assert_eq!(updated.mission_id, mission_id);
}

#[tokio::test]
async fn agent_note_update_is_refused_for_an_outsider() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    let created = nuc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id: Uuid::new_v4(),
                content: "note".into(),
            },
        )
        .await
        .unwrap();

    let err = nuc
        .update_agent_note(
            &Actor {
                user_code: "carol".into(),
            },
            created.id,
            "rewritten".into(),
        )
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden { .. }));

    // The stored note is untouched.
    let one = nuc.get_agent_note_by_id(created.id).await.unwrap();
    assert_eq!(one.content, "note");
}

#[tokio::test]
async fn agent_note_update_rejects_empty_content() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    let created = nuc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id: Uuid::new_v4(),
                content: "note".into(),
            },
        )
        .await
        .unwrap();

    let err = nuc
        .update_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            created.id,
            "  ".into(),
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::EmptyAgentNoteContent)
    ));
}

#[tokio::test]
async fn agent_note_delete_removes_it_and_leaves_siblings_alone() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    let first = nuc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id: Uuid::new_v4(),
                content: "first".into(),
            },
        )
        .await
        .unwrap();
    let second = nuc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id: Uuid::new_v4(),
                content: "second".into(),
            },
        )
        .await
        .unwrap();

    nuc.delete_agent_note(
        &Actor {
            user_code: "u1".into(),
        },
        first.id,
    )
    .await
    .unwrap();

    let list = nuc.list_agent_notes_by_mission(mission_id).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, second.id);
}

#[tokio::test]
async fn agent_note_delete_is_refused_for_an_outsider() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    let created = nuc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNote {
                mission_id,
                conversation_id: Uuid::new_v4(),
                content: "note".into(),
            },
        )
        .await
        .unwrap();

    let err = nuc
        .delete_agent_note(
            &Actor {
                user_code: "carol".into(),
            },
            created.id,
        )
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden { .. }));

    // The note survives the refused delete.
    let list = nuc.list_agent_notes_by_mission(mission_id).await.unwrap();
    assert_eq!(list.len(), 1);
}

#[tokio::test]
async fn agent_note_update_reports_a_missing_note_as_not_found() {
    let shared = Shared::new();
    let mission_id = seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    let err = nuc
        .update_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            9999,
            "note".into(),
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::AgentNoteNotFound)
    ));
    let _ = mission_id;
}

#[tokio::test]
async fn agent_note_delete_reports_a_missing_note_as_not_found() {
    let shared = Shared::new();
    seed_mission_with_assignees(&shared, &[("u1", MissionRole::Dev)]).await;
    let nuc = shared.agent_note_usecase();

    let err = nuc
        .delete_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            9999,
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Domain(DomainError::AgentNoteNotFound)
    ));
}
