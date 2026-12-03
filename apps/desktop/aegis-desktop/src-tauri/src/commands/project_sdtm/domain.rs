//! Tauri command shims for `http::project_sdtm::domain`.

use tracing::Instrument;

use crate::http::client::TRACE_ID;
use crate::http::dto::ApiError;
use crate::http::project_sdtm::domain::{
    self, CreateProjectSdtmDomainRequest, ProjectSdtmDomainListResponse,
    ProjectSdtmDomainViewResponse,
};
use crate::state::{Caller, RequestContext, SharedAppState};

/// `GET /api/sdtm-project/versions/{version_id}/domains` — list the
/// domains of one version.
#[tauri::command]
pub async fn list_project_sdtm_domains_by_version(
    app_state: tauri::State<'_, SharedAppState>,
    version_id: i64,
) -> Result<ProjectSdtmDomainListResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    list_project_sdtm_domains_by_version_impl(app_state.inner(), &req_ctx, version_id).await
}

pub async fn list_project_sdtm_domains_by_version_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    version_id: i64,
) -> Result<ProjectSdtmDomainListResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "list_project_sdtm_domains_by_version"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                domain::list_by_version(&app_state.http_client(), version_id).await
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

/// `POST /api/sdtm-project/domains` — create a domain inside a version.
///
/// The whole server request shape arrives as one `input` payload, so
/// the frontend sends `{ input: { … } }` rather than flattening it.
#[tauri::command]
pub async fn create_project_sdtm_domain(
    app_state: tauri::State<'_, SharedAppState>,
    input: CreateProjectSdtmDomainRequest,
) -> Result<ProjectSdtmDomainViewResponse, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    create_project_sdtm_domain_impl(app_state.inner(), &req_ctx, input).await
}

pub async fn create_project_sdtm_domain_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    input: CreateProjectSdtmDomainRequest,
) -> Result<ProjectSdtmDomainViewResponse, ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "create_project_sdtm_domain"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                domain::create(&app_state.http_client(), input).await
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

/// `DELETE /api/sdtm-project/domains/{id}` — hard delete a domain.
#[tauri::command]
pub async fn delete_project_sdtm_domain(
    app_state: tauri::State<'_, SharedAppState>,
    id: i64,
) -> Result<(), ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    delete_project_sdtm_domain_impl(app_state.inner(), &req_ctx, id).await
}

pub async fn delete_project_sdtm_domain_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    id: i64,
) -> Result<(), ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "delete_project_sdtm_domain"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                domain::delete(&app_state.http_client(), id).await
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
    /// runtime with "missing required key input", not at compile time.
    const EXPECTED_INVOKE_KEYS: &[(&str, &[&str])] = &[
        ("list_project_sdtm_domains_by_version", &["versionId"]),
        ("create_project_sdtm_domain", &["input"]),
        ("delete_project_sdtm_domain", &["id"]),
    ];

    /// This test extracts the parameter names from the command signatures
    /// in this very file and checks them against
    /// [`EXPECTED_INVOKE_KEYS`], so renaming a Rust parameter breaks here
    /// instead of at runtime.
    #[test]
    fn invoke_keys_match_the_documented_shape() {
        assert_invoke_keys(include_str!("domain.rs"), EXPECTED_INVOKE_KEYS);
    }
}
