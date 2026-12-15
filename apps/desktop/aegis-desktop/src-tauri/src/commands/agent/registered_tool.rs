//! Tauri command shims for `http::agent::registered_tool`.
//!
//! Every shim is triggered by the signed-in user through the registered
//! tool's page, so each one logs `Caller::User`.

use tracing::Instrument;

use crate::http::agent::registered_tool::{
    self, CreateRegisteredToolRequest, RegisteredToolViewResponse, UpdateRegisteredToolRequest,
};
use crate::http::client::TRACE_ID;
use crate::http::dto::ApiError;
use crate::state::{Caller, RequestContext, SharedAppState};

/// `GET /api/agent/registered-tools` — every registered tool the
/// application holds.
#[tauri::command]
pub async fn list_agent_registered_tools(
    app_state: tauri::State<'_, SharedAppState>,
) -> Result<Vec<RegisteredToolViewResponse>, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    list_agent_registered_tools_impl(app_state.inner(), &req_ctx).await
}

pub async fn list_agent_registered_tools_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
) -> Result<Vec<RegisteredToolViewResponse>, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "list_agent_registered_tools"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                registered_tool::list(app_state.http_client()).await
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

/// `GET /api/agent/registered-tools/{code}` — one registered tool.
#[tauri::command]
pub async fn get_agent_registered_tool(
    app_state: tauri::State<'_, SharedAppState>,
    code: String,
) -> Result<RegisteredToolViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    get_agent_registered_tool_impl(app_state.inner(), &req_ctx, code).await
}

pub async fn get_agent_registered_tool_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    code: String,
) -> Result<RegisteredToolViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "get_agent_registered_tool"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                registered_tool::get_by_code(app_state.http_client(), &code).await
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

/// `POST /api/agent/registered-tools` — record a registered tool.
#[tauri::command]
pub async fn create_agent_registered_tool(
    app_state: tauri::State<'_, SharedAppState>,
    body: CreateRegisteredToolRequest,
) -> Result<RegisteredToolViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    create_agent_registered_tool_impl(app_state.inner(), &req_ctx, body).await
}

pub async fn create_agent_registered_tool_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    body: CreateRegisteredToolRequest,
) -> Result<RegisteredToolViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "create_agent_registered_tool"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                registered_tool::create(app_state.http_client(), body).await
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

/// `PATCH /api/agent/registered-tools/{code}` — change a registered tool.
/// The code is not among the fields it may change, and the client app is
/// only among them when the caller asks for it.
#[tauri::command]
pub async fn update_agent_registered_tool(
    app_state: tauri::State<'_, SharedAppState>,
    code: String,
    body: UpdateRegisteredToolRequest,
) -> Result<RegisteredToolViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    update_agent_registered_tool_impl(app_state.inner(), &req_ctx, code, body).await
}

pub async fn update_agent_registered_tool_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    code: String,
    body: UpdateRegisteredToolRequest,
) -> Result<RegisteredToolViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "update_agent_registered_tool"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                registered_tool::update(app_state.http_client(), &code, body).await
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

/// `DELETE /api/agent/registered-tools/{code}` — remove a registered tool.
#[tauri::command]
pub async fn delete_agent_registered_tool(
    app_state: tauri::State<'_, SharedAppState>,
    code: String,
) -> Result<(), ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    delete_agent_registered_tool_impl(app_state.inner(), &req_ctx, code).await
}

pub async fn delete_agent_registered_tool_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    code: String,
) -> Result<(), ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "delete_agent_registered_tool"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                registered_tool::delete(app_state.http_client(), &code).await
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
    ///
    /// Tauri v2 derives them from the command's Rust parameter names:
    /// `tauri-macros` lower-camel-cases each parameter, and `tauri`'s
    /// resolver looks that key up in the payload with no whole-payload
    /// fallback. So a wrapper that sends the wrong key is rejected at
    /// runtime with "missing required key code", not at compile time.
    const EXPECTED_INVOKE_KEYS: &[(&str, &[&str])] = &[
        ("list_agent_registered_tools", &[]),
        ("get_agent_registered_tool", &["code"]),
        ("create_agent_registered_tool", &["body"]),
        ("update_agent_registered_tool", &["code", "body"]),
        ("delete_agent_registered_tool", &["code"]),
    ];

    /// This test extracts the parameter names from the command signatures
    /// in this very file and checks them against
    /// [`EXPECTED_INVOKE_KEYS`], so renaming a Rust parameter breaks here
    /// instead of at runtime.
    #[test]
    fn invoke_keys_match_the_documented_shape() {
        assert_invoke_keys(include_str!("registered_tool.rs"), EXPECTED_INVOKE_KEYS);
    }
}
