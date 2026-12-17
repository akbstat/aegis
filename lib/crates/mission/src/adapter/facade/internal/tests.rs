use std::sync::Arc;

use apis::mission::{
    Actor, AssigneeData, BatchCreateMissionsRequest, CreateAgentNoteRequest, CreateMissionRequest,
    ListAgentNotesByMissionRequest, ListMissionsByProjectRequest, ListMissionsByUserRequest,
    MissionKind as ApiKind, MissionRole as ApiRole, MissionService, UpdateAgentNoteRequest,
};
use uuid::Uuid;

use crate::usecase::{
    MissionAgentNoteUsecase, MissionAgentNoteUsecaseConfig, MissionIssueUsecase,
    MissionIssueUsecaseConfig, MissionUsecase, MissionUsecaseConfig,
};

#[path = "../../../test_support.rs"]
mod test_support;
use test_support::{
    FakeAgentNoteRepo, FakeAssigneeRepo, FakeIssueRepo, FakeMissionRepo, FakeProject, FakeUser,
};

use super::service::MissionServiceImpl;

fn service() -> MissionServiceImpl<
    FakeMissionRepo,
    FakeAssigneeRepo,
    FakeProject,
    FakeUser,
    FakeIssueRepo,
    FakeAgentNoteRepo,
> {
    // One shared mission repo across all three usecases, so the
    // agent-note usecase can resolve the mission it is called
    // against. `FakeMissionRepo` clones share their store.
    //
    // The mission repo and the assignee repo share one assignee
    // store, so the assignees a mission is created with land in
    // the store the note usecase reads via `is_assignee` — the
    // same arrangement the live Postgres create transaction makes.
    let assignee_store: std::sync::Arc<std::sync::Mutex<Vec<(i64, crate::domain::Assignee)>>> =
        std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mission_repo = FakeMissionRepo {
        assignee_repo: Some(assignee_store.clone()),
        ..FakeMissionRepo::default()
    };
    let assignee_repo = FakeAssigneeRepo {
        assignees: assignee_store,
        ..FakeAssigneeRepo::default()
    };
    let project_lookup = FakeProject {
        leader_for: vec!["alice"],
        ..Default::default()
    };
    let usecase = MissionUsecase::new(MissionUsecaseConfig {
        mission_repo: mission_repo.clone(),
        assignee_repo: assignee_repo.clone(),
        project_lookup: FakeProject {
            leader_for: vec!["alice"],
            ..Default::default()
        },
        user_lookup: FakeUser,
    });
    let issue_usecase = MissionIssueUsecase::new(MissionIssueUsecaseConfig {
        mission_repo: mission_repo.clone(),
        assignee_repo: assignee_repo.clone(),
        project_lookup: FakeProject {
            leader_for: vec!["alice"],
            ..Default::default()
        },
        issue_repo: FakeIssueRepo::default(),
    });
    let agent_note_usecase = MissionAgentNoteUsecase::new(MissionAgentNoteUsecaseConfig {
        mission_repo,
        assignee_repo,
        project_lookup,
        note_repo: FakeAgentNoteRepo::default(),
    });
    MissionServiceImpl::from_usecase(usecase, issue_usecase, agent_note_usecase)
}

#[tokio::test]
async fn facade_create_mission_for_non_leader_returns_forbidden() {
    let svc = Arc::new(service());
    let err = svc
        .create_mission(
            &Actor {
                user_code: "carol".into(),
            },
            CreateMissionRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_code: "c1".into(),
                assignees: vec![],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        apis::mission::MissionApiError::Forbidden { .. }
    ));
}

#[tokio::test]
async fn facade_create_then_list_by_project() {
    let svc = Arc::new(service());
    let view = svc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMissionRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Sdtm,
                mission_code: "c1".into(),
                assignees: vec![AssigneeData {
                    user_code: "u1".into(),
                    role: ApiRole::Dev,
                }],
            },
        )
        .await
        .unwrap();
    assert_eq!(view.mission_code, "c1");

    let list = svc
        .list_missions_by_project(ListMissionsByProjectRequest {
            project_code: "p1".into(),
            kind: None,
        })
        .await
        .unwrap();
    assert_eq!(list.len(), 1);

    let user_view = svc
        .list_missions_by_user(ListMissionsByUserRequest {
            user_code: "u1".into(),
        })
        .await
        .unwrap();
    assert_eq!(user_view.len(), 1);
}

#[tokio::test]
async fn facade_batch_create_missions_carries_the_batch_across_the_port() {
    let svc = Arc::new(service());
    let views = svc
        .batch_create_missions(
            &Actor {
                user_code: "alice".into(),
            },
            BatchCreateMissionsRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_codes: vec!["c1".into(), "c2".into()],
            },
        )
        .await
        .unwrap();
    assert_eq!(views.len(), 2);
    assert_eq!(views[0].mission_code, "c1");
    assert_eq!(views[1].mission_code, "c2");
    assert!(views.iter().all(|v| v.project_code == "p1"));
    assert!(views.iter().all(|v| v.assignees.is_empty()));
}

#[tokio::test]
async fn facade_batch_create_missions_maps_a_blank_code_onto_a_validation_failure() {
    let svc = Arc::new(service());
    let err = svc
        .batch_create_missions(
            &Actor {
                user_code: "alice".into(),
            },
            BatchCreateMissionsRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_codes: vec!["c1".into(), "  ".into()],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, apis::mission::MissionApiError::Validation(_)));
}

#[tokio::test]
async fn facade_batch_create_missions_maps_a_duplicate_onto_a_duplicate_failure() {
    let svc = Arc::new(service());
    svc.create_mission(
        &Actor {
            user_code: "alice".into(),
        },
        CreateMissionRequest {
            project_code: "p1".into(),
            mission_kind: ApiKind::Crf,
            mission_code: "c1".into(),
            assignees: vec![],
        },
    )
    .await
    .unwrap();

    let err = svc
        .batch_create_missions(
            &Actor {
                user_code: "alice".into(),
            },
            BatchCreateMissionsRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_codes: vec!["c2".into(), "c1".into()],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        apis::mission::MissionApiError::DuplicateMission { .. }
    ));
}

#[tokio::test]
async fn facade_batch_create_missions_maps_an_empty_batch_onto_a_validation_failure() {
    let svc = Arc::new(service());
    let err = svc
        .batch_create_missions(
            &Actor {
                user_code: "alice".into(),
            },
            BatchCreateMissionsRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_codes: vec![],
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, apis::mission::MissionApiError::Validation(_)));
}

#[tokio::test]
async fn facade_add_assignee_then_remove() {
    let svc = Arc::new(service());
    let m = svc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMissionRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_code: "c1".into(),
                assignees: vec![],
            },
        )
        .await
        .unwrap();

    let a = svc
        .add_assignee(
            &Actor {
                user_code: "alice".into(),
            },
            m.id,
            AssigneeData {
                user_code: "u2".into(),
                role: ApiRole::Qc,
            },
        )
        .await
        .unwrap();
    assert_eq!(a.user_code, "u2");

    svc.remove_assignee(
        &Actor {
            user_code: "alice".into(),
        },
        m.id,
        a.id,
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn facade_duplicate_assignee_returns_duplicate_error() {
    let svc = Arc::new(service());
    let m = svc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMissionRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_code: "c1".into(),
                assignees: vec![],
            },
        )
        .await
        .unwrap();

    // Add u1/Dev first via the standalone endpoint so the
    // (fake) assignee repo sees it.
    svc.add_assignee(
        &Actor {
            user_code: "alice".into(),
        },
        m.id,
        AssigneeData {
            user_code: "u1".into(),
            role: ApiRole::Dev,
        },
    )
    .await
    .unwrap();

    let err = svc
        .add_assignee(
            &Actor {
                user_code: "alice".into(),
            },
            m.id,
            AssigneeData {
                user_code: "u1".into(),
                role: ApiRole::Dev,
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        apis::mission::MissionApiError::DuplicateAssignee { .. }
    ));
}

#[tokio::test]
async fn facade_delete_cascades_assignees() {
    let svc = Arc::new(service());
    let m = svc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMissionRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_code: "c1".into(),
                assignees: vec![AssigneeData {
                    user_code: "u1".into(),
                    role: ApiRole::Dev,
                }],
            },
        )
        .await
        .unwrap();
    svc.delete_mission(
        &Actor {
            user_code: "alice".into(),
        },
        m.id,
    )
    .await
    .unwrap();
    let err = svc.get_mission_by_id(m.id).await.unwrap_err();
    assert!(matches!(err, apis::mission::MissionApiError::NotFound));

    let user_view = svc
        .list_missions_by_user(ListMissionsByUserRequest {
            user_code: "u1".into(),
        })
        .await
        .unwrap();
    assert!(user_view.is_empty());
}

#[tokio::test]
async fn facade_create_agent_note_records_the_conversation_it_names() {
    let svc = Arc::new(service());
    let m = svc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMissionRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_code: "c1".into(),
                assignees: vec![AssigneeData {
                    user_code: "u1".into(),
                    role: ApiRole::Dev,
                }],
            },
        )
        .await
        .unwrap();

    let note = svc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNoteRequest {
                mission_id: m.id,
                conversation_id: Uuid::new_v4(),
                content: "Fixed the AE form's date picker.".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(note.content, "Fixed the AE form's date picker.");

    let one = svc.get_agent_note_by_id(note.id).await.unwrap();
    assert_eq!(one.id, note.id);
    assert_eq!(one.content, "Fixed the AE form's date picker.");
}

#[tokio::test]
async fn facade_list_agent_notes_omits_the_content() {
    let svc = Arc::new(service());
    let m = svc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMissionRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_code: "c1".into(),
                assignees: vec![AssigneeData {
                    user_code: "u1".into(),
                    role: ApiRole::Dev,
                }],
            },
        )
        .await
        .unwrap();

    let note = svc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNoteRequest {
                mission_id: m.id,
                conversation_id: Uuid::new_v4(),
                content: "a long note".into(),
            },
        )
        .await
        .unwrap();

    let list = svc
        .list_agent_notes_by_mission(ListAgentNotesByMissionRequest { mission_id: m.id })
        .await
        .unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].conversation_id, note.conversation_id);
}

#[tokio::test]
async fn facade_create_agent_note_for_an_outsider_returns_forbidden() {
    let svc = Arc::new(service());
    let m = svc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMissionRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_code: "c1".into(),
                assignees: vec![AssigneeData {
                    user_code: "u1".into(),
                    role: ApiRole::Dev,
                }],
            },
        )
        .await
        .unwrap();

    let err = svc
        .create_agent_note(
            &Actor {
                user_code: "carol".into(),
            },
            CreateAgentNoteRequest {
                mission_id: m.id,
                conversation_id: Uuid::new_v4(),
                content: "note".into(),
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        apis::mission::MissionApiError::Forbidden { .. }
    ));
}

#[tokio::test]
async fn facade_update_and_delete_agent_note() {
    let svc = Arc::new(service());
    let m = svc
        .create_mission(
            &Actor {
                user_code: "alice".into(),
            },
            CreateMissionRequest {
                project_code: "p1".into(),
                mission_kind: ApiKind::Crf,
                mission_code: "c1".into(),
                assignees: vec![AssigneeData {
                    user_code: "u1".into(),
                    role: ApiRole::Dev,
                }],
            },
        )
        .await
        .unwrap();

    let note = svc
        .create_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            CreateAgentNoteRequest {
                mission_id: m.id,
                conversation_id: Uuid::new_v4(),
                content: "wrong".into(),
            },
        )
        .await
        .unwrap();

    let updated = svc
        .update_agent_note(
            &Actor {
                user_code: "u1".into(),
            },
            note.id,
            UpdateAgentNoteRequest {
                content: "right".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(updated.content, "right");
    assert_eq!(updated.conversation_id, note.conversation_id);

    svc.delete_agent_note(
        &Actor {
            user_code: "u1".into(),
        },
        note.id,
    )
    .await
    .unwrap();

    let err = svc.get_agent_note_by_id(note.id).await.unwrap_err();
    assert!(matches!(
        err,
        apis::mission::MissionApiError::AgentNoteNotFound
    ));
}
