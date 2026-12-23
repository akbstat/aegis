//! Tauri command shims for `http::agent::agent_mission`.
//!
//! Every shim is triggered by the signed-in user through the agent
//! mission's page, so each one logs `Caller::User`.
//!
//! The agent mission's own endpoints and its attempts are two resources
//! on the server, and they are two groups of commands here as well.

use tracing::Instrument;
use uuid::Uuid;

use crate::http::agent::agent_mission::{
    self, AgentMissionAttemptViewResponse, AgentMissionKind, AgentMissionViewResponse,
    BatchCreateAgentMissionsRequest, CreateAgentMissionAttemptRequest, CreateAgentMissionRequest,
    UpdateAgentMissionSummaryRequest,
};
use crate::http::client::TRACE_ID;
use crate::http::dto::ApiError;
use crate::state::{Caller, RequestContext, SharedAppState};

/// The agent mission kind a command's payload names.
///
/// The kind is re-parsed via serde's JSON deserialize so the call sites
/// get validation errors back as `ApiError::Parse` instead of an opaque
/// Tauri decode error.
pub fn parse_agent_mission_kind(s: &str) -> Result<AgentMissionKind, ApiError> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).map_err(|e| ApiError::Parse {
        message: e.to_string(),
    })
}

/// `GET /api/agent/agent-missions/by-project/{project_code}` — the agent
/// missions of a project, optionally of one kind.
#[tauri::command]
pub async fn list_agent_missions_by_project(
    app_state: tauri::State<'_, SharedAppState>,
    project_code: String,
    kind: Option<String>,
) -> Result<Vec<AgentMissionViewResponse>, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    list_agent_missions_by_project_impl(app_state.inner(), &req_ctx, project_code, kind).await
}

pub async fn list_agent_missions_by_project_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    project_code: String,
    kind: Option<String>,
) -> Result<Vec<AgentMissionViewResponse>, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "list_agent_missions_by_project"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                let kind = match kind {
                    Some(k) => Some(parse_agent_mission_kind(&k)?),
                    None => None,
                };
                agent_mission::list_by_project(app_state.http_client(), &project_code, kind).await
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

/// `GET /api/agent/agent-missions/{id}` — one agent mission.
#[tauri::command]
pub async fn get_agent_mission(
    app_state: tauri::State<'_, SharedAppState>,
    id: Uuid,
) -> Result<AgentMissionViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    get_agent_mission_impl(app_state.inner(), &req_ctx, id).await
}

pub async fn get_agent_mission_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    id: Uuid,
) -> Result<AgentMissionViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "get_agent_mission"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                agent_mission::get_by_id(app_state.http_client(), id).await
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

/// `GET /api/agent/agent-missions/by-natural-key/{project_code}/{kind}/{mission_code}`
/// — one agent mission, named by the three that name it.
#[tauri::command]
pub async fn get_agent_mission_by_natural_key(
    app_state: tauri::State<'_, SharedAppState>,
    project_code: String,
    kind: String,
    mission_code: String,
) -> Result<AgentMissionViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    get_agent_mission_by_natural_key_impl(
        app_state.inner(),
        &req_ctx,
        project_code,
        kind,
        mission_code,
    )
    .await
}

pub async fn get_agent_mission_by_natural_key_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    project_code: String,
    kind: String,
    mission_code: String,
) -> Result<AgentMissionViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "get_agent_mission_by_natural_key"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                let kind = parse_agent_mission_kind(&kind)?;
                agent_mission::get_by_natural_key(
                    app_state.http_client(),
                    &project_code,
                    kind,
                    &mission_code,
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

/// `POST /api/agent/agent-missions` — record an agent mission.
#[tauri::command]
pub async fn create_agent_mission(
    app_state: tauri::State<'_, SharedAppState>,
    body: CreateAgentMissionRequest,
) -> Result<AgentMissionViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    create_agent_mission_impl(app_state.inner(), &req_ctx, body).await
}

pub async fn create_agent_mission_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    body: CreateAgentMissionRequest,
) -> Result<AgentMissionViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "create_agent_mission"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                agent_mission::create(app_state.http_client(), body).await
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

/// `POST /api/agent/agent-missions/batch` — create a batch of agent
/// missions: one project, one kind, and the codes that differ.
#[tauri::command]
pub async fn batch_create_agent_missions(
    app_state: tauri::State<'_, SharedAppState>,
    body: BatchCreateAgentMissionsRequest,
) -> Result<Vec<AgentMissionViewResponse>, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    batch_create_agent_missions_impl(app_state.inner(), &req_ctx, body).await
}

pub async fn batch_create_agent_missions_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    body: BatchCreateAgentMissionsRequest,
) -> Result<Vec<AgentMissionViewResponse>, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "batch_create_agent_missions"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                agent_mission::batch_create(app_state.http_client(), body).await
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

/// `PATCH /api/agent/agent-missions/{id}/summary` — write the agent's
/// account of what it did onto the agent mission.
#[tauri::command]
pub async fn update_agent_mission_summary(
    app_state: tauri::State<'_, SharedAppState>,
    id: Uuid,
    body: UpdateAgentMissionSummaryRequest,
) -> Result<AgentMissionViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    update_agent_mission_summary_impl(app_state.inner(), &req_ctx, id, body).await
}

pub async fn update_agent_mission_summary_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    id: Uuid,
    body: UpdateAgentMissionSummaryRequest,
) -> Result<AgentMissionViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "update_agent_mission_summary"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                agent_mission::update_summary(app_state.http_client(), id, body).await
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

/// `DELETE /api/agent/agent-missions/{id}` — withdraw the work.
#[tauri::command]
pub async fn delete_agent_mission(
    app_state: tauri::State<'_, SharedAppState>,
    id: Uuid,
) -> Result<(), ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    delete_agent_mission_impl(app_state.inner(), &req_ctx, id).await
}

pub async fn delete_agent_mission_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    id: Uuid,
) -> Result<(), ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "delete_agent_mission"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                agent_mission::delete(app_state.http_client(), id).await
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

/// `POST /api/agent/agent-missions/by-mission/{id}/attempts` — record an
/// attempt: the work that has been started.
#[tauri::command]
pub async fn create_agent_mission_attempt(
    app_state: tauri::State<'_, SharedAppState>,
    agent_mission_id: Uuid,
    body: CreateAgentMissionAttemptRequest,
) -> Result<AgentMissionAttemptViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    create_agent_mission_attempt_impl(app_state.inner(), &req_ctx, agent_mission_id, body).await
}

pub async fn create_agent_mission_attempt_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    agent_mission_id: Uuid,
    body: CreateAgentMissionAttemptRequest,
) -> Result<AgentMissionAttemptViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "create_agent_mission_attempt"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                agent_mission::create_attempt(app_state.http_client(), agent_mission_id, body).await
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

/// `GET /api/agent/agent-missions/by-mission/{id}/attempts` — the
/// attempts made on one agent mission.
#[tauri::command]
pub async fn list_agent_mission_attempts(
    app_state: tauri::State<'_, SharedAppState>,
    agent_mission_id: Uuid,
) -> Result<Vec<AgentMissionAttemptViewResponse>, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    list_agent_mission_attempts_impl(app_state.inner(), &req_ctx, agent_mission_id).await
}

pub async fn list_agent_mission_attempts_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    agent_mission_id: Uuid,
) -> Result<Vec<AgentMissionAttemptViewResponse>, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "list_agent_mission_attempts"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                agent_mission::list_attempts_by_mission(app_state.http_client(), agent_mission_id)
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

/// `GET /api/agent/agent-missions/attempts/{attempt_id}` — one attempt.
#[tauri::command]
pub async fn get_agent_mission_attempt(
    app_state: tauri::State<'_, SharedAppState>,
    attempt_id: Uuid,
) -> Result<AgentMissionAttemptViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    get_agent_mission_attempt_impl(app_state.inner(), &req_ctx, attempt_id).await
}

pub async fn get_agent_mission_attempt_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    attempt_id: Uuid,
) -> Result<AgentMissionAttemptViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "get_agent_mission_attempt"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                agent_mission::get_attempt_by_id(app_state.http_client(), attempt_id).await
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

/// `DELETE /api/agent/agent-missions/attempts/{attempt_id}` — remove an
/// attempt: a work that was started and abandoned leaves nothing behind.
#[tauri::command]
pub async fn delete_agent_mission_attempt(
    app_state: tauri::State<'_, SharedAppState>,
    attempt_id: Uuid,
) -> Result<(), ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    delete_agent_mission_attempt_impl(app_state.inner(), &req_ctx, attempt_id).await
}

pub async fn delete_agent_mission_attempt_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    attempt_id: Uuid,
) -> Result<(), ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "delete_agent_mission_attempt"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                agent_mission::delete_attempt(app_state.http_client(), attempt_id).await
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
    use super::*;
    use crate::commands::test_support::assert_invoke_keys;

    /// The invoke payload keys each command expects.
    ///
    /// Tauri v2 derives them from the command's Rust parameter names:
    /// `tauri-macros` lower-camel-cases each parameter, and `tauri`'s
    /// resolver looks that key up in the payload with no whole-payload
    /// fallback. So a wrapper that sends the wrong key is rejected at
    /// runtime with "missing required key id", not at compile time.
    const EXPECTED_INVOKE_KEYS: &[(&str, &[&str])] = &[
        ("list_agent_missions_by_project", &["projectCode", "kind"]),
        ("get_agent_mission", &["id"]),
        (
            "get_agent_mission_by_natural_key",
            &["projectCode", "kind", "missionCode"],
        ),
        ("create_agent_mission", &["body"]),
        ("batch_create_agent_missions", &["body"]),
        ("update_agent_mission_summary", &["id", "body"]),
        ("delete_agent_mission", &["id"]),
        ("create_agent_mission_attempt", &["agentMissionId", "body"]),
        ("list_agent_mission_attempts", &["agentMissionId"]),
        ("get_agent_mission_attempt", &["attemptId"]),
        ("delete_agent_mission_attempt", &["attemptId"]),
    ];

    /// This test extracts the parameter names from the command signatures
    /// in this very file and checks them against
    /// [`EXPECTED_INVOKE_KEYS`], so renaming a Rust parameter breaks here
    /// instead of at runtime.
    #[test]
    fn invoke_keys_match_the_documented_shape() {
        assert_invoke_keys(include_str!("agent_mission.rs"), EXPECTED_INVOKE_KEYS);
    }

    /// The kinds the agent mission knows, spelled the way the server
    /// spells them.
    #[test]
    fn the_agent_mission_kinds_are_parsed_from_their_wire_names() {
        use crate::http::agent::agent_mission::AgentMissionKind;

        assert_eq!(
            parse_agent_mission_kind("crf").unwrap(),
            AgentMissionKind::Crf
        );
        assert_eq!(
            parse_agent_mission_kind("sdtm_spec").unwrap(),
            AgentMissionKind::SdtmSpec
        );
        assert_eq!(
            parse_agent_mission_kind("sdtm_programming").unwrap(),
            AgentMissionKind::SdtmProgramming
        );
        assert_eq!(
            parse_agent_mission_kind("adam_spec").unwrap(),
            AgentMissionKind::AdamSpec
        );
        assert_eq!(
            parse_agent_mission_kind("adam_programming").unwrap(),
            AgentMissionKind::AdamProgramming
        );
        assert_eq!(
            parse_agent_mission_kind("tfl").unwrap(),
            AgentMissionKind::Tfl
        );
    }

    /// A kind the agent mission does not hold is a parse failure, not a
    /// silent default.
    #[test]
    fn an_unknown_kind_is_refused() {
        assert!(parse_agent_mission_kind("sdtm").is_err());
        assert!(parse_agent_mission_kind("adam").is_err());
    }
}
