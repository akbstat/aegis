//! Tauri command shims for the agent mission controller.
//!
//! The shims reach the agent module rather than the `http` layer: the
//! controller is the desktop's own, and the list of missions it answers
//! with is read from both the server and the controller. The command is
//! still a shim — it builds the request context and delegates.

use tracing::Instrument;

use crate::agent::mission::{self, AgentMissionController, AgentMissionView};
use crate::http::client::TRACE_ID;
use crate::http::dto::ApiError;
use crate::http::mission::MissionKind;
use crate::state::{Caller, RequestContext, SharedAppState};

/// The missions of a project and a kind, with the state of each.
///
/// The state is read from what the controller knows and from the notes
/// the missions carry, so the list tells the user which missions the
/// agent has worked on, which it is working on, and which it has yet to
/// reach.
#[tauri::command]
pub async fn list_agent_missions(
    app_state: tauri::State<'_, SharedAppState>,
    controller: tauri::State<'_, AgentMissionController>,
    project_code: String,
    mission_kind: String,
) -> Result<Vec<AgentMissionView>, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    list_agent_missions_impl(
        app_state.inner(),
        controller.inner(),
        &req_ctx,
        project_code,
        mission_kind,
    )
    .await
}

/// The list, without the command's shell around it.
pub async fn list_agent_missions_impl(
    app_state: &SharedAppState,
    controller: &AgentMissionController,
    req_ctx: &RequestContext,
    project_code: String,
    mission_kind: String,
) -> Result<Vec<AgentMissionView>, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "list_agent_missions"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                let kind: MissionKind = serde_json::from_value(serde_json::Value::String(
                    mission_kind,
                ))
                .map_err(|e| ApiError::Parse {
                    message: e.to_string(),
                })?;
                mission::list(app_state, controller, &project_code, kind).await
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

/// Start one mission: put it in the controller's queue.
///
/// The mission runs when the controller reaches it. The queue is first in,
/// first out, and the missions run one at a time by default.
#[tauri::command]
pub async fn start_agent_mission(
    app_state: tauri::State<'_, SharedAppState>,
    controller: tauri::State<'_, AgentMissionController>,
    mission_id: i64,
) -> Result<(), ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    start_agent_mission_impl(app_state.inner(), controller.inner(), &req_ctx, mission_id).await
}

/// The start, without the command's shell around it.
pub async fn start_agent_mission_impl(
    app_state: &SharedAppState,
    controller: &AgentMissionController,
    req_ctx: &RequestContext,
    mission_id: i64,
) -> Result<(), ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "start_agent_mission"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                mission::start(app_state, controller, mission_id).await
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

/// Start every mission of a project and a kind that has not been started.
///
/// The command answers with how many missions it started.
#[tauri::command]
pub async fn start_agent_missions(
    app_state: tauri::State<'_, SharedAppState>,
    controller: tauri::State<'_, AgentMissionController>,
    project_code: String,
    mission_kind: String,
) -> Result<usize, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    start_agent_missions_impl(
        app_state.inner(),
        controller.inner(),
        &req_ctx,
        project_code,
        mission_kind,
    )
    .await
}

/// The bulk start, without the command's shell around it.
pub async fn start_agent_missions_impl(
    app_state: &SharedAppState,
    controller: &AgentMissionController,
    req_ctx: &RequestContext,
    project_code: String,
    mission_kind: String,
) -> Result<usize, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "start_agent_missions"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                let kind: MissionKind = serde_json::from_value(serde_json::Value::String(
                    mission_kind,
                ))
                .map_err(|e| ApiError::Parse {
                    message: e.to_string(),
                })?;
                mission::start_unstarted(app_state, controller, &project_code, kind).await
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

/// Interrupt the mission that is running.
///
/// The mission is dropped: it leaves no note, and the next mission in the
/// queue starts. The command answers with whether there was anything to
/// interrupt.
#[tauri::command]
pub async fn interrupt_agent_mission(
    app_state: tauri::State<'_, SharedAppState>,
    controller: tauri::State<'_, AgentMissionController>,
    mission_id: i64,
) -> Result<bool, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    interrupt_agent_mission_impl(app_state.inner(), controller.inner(), &req_ctx, mission_id).await
}

/// The interrupt, without the command's shell around it.
pub async fn interrupt_agent_mission_impl(
    _app_state: &SharedAppState,
    controller: &AgentMissionController,
    req_ctx: &RequestContext,
    mission_id: i64,
) -> Result<bool, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "interrupt_agent_mission"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                Ok(controller.interrupt(mission_id))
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

/// Stop the run: the mission that is running is stopped, and the queue is
/// emptied.
///
/// This is not a pause: what was waiting is dropped, so nothing else
/// starts behind the user's back.
#[tauri::command]
pub async fn stop_agent_missions(
    app_state: tauri::State<'_, SharedAppState>,
    controller: tauri::State<'_, AgentMissionController>,
) -> Result<(), ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    stop_agent_missions_impl(app_state.inner(), controller.inner(), &req_ctx).await
}

/// The stop, without the command's shell around it.
pub async fn stop_agent_missions_impl(
    _app_state: &SharedAppState,
    controller: &AgentMissionController,
    req_ctx: &RequestContext,
) -> Result<(), ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "stop_agent_missions"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                controller.stop();
                Ok(())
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
    use crate::commands::test_support::assert_invoke_keys;

    /// The invoke payload keys each command expects.
    const EXPECTED_INVOKE_KEYS: &[(&str, &[&str])] = &[
        ("list_agent_missions", &["projectCode", "missionKind"]),
        ("start_agent_mission", &["missionId"]),
        ("start_agent_missions", &["projectCode", "missionKind"]),
        ("interrupt_agent_mission", &["missionId"]),
        ("stop_agent_missions", &[]),
    ];

    /// This test extracts the parameter names from the command signatures
    /// in this very file and checks them against
    /// [`EXPECTED_INVOKE_KEYS`], so renaming a Rust parameter breaks here
    /// instead of at runtime.
    #[test]
    fn invoke_keys_match_the_documented_shape() {
        assert_invoke_keys(include_str!("mission.rs"), EXPECTED_INVOKE_KEYS);
    }
}
