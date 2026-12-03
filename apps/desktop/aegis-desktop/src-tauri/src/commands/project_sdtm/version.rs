//! Tauri command shims for `http::project_sdtm::version`.

use tracing::Instrument;

use crate::http::client::TRACE_ID;
use crate::http::dto::ApiError;
use crate::http::project_sdtm::version::{
    self, ProjectSdtmVersionListResponse, ProjectSdtmVersionViewResponse,
};
use crate::state::{Caller, RequestContext, SharedAppState};

/// `GET /api/sdtm-project/versions?projectCode=…` — list a project's
/// SDTM versions.
#[tauri::command]
pub async fn list_project_sdtm_versions(
    app_state: tauri::State<'_, SharedAppState>,
    project_code: String,
) -> Result<ProjectSdtmVersionListResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    list_project_sdtm_versions_impl(app_state.inner(), &req_ctx, project_code).await
}

pub async fn list_project_sdtm_versions_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    project_code: String,
) -> Result<ProjectSdtmVersionListResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "list_project_sdtm_versions"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                version::list_by_project(&app_state.http_client(), &project_code).await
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

/// `POST /api/sdtm-project/versions` — create a version for a project.
#[tauri::command]
pub async fn create_project_sdtm_version(
    app_state: tauri::State<'_, SharedAppState>,
    project_code: String,
    version_name: String,
) -> Result<ProjectSdtmVersionViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    create_project_sdtm_version_impl(app_state.inner(), &req_ctx, project_code, version_name).await
}

pub async fn create_project_sdtm_version_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    project_code: String,
    version_name: String,
) -> Result<ProjectSdtmVersionViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "create_project_sdtm_version"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                version::create(&app_state.http_client(), &project_code, &version_name).await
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
    /// runtime with "missing required key projectCode", not at compile
    /// time.
    const EXPECTED_INVOKE_KEYS: &[(&str, &[&str])] = &[
        ("list_project_sdtm_versions", &["projectCode"]),
        (
            "create_project_sdtm_version",
            &["projectCode", "versionName"],
        ),
    ];

    /// This test extracts the parameter names from the command signatures
    /// in this very file and checks them against
    /// [`EXPECTED_INVOKE_KEYS`], so renaming a Rust parameter breaks here
    /// instead of at runtime.
    #[test]
    fn invoke_keys_match_the_documented_shape() {
        assert_invoke_keys(include_str!("version.rs"), EXPECTED_INVOKE_KEYS);
    }
}
