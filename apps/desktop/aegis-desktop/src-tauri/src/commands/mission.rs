use tracing::Instrument;

use crate::http::client::TRACE_ID;
use crate::http::dto::ApiError;
use crate::http::mission::{
    self, AssigneeDataArg, AssigneeViewResponse, CreateMissionRequest, MissionViewResponse,
};
use crate::state::{Caller, RequestContext, SharedAppState};

// Tauri command argument conventions:
// Every other command in this crate (see commands/crf/form.rs,
// commands/user.rs, etc.) takes its arguments as separate function
// parameters — Tauri maps each JSON key in the args object to a
// parameter by camelCase name. The `kind` / `mission_kind` / `role`
// strings are re-parsed via serde's JSON deserialize so the call sites
// get validation errors back as `ApiError::Parse` instead of an
// opaque Tauri decode error.

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMissionAssigneeArg {
    pub user_code: String,
    pub role: String,
}

/// The mission kind a command's payload names.
///
/// The kind is re-parsed via serde's JSON deserialize so the call sites
/// get validation errors back as `ApiError::Parse` instead of an opaque
/// Tauri decode error.
pub fn parse_kind(s: &str) -> Result<crate::http::mission::MissionKind, ApiError> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).map_err(|e| ApiError::Parse {
        message: e.to_string(),
    })
}

fn parse_role(s: &str) -> Result<crate::http::mission::MissionRole, ApiError> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).map_err(|e| ApiError::Parse {
        message: e.to_string(),
    })
}

fn parse_issue_state(s: &str) -> Result<crate::http::mission::IssueState, ApiError> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).map_err(|e| ApiError::Parse {
        message: e.to_string(),
    })
}

#[tauri::command]
pub async fn list_missions_by_project(
    app_state: tauri::State<'_, SharedAppState>,
    project_code: String,
    kind: Option<String>,
) -> Result<Vec<MissionViewResponse>, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    list_missions_by_project_impl(app_state.inner(), &req_ctx, project_code, kind).await
}

pub async fn list_missions_by_project_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    project_code: String,
    kind: Option<String>,
) -> Result<Vec<MissionViewResponse>, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "list_missions_by_project"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                let kind = match kind.as_deref() {
                    Some(s) => Some(parse_kind(s)?),
                    None => None,
                };
                mission::list_by_project(&app_state.http_client(), &project_code, kind).await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

#[tauri::command]
pub async fn add_assignee(
    app_state: tauri::State<'_, SharedAppState>,
    mission_id: i64,
    body: AssigneeDataArg,
) -> Result<AssigneeViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    add_assignee_impl(app_state.inner(), &req_ctx, mission_id, body).await
}

pub async fn add_assignee_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    mission_id: i64,
    body: AssigneeDataArg,
) -> Result<AssigneeViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "add_assignee"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                mission::add_assignee(&app_state.http_client(), mission_id, body).await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

#[tauri::command]
pub async fn remove_assignee(
    app_state: tauri::State<'_, SharedAppState>,
    mission_id: i64,
    assignee_id: i64,
) -> Result<(), ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    remove_assignee_impl(app_state.inner(), &req_ctx, mission_id, assignee_id).await
}

pub async fn remove_assignee_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    mission_id: i64,
    assignee_id: i64,
) -> Result<(), ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "remove_assignee"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                mission::remove_assignee(&app_state.http_client(), mission_id, assignee_id).await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

#[tauri::command]
pub async fn create_mission(
    app_state: tauri::State<'_, SharedAppState>,
    project_code: String,
    mission_kind: String,
    mission_code: String,
    assignees: Vec<CreateMissionAssigneeArg>,
) -> Result<MissionViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    create_mission_impl(
        app_state.inner(),
        &req_ctx,
        project_code,
        mission_kind,
        mission_code,
        assignees,
    )
    .await
}

pub async fn create_mission_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    project_code: String,
    mission_kind: String,
    mission_code: String,
    assignees: Vec<CreateMissionAssigneeArg>,
) -> Result<MissionViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "create_mission"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                let assignees = assignees
                    .into_iter()
                    .map(|a| -> Result<AssigneeDataArg, ApiError> {
                        Ok(AssigneeDataArg {
                            user_code: a.user_code,
                            role: parse_role(&a.role)?,
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                mission::create_mission(
                    &app_state.http_client(),
                    CreateMissionRequest {
                        project_code,
                        mission_kind: parse_kind(&mission_kind)?,
                        mission_code,
                        assignees,
                    },
                )
                .await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

#[tauri::command]
pub async fn list_issues_by_mission(
    app_state: tauri::State<'_, SharedAppState>,
    mission_id: i64,
    state: Option<String>,
) -> Result<Vec<mission::IssueViewResponse>, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    list_issues_by_mission_impl(app_state.inner(), &req_ctx, mission_id, state).await
}

pub async fn list_issues_by_mission_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    mission_id: i64,
    state: Option<String>,
) -> Result<Vec<mission::IssueViewResponse>, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "list_issues_by_mission"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                let parsed = match state.as_deref() {
                    Some(s) => Some(parse_issue_state(s)?),
                    None => None,
                };
                mission::list_issues_by_mission(&app_state.http_client(), mission_id, parsed).await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

#[tauri::command]
pub async fn create_issue(
    app_state: tauri::State<'_, SharedAppState>,
    mission_id: i64,
    body: mission::CreateIssueRequest,
) -> Result<mission::IssueViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    create_issue_impl(app_state.inner(), &req_ctx, mission_id, body).await
}

pub async fn create_issue_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    mission_id: i64,
    body: mission::CreateIssueRequest,
) -> Result<mission::IssueViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "create_issue"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                mission::create_issue(&app_state.http_client(), mission_id, body).await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

#[tauri::command]
pub async fn patch_issue_state(
    app_state: tauri::State<'_, SharedAppState>,
    issue_id: i64,
    state: String,
) -> Result<mission::IssueViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    patch_issue_state_impl(app_state.inner(), &req_ctx, issue_id, state).await
}

pub async fn patch_issue_state_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    issue_id: i64,
    state: String,
) -> Result<mission::IssueViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "patch_issue_state"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                mission::patch_issue_state(
                    &app_state.http_client(),
                    issue_id,
                    parse_issue_state(&state)?,
                )
                .await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

#[tauri::command]
pub async fn update_issue_description(
    app_state: tauri::State<'_, SharedAppState>,
    issue_id: i64,
    body: mission::UpdateIssueDescriptionRequest,
) -> Result<mission::IssueViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    update_issue_description_impl(app_state.inner(), &req_ctx, issue_id, body).await
}

pub async fn update_issue_description_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    issue_id: i64,
    body: mission::UpdateIssueDescriptionRequest,
) -> Result<mission::IssueViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "update_issue_description"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                mission::update_issue_description(&app_state.http_client(), issue_id, body).await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

#[tauri::command]
pub async fn append_comment(
    app_state: tauri::State<'_, SharedAppState>,
    issue_id: i64,
    body: mission::AppendCommentRequest,
) -> Result<mission::IssueViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    append_comment_impl(app_state.inner(), &req_ctx, issue_id, body).await
}

pub async fn append_comment_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    issue_id: i64,
    body: mission::AppendCommentRequest,
) -> Result<mission::IssueViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "append_comment"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                mission::append_comment(&app_state.http_client(), issue_id, body).await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

/// `POST /api/mission/batch` — create several missions that share one
/// project and one kind.
///
/// The batch is atomic: either every code lands or none of them does.
#[tauri::command]
pub async fn batch_create_missions(
    app_state: tauri::State<'_, SharedAppState>,
    project_code: String,
    mission_kind: String,
    mission_codes: Vec<String>,
) -> Result<Vec<mission::MissionViewResponse>, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    batch_create_missions_impl(
        app_state.inner(),
        &req_ctx,
        project_code,
        mission_kind,
        mission_codes,
    )
    .await
}

pub async fn batch_create_missions_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    project_code: String,
    mission_kind: String,
    mission_codes: Vec<String>,
) -> Result<Vec<mission::MissionViewResponse>, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "batch_create_missions"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                let kind = parse_kind(&mission_kind)?;
                mission::batch_create_missions(
                    &app_state.http_client(),
                    mission::BatchCreateMissionsRequest {
                        project_code,
                        mission_kind: kind,
                        mission_codes,
                    },
                )
                .await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

/// `GET /api/mission/by-mission/{mission_id}/agent-notes` — the notes an
/// agent has left on a mission.
///
/// The list carries the conversation each note names, so the agent
/// mission page finds a mission's conversation by asking once.
#[tauri::command]
pub async fn list_agent_notes_by_mission(
    app_state: tauri::State<'_, SharedAppState>,
    mission_id: i64,
) -> Result<Vec<mission::AgentNoteSummaryViewResponse>, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    list_agent_notes_by_mission_impl(app_state.inner(), &req_ctx, mission_id).await
}

pub async fn list_agent_notes_by_mission_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    mission_id: i64,
) -> Result<Vec<mission::AgentNoteSummaryViewResponse>, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "list_agent_notes_by_mission"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                mission::list_agent_notes_by_mission(&app_state.http_client(), mission_id).await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

/// `POST /api/mission/by-mission/{mission_id}/agent-notes` — record an
/// agent's working note on a mission.
///
/// The note names the conversation the agent worked in, and carries the
/// agent's own account of what it did.
#[tauri::command]
pub async fn create_agent_note(
    app_state: tauri::State<'_, SharedAppState>,
    mission_id: i64,
    body: mission::CreateAgentNoteRequest,
) -> Result<mission::AgentNoteViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    create_agent_note_impl(app_state.inner(), &req_ctx, mission_id, body).await
}

pub async fn create_agent_note_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    mission_id: i64,
    body: mission::CreateAgentNoteRequest,
) -> Result<mission::AgentNoteViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "create_agent_note"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                mission::create_agent_note(&app_state.http_client(), mission_id, body).await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result
    }
    .instrument(span)
    .await
}

#[cfg(test)]
mod tests {
    //! Wire-shape tests. Tauri routes JSON keys to function parameters
    //! by camelCase name, so the frontend wrappers must send exactly:
    //!
    //!   list_missions_by_project: { projectCode, kind? }
    //!   add_assignee:             { missionId, body: { userCode, role } }
    //!   remove_assignee:          { missionId, assigneeId }
    //!   create_mission:           { projectCode, missionKind, missionCode,
    //!                              assignees: [{ userCode, role }] }
    //!   list_issues_by_mission:   { missionId, state? }
    //!   create_issue:             { missionId, body: { targetItem?, description } }
    //!   patch_issue_state:        { issueId, state: "opened"|"closed" }
    //!   update_issue_description: { issueId, body: { description } }
    //!   append_comment:           { issueId, body: { content } }
    //!   batch_create_missions:    { projectCode, missionKind, missionCodes }
    //!   list_agent_notes_by_mission: { missionId }
    //!   create_agent_note:        { missionId, body: { conversationId, content } }
    //!
    //! These tests pin the deserialization shape of the only nested
    //! struct (`CreateMissionAssigneeArg`) and assert the camelCase
    //! convention holds, so a future rename can't silently desync
    //! Rust and TS.

    use super::*;
    use crate::commands::test_support::assert_invoke_keys;
    use serde_json::json;

    /// The invoke payload keys each command expects.
    const EXPECTED_INVOKE_KEYS: &[(&str, &[&str])] = &[
        (
            "batch_create_missions",
            &["projectCode", "missionKind", "missionCodes"],
        ),
        ("list_agent_notes_by_mission", &["missionId"]),
        ("create_agent_note", &["missionId", "body"]),
    ];

    /// This test extracts the parameter names from the command signatures
    /// in this very file and checks them against
    /// [`EXPECTED_INVOKE_KEYS`], so renaming a Rust parameter breaks here
    /// instead of at runtime.
    #[test]
    fn invoke_keys_match_the_documented_shape() {
        assert_invoke_keys(include_str!("mission.rs"), EXPECTED_INVOKE_KEYS);
    }

    #[test]
    fn create_mission_assignee_arg_deserializes_camel_case_payload() {
        let raw = json!({ "userCode": "carol", "role": "qc" });
        let a: CreateMissionAssigneeArg = serde_json::from_value(raw).unwrap();
        assert_eq!(a.user_code, "carol");
        assert_eq!(a.role, "qc");
    }

    #[test]
    fn create_mission_assignee_arg_rejects_snake_case_payload() {
        // The frontend always sends camelCase; if a future refactor
        // forgets the rename_all, this guard catches it before runtime.
        let raw = json!({ "user_code": "carol", "role": "qc" });
        let result: Result<CreateMissionAssigneeArg, _> = serde_json::from_value(raw);
        assert!(
            result.is_err(),
            "snake_case user_code must not parse against camelCase CreateMissionAssigneeArg"
        );
    }

    #[test]
    fn create_issue_request_deserializes_camel_case_payload() {
        // Frontend sends { missionId, body: { targetItem?, description } }.
        let raw = json!({
            "missionId": 10,
            "body": { "targetItem": "AE", "description": "missing row" }
        });
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Wrapper {
            mission_id: i64,
            body: mission::CreateIssueRequest,
        }
        let w: Wrapper = serde_json::from_value(raw).unwrap();
        assert_eq!(w.mission_id, 10);
        assert_eq!(w.body.target_item.as_deref(), Some("AE"));
        assert_eq!(w.body.description, "missing row");
    }

    #[test]
    fn create_issue_request_with_omitted_target_item_parses_as_none() {
        // Frontend may omit `targetItem` for whole-mission issues;
        // serde must accept that. Negative "rejects snake_case" test is
        // not applicable here because `target_item: Option<String>` +
        // `#[serde(default)]` make the snake_case key silently None
        // (the `rename_all = "camelCase"` rule still pins the wire to
        // `targetItem`, but unknown fields are ignored by default and
        // the optional field falls back to None).
        let raw = json!({
            "missionId": 10,
            "body": { "description": "missing row" }
        });
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Wrapper {
            mission_id: i64,
            body: mission::CreateIssueRequest,
        }
        let w: Wrapper = serde_json::from_value(raw).unwrap();
        assert_eq!(w.mission_id, 10);
        assert!(w.body.target_item.is_none());
        assert_eq!(w.body.description, "missing row");
    }
}
