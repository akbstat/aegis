use std::sync::Arc;

use apis::mission::{
    Actor, AssigneeData, BatchCreateMissionsRequest, CreateMissionRequest,
    ListMissionsByProjectRequest, ListMissionsByUserRequest, MissionKind as ApiKind,
    MissionRole as ApiRole, MissionService,
};

use crate::usecase::{
    MissionIssueUsecase, MissionIssueUsecaseConfig, MissionUsecase, MissionUsecaseConfig,
};

#[path = "../../../test_support.rs"]
mod test_support;
use test_support::{FakeAssigneeRepo, FakeIssueRepo, FakeMissionRepo, FakeProject, FakeUser};

use super::service::MissionServiceImpl;

fn service()
-> MissionServiceImpl<FakeMissionRepo, FakeAssigneeRepo, FakeProject, FakeUser, FakeIssueRepo> {
    // One shared mission repo across both usecases, so the issue
    // usecase can resolve the mission it is called against.
    // `FakeMissionRepo` clones share their store.
    //
    // The mission repo and the assignee repo share one assignee
    // store, so the assignees a mission is created with land in
    // the store the issue usecase reads via `is_assignee` — the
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
        mission_repo,
        assignee_repo,
        project_lookup: FakeProject {
            leader_for: vec!["alice"],
            ..Default::default()
        },
        issue_repo: FakeIssueRepo::default(),
    });
    MissionServiceImpl::from_usecase(usecase, issue_usecase)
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
