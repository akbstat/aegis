//! HTTP handlers for the agent namespace.
//!
//! Each handler is a thin adapter that:
//! 1. Derives the actor from the JWT claims — the caller is never
//!    named in the URL or the body.
//! 2. Translates the wire DTO (from `dto`) into an apis DTO.
//! 3. Calls the corresponding service on `AppState`.
//! 4. Translates the apis response back into a wire DTO.
//!
//! The credential permission policy — admin or root may write, any
//! authenticated caller may read the active one — lives in the
//! `agent` crate's usecase, not here. The transport only identifies
//! the caller.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use crate::state::AppState;
use crate::transport::http::auth::middleware::AuthClaims;
use crate::transport::http::dto;
use crate::transport::http::error::ApiError;

/// Derive the actor from the JWT claims.
///
/// The user's code is the subject of the token; the role is the one
/// the token carries. Neither ever comes from the request.
fn to_actor(claims: &AuthClaims) -> apis::agent::Actor {
    apis::agent::Actor {
        user_code: claims.0.code.clone(),
        role: claims.0.role,
    }
}

// ---- conversations --------------------------------------------------------

/// `GET /api/agent/conversations` — the caller's conversations.
#[utoipa::path(
    get, path = "/conversations", tag = "agent",
    operation_id = "agent_list_conversations",
    responses(
        (status = 200, description = "Conversations list", body = dto::ConversationListResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn list_conversations(
    State(state): State<AppState>,
    claims: AuthClaims,
) -> Result<Json<dto::ConversationListResponse>, ApiError> {
    let list = state
        .agent_conversations
        .list_conversations(&to_actor(&claims))
        .await?;
    Ok(Json(list.into()))
}

/// `POST /api/agent/conversations` — create a conversation.
#[utoipa::path(
    post, path = "/conversations", tag = "agent",
    operation_id = "agent_create_conversation",
    request_body = dto::CreateConversationRequest,
    responses(
        (status = 201, description = "Conversation created", body = dto::ConversationViewResponse),
        (status = 400, description = "Validation failed", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn create_conversation(
    State(state): State<AppState>,
    claims: AuthClaims,
    Json(req): Json<dto::CreateConversationRequest>,
) -> Result<(StatusCode, Json<dto::ConversationViewResponse>), ApiError> {
    let view = state
        .agent_conversations
        .create_conversation(
            &to_actor(&claims),
            apis::agent::CreateConversationRequest {
                system_prompt: req.system_prompt,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}

/// `GET /api/agent/conversations/{id}` — read a conversation.
#[utoipa::path(
    get, path = "/conversations/{id}", tag = "agent",
    operation_id = "agent_get_conversation",
    params(("id" = Uuid, Path, description = "Conversation id")),
    responses(
        (status = 200, description = "Conversation found", body = dto::ConversationViewResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Conversation not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn get_conversation(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
) -> Result<Json<dto::ConversationViewResponse>, ApiError> {
    let view = state
        .agent_conversations
        .get_conversation(&to_actor(&claims), id)
        .await?;
    Ok(Json(view.into()))
}

/// `DELETE /api/agent/conversations/{id}` — delete a conversation.
#[utoipa::path(
    delete, path = "/conversations/{id}", tag = "agent",
    operation_id = "agent_delete_conversation",
    params(("id" = Uuid, Path, description = "Conversation id")),
    responses(
        (status = 204, description = "Conversation deleted"),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Conversation not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn delete_conversation(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
) -> Result<StatusCode, ApiError> {
    state
        .agent_conversations
        .delete_conversation(&to_actor(&claims), id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/agent/conversations/{id}/messages` — send a user message.
#[utoipa::path(
    post, path = "/conversations/{id}/messages", tag = "agent",
    operation_id = "agent_send_message",
    params(("id" = Uuid, Path, description = "Conversation id")),
    request_body = dto::SendMessageRequest,
    responses(
        (status = 201, description = "Message recorded", body = dto::TurnViewResponse),
        (status = 400, description = "Validation failed", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Conversation not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn send_message(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
    Json(req): Json<dto::SendMessageRequest>,
) -> Result<(StatusCode, Json<dto::TurnViewResponse>), ApiError> {
    let view = state
        .agent_conversations
        .send_message(
            &to_actor(&claims),
            id,
            apis::agent::SendMessageRequest {
                turn_id: req.turn_id,
                text: req.text,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}

/// `POST /api/agent/conversations/{id}/replies` — record the agent's reply.
#[utoipa::path(
    post, path = "/conversations/{id}/replies", tag = "agent",
    operation_id = "agent_record_reply",
    params(("id" = Uuid, Path, description = "Conversation id")),
    request_body = dto::RecordReplyRequest,
    responses(
        (status = 201, description = "Reply recorded", body = dto::TurnViewResponse),
        (status = 400, description = "Validation failed", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Conversation not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn record_reply(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
    Json(req): Json<dto::RecordReplyRequest>,
) -> Result<(StatusCode, Json<dto::TurnViewResponse>), ApiError> {
    let view = state
        .agent_conversations
        .record_reply(
            &to_actor(&claims),
            id,
            apis::agent::RecordReplyRequest {
                turn_id: req.turn_id,
                parent_turn_id: req.parent_turn_id,
                parts: req
                    .parts
                    .into_iter()
                    .map(|part| apis::agent::PartData {
                        kind: part.kind.into(),
                        text: part.text,
                        data: part.data,
                    })
                    .collect(),
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}

/// `POST /api/agent/conversations/{id}/forks` — fork a user turn.
#[utoipa::path(
    post, path = "/conversations/{id}/forks", tag = "agent",
    operation_id = "agent_fork",
    params(("id" = Uuid, Path, description = "Conversation id")),
    request_body = dto::ForkRequest,
    responses(
        (status = 201, description = "Fork created", body = dto::TurnViewResponse),
        (status = 400, description = "Validation failed (incl. a fork of the first message)", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Conversation not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn fork(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
    Json(req): Json<dto::ForkRequest>,
) -> Result<(StatusCode, Json<dto::TurnViewResponse>), ApiError> {
    let view = state
        .agent_conversations
        .fork(
            &to_actor(&claims),
            id,
            apis::agent::ForkRequest {
                turn_id: req.turn_id,
                from_turn_id: req.from_turn_id,
                text: req.text,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}

/// `POST /api/agent/conversations/{id}/branch` — switch to another branch.
#[utoipa::path(
    post, path = "/conversations/{id}/branch", tag = "agent",
    operation_id = "agent_switch_branch",
    params(("id" = Uuid, Path, description = "Conversation id")),
    request_body = dto::SwitchBranchRequest,
    responses(
        (status = 204, description = "Branch switched"),
        (status = 400, description = "Validation failed", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Conversation not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn switch_branch(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
    Json(req): Json<dto::SwitchBranchRequest>,
) -> Result<StatusCode, ApiError> {
    state
        .agent_conversations
        .switch_branch(
            &to_actor(&claims),
            id,
            apis::agent::SwitchBranchRequest {
                leaf_turn_id: req.leaf_turn_id,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/agent/conversations/{id}/system-prompt` — change the system prompt.
#[utoipa::path(
    put, path = "/conversations/{id}/system-prompt", tag = "agent",
    operation_id = "agent_set_system_prompt",
    params(("id" = Uuid, Path, description = "Conversation id")),
    request_body = dto::SetSystemPromptRequest,
    responses(
        (status = 204, description = "Prompt updated"),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Conversation not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn set_system_prompt(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
    Json(req): Json<dto::SetSystemPromptRequest>,
) -> Result<StatusCode, ApiError> {
    state
        .agent_conversations
        .set_system_prompt(
            &to_actor(&claims),
            id,
            apis::agent::SetSystemPromptRequest {
                system_prompt: req.system_prompt,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/agent/conversations/{id}/summaries` — store a summary.
#[utoipa::path(
    post, path = "/conversations/{id}/summaries", tag = "agent",
    operation_id = "agent_create_summary",
    params(("id" = Uuid, Path, description = "Conversation id")),
    request_body = dto::CreateSummaryRequest,
    responses(
        (status = 201, description = "Summary stored", body = dto::SummaryViewResponse),
        (status = 400, description = "Validation failed", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Conversation not found", body = crate::transport::http::error::ErrorBody),
        (status = 409, description = "A summary already covers this point", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn create_summary(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
    Json(req): Json<dto::CreateSummaryRequest>,
) -> Result<(StatusCode, Json<dto::SummaryViewResponse>), ApiError> {
    let view = state
        .agent_conversations
        .create_summary(
            &to_actor(&claims),
            id,
            apis::agent::CreateSummaryRequest {
                upto_turn_id: req.upto_turn_id,
                text: req.text,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}

// ---- credentials ----------------------------------------------------------

/// `GET /api/agent/credentials` — every credential the application holds.
///
/// Admin or root only. The API key is not disclosed here.
#[utoipa::path(
    get, path = "/credentials", tag = "agent",
    operation_id = "agent_list_credentials",
    responses(
        (status = 200, description = "Credentials list", body = dto::CredentialListResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn list_credentials(
    State(state): State<AppState>,
    claims: AuthClaims,
) -> Result<Json<dto::CredentialListResponse>, ApiError> {
    let list = state
        .agent_credentials
        .list_credentials(&to_actor(&claims))
        .await?;
    Ok(Json(list.into()))
}

/// `GET /api/agent/credentials/active` — the credential in use.
///
/// Any authenticated caller may fetch it: the desktop app needs the
/// API key to call the model.
#[utoipa::path(
    get, path = "/credentials/active", tag = "agent",
    operation_id = "agent_get_active_credential",
    responses(
        (status = 200, description = "Active credential", body = dto::CredentialViewResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "No active credential", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn get_active_credential(
    State(state): State<AppState>,
    claims: AuthClaims,
) -> Result<Json<dto::CredentialViewResponse>, ApiError> {
    let view = state
        .agent_credentials
        .get_active_credential(&to_actor(&claims))
        .await?;
    Ok(Json(view.into()))
}

/// `GET /api/agent/credentials/{id}` — one credential.
#[utoipa::path(
    get, path = "/credentials/{id}", tag = "agent",
    operation_id = "agent_get_credential",
    params(("id" = Uuid, Path, description = "Credential id")),
    responses(
        (status = 200, description = "Credential found", body = dto::CredentialViewResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Credential not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn get_credential(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
) -> Result<Json<dto::CredentialViewResponse>, ApiError> {
    let view = state
        .agent_credentials
        .get_credential(&to_actor(&claims), id)
        .await?;
    Ok(Json(view.into()))
}

/// `POST /api/agent/credentials` — add a credential.
#[utoipa::path(
    post, path = "/credentials", tag = "agent",
    operation_id = "agent_create_credential",
    request_body = dto::CreateCredentialRequest,
    responses(
        (status = 201, description = "Credential created", body = dto::CredentialViewResponse),
        (status = 400, description = "Validation failed", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 409, description = "Credential name already exists", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn create_credential(
    State(state): State<AppState>,
    claims: AuthClaims,
    Json(req): Json<dto::CreateCredentialRequest>,
) -> Result<(StatusCode, Json<dto::CredentialViewResponse>), ApiError> {
    let view = state
        .agent_credentials
        .create_credential(
            &to_actor(&claims),
            apis::agent::CreateCredentialRequest {
                name: req.name,
                base_url: req.base_url,
                api_key: req.api_key,
                model_id: req.model_id,
                context_window: req.context_window,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}

/// `PATCH /api/agent/credentials/{id}` — edit a credential.
#[utoipa::path(
    patch, path = "/credentials/{id}", tag = "agent",
    operation_id = "agent_update_credential",
    params(("id" = Uuid, Path, description = "Credential id")),
    request_body = dto::UpdateCredentialRequest,
    responses(
        (status = 200, description = "Credential updated", body = dto::CredentialViewResponse),
        (status = 400, description = "Validation failed", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Credential not found", body = crate::transport::http::error::ErrorBody),
        (status = 409, description = "Credential name already exists", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn update_credential(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
    Json(req): Json<dto::UpdateCredentialRequest>,
) -> Result<Json<dto::CredentialViewResponse>, ApiError> {
    let view = state
        .agent_credentials
        .update_credential(
            &to_actor(&claims),
            id,
            apis::agent::UpdateCredentialRequest {
                name: req.name,
                base_url: req.base_url,
                api_key: req.api_key,
                model_id: req.model_id,
                context_window: req.context_window,
            },
        )
        .await?;
    Ok(Json(view.into()))
}

/// `DELETE /api/agent/credentials/{id}` — remove a credential.
#[utoipa::path(
    delete, path = "/credentials/{id}", tag = "agent",
    operation_id = "agent_delete_credential",
    params(("id" = Uuid, Path, description = "Credential id")),
    responses(
        (status = 204, description = "Credential removed"),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Credential not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn delete_credential(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
) -> Result<StatusCode, ApiError> {
    state
        .agent_credentials
        .delete_credential(&to_actor(&claims), id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/agent/credentials/{id}/activate` — make a credential the one in use.
#[utoipa::path(
    post, path = "/credentials/{id}/activate", tag = "agent",
    operation_id = "agent_activate_credential",
    params(("id" = Uuid, Path, description = "Credential id")),
    responses(
        (status = 200, description = "Credential activated", body = dto::CredentialViewResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Credential not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn activate_credential(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
) -> Result<Json<dto::CredentialViewResponse>, ApiError> {
    let view = state
        .agent_credentials
        .activate_credential(&to_actor(&claims), id)
        .await?;
    Ok(Json(view.into()))
}

/// `POST /api/agent/credentials/{id}/deactivate` — stop using a credential.
#[utoipa::path(
    post, path = "/credentials/{id}/deactivate", tag = "agent",
    operation_id = "agent_deactivate_credential",
    params(("id" = Uuid, Path, description = "Credential id")),
    responses(
        (status = 200, description = "Credential deactivated", body = dto::CredentialViewResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Credential not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn deactivate_credential(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(dto::PathUuid { id }): Path<dto::PathUuid>,
) -> Result<Json<dto::CredentialViewResponse>, ApiError> {
    let view = state
        .agent_credentials
        .deactivate_credential(&to_actor(&claims), id)
        .await?;
    Ok(Json(view.into()))
}

// ---- custom agents --------------------------------------------------------

/// `GET /api/agent/custom-agents` — every custom agent the
/// application holds.
///
/// Any authenticated caller may read one: a configuration nobody can
/// read is a configuration nobody can use.
#[utoipa::path(
    get, path = "/custom-agents", tag = "agent",
    operation_id = "agent_list_custom_agents",
    responses(
        (status = 200, description = "Custom agents list", body = dto::CustomAgentListResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn list_custom_agents(
    State(state): State<AppState>,
    claims: AuthClaims,
) -> Result<Json<dto::CustomAgentListResponse>, ApiError> {
    let list = state
        .agent_custom_agents
        .list_custom_agents(&to_actor(&claims))
        .await?;
    Ok(Json(list.into()))
}

/// `GET /api/agent/custom-agents/{code}` — one custom agent.
#[utoipa::path(
    get, path = "/custom-agents/{code}", tag = "agent",
    operation_id = "agent_get_custom_agent",
    params(("code" = String, Path, description = "Custom agent code")),
    responses(
        (status = 200, description = "Custom agent found", body = dto::CustomAgentViewResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Custom agent not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn get_custom_agent(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(code): Path<String>,
) -> Result<Json<dto::CustomAgentViewResponse>, ApiError> {
    let view = state
        .agent_custom_agents
        .get_custom_agent(&to_actor(&claims), &code)
        .await?;
    Ok(Json(view.into()))
}

/// `POST /api/agent/custom-agents` — add a custom agent.
///
/// Admin or root only. The role is decided by the crate, not by this
/// handler: the handler passes the actor through and the usecase
/// refuses.
#[utoipa::path(
    post, path = "/custom-agents", tag = "agent",
    operation_id = "agent_create_custom_agent",
    request_body = dto::CreateCustomAgentRequest,
    responses(
        (status = 201, description = "Custom agent created", body = dto::CustomAgentViewResponse),
        (status = 400, description = "Validation failed", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 409, description = "Custom agent code already exists", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn create_custom_agent(
    State(state): State<AppState>,
    claims: AuthClaims,
    Json(req): Json<dto::CreateCustomAgentRequest>,
) -> Result<(StatusCode, Json<dto::CustomAgentViewResponse>), ApiError> {
    let view = state
        .agent_custom_agents
        .create_custom_agent(
            &to_actor(&claims),
            apis::agent::CreateCustomAgentRequest {
                code: req.code,
                description: req.description,
                preamble: req.preamble,
                tools: req.tools,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}

/// `PATCH /api/agent/custom-agents/{code}` — edit a custom agent.
///
/// Admin or root only, as the create is: the role is decided by the
/// crate.
#[utoipa::path(
    patch, path = "/custom-agents/{code}", tag = "agent",
    operation_id = "agent_update_custom_agent",
    params(("code" = String, Path, description = "Custom agent code")),
    request_body = dto::UpdateCustomAgentRequest,
    responses(
        (status = 200, description = "Custom agent updated", body = dto::CustomAgentViewResponse),
        (status = 400, description = "Validation failed", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Custom agent not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn update_custom_agent(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(code): Path<String>,
    Json(req): Json<dto::UpdateCustomAgentRequest>,
) -> Result<Json<dto::CustomAgentViewResponse>, ApiError> {
    let view = state
        .agent_custom_agents
        .update_custom_agent(
            &to_actor(&claims),
            &code,
            apis::agent::UpdateCustomAgentRequest {
                description: req.description,
                preamble: req.preamble,
                tools: req.tools,
            },
        )
        .await?;
    Ok(Json(view.into()))
}

/// `DELETE /api/agent/custom-agents/{code}` — remove a custom agent.
///
/// Admin or root only, as the create is: the role is decided by the
/// crate.
#[utoipa::path(
    delete, path = "/custom-agents/{code}", tag = "agent",
    operation_id = "agent_delete_custom_agent",
    params(("code" = String, Path, description = "Custom agent code")),
    responses(
        (status = 204, description = "Custom agent removed"),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Custom agent not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn delete_custom_agent(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(code): Path<String>,
) -> Result<StatusCode, ApiError> {
    state
        .agent_custom_agents
        .delete_custom_agent(&to_actor(&claims), &code)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---- registered tools ------------------------------------------------------

/// `POST /api/agent/registered-tools` — register a tool.
///
/// Admin or root only. The role is decided by the crate, not by this
/// handler: the handler passes the actor through and the usecase
/// refuses.
#[utoipa::path(
    post, path = "/registered-tools", tag = "agent",
    operation_id = "agent_create_registered_tool",
    request_body = dto::CreateRegisteredToolRequest,
    responses(
        (status = 201, description = "Registered tool created", body = dto::RegisteredToolViewResponse),
        (status = 400, description = "Validation failed", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 409, description = "Registered tool code already exists", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn create_registered_tool(
    State(state): State<AppState>,
    claims: AuthClaims,
    Json(req): Json<dto::CreateRegisteredToolRequest>,
) -> Result<(StatusCode, Json<dto::RegisteredToolViewResponse>), ApiError> {
    let view = state
        .agent_registered_tools
        .create_registered_tool(
            &to_actor(&claims),
            apis::agent::CreateRegisteredToolRequest {
                code: req.code,
                description: req.description,
                client: req.client,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}

/// `GET /api/agent/registered-tools` — every registered tool.
///
/// Any authenticated caller may read the register: a catalogue of the
/// application's tools nobody can read is one nobody can use.
#[utoipa::path(
    get, path = "/registered-tools", tag = "agent",
    operation_id = "agent_list_registered_tools",
    responses(
        (status = 200, description = "Registered tools list", body = dto::RegisteredToolListResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn list_registered_tools(
    State(state): State<AppState>,
    claims: AuthClaims,
) -> Result<Json<dto::RegisteredToolListResponse>, ApiError> {
    let list = state
        .agent_registered_tools
        .list_registered_tools(&to_actor(&claims))
        .await?;
    Ok(Json(list.into()))
}

/// `GET /api/agent/registered-tools/{code}` — one registered tool.
#[utoipa::path(
    get, path = "/registered-tools/{code}", tag = "agent",
    operation_id = "agent_get_registered_tool",
    params(("code" = String, Path, description = "Registered tool code")),
    responses(
        (status = 200, description = "Registered tool found", body = dto::RegisteredToolViewResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Registered tool not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn get_registered_tool(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(code): Path<String>,
) -> Result<Json<dto::RegisteredToolViewResponse>, ApiError> {
    let view = state
        .agent_registered_tools
        .get_registered_tool(&to_actor(&claims), &code)
        .await?;
    Ok(Json(view.into()))
}

/// `PATCH /api/agent/registered-tools/{code}` — edit a registered tool.
///
/// Admin or root only, as the create is: the role is decided by the
/// crate.
#[utoipa::path(
    patch, path = "/registered-tools/{code}", tag = "agent",
    operation_id = "agent_update_registered_tool",
    params(("code" = String, Path, description = "Registered tool code")),
    request_body = dto::UpdateRegisteredToolRequest,
    responses(
        (status = 200, description = "Registered tool updated", body = dto::RegisteredToolViewResponse),
        (status = 400, description = "Validation failed", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Registered tool not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn update_registered_tool(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(code): Path<String>,
    Json(req): Json<dto::UpdateRegisteredToolRequest>,
) -> Result<Json<dto::RegisteredToolViewResponse>, ApiError> {
    let view = state
        .agent_registered_tools
        .update_registered_tool(
            &to_actor(&claims),
            &code,
            apis::agent::UpdateRegisteredToolRequest {
                description: req.description,
                client: req.client,
            },
        )
        .await?;
    Ok(Json(view.into()))
}

/// `DELETE /api/agent/registered-tools/{code}` — remove a registered tool.
///
/// Admin or root only, as the create is: the role is decided by the
/// crate.
#[utoipa::path(
    delete, path = "/registered-tools/{code}", tag = "agent",
    operation_id = "agent_delete_registered_tool",
    params(("code" = String, Path, description = "Registered tool code")),
    responses(
        (status = 204, description = "Registered tool removed"),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "Admin or root required", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Registered tool not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn delete_registered_tool(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(code): Path<String>,
) -> Result<StatusCode, ApiError> {
    state
        .agent_registered_tools
        .delete_registered_tool(&to_actor(&claims), &code)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    //! Handler tests for the agent namespace.
    //!
    //! These exercise the transport boundary: that the routes are
    //! mounted, that they require a bearer token, and that the actor
    //! the service receives comes from the token rather than from the
    //! request. The rules themselves are tested in the `agent` crate.

    use async_trait::async_trait;
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode as AxStatus};
    use std::sync::{Arc, Mutex};
    use tower::ServiceExt;

    use crate::state::AppState;
    use crate::state::test_support::{
        NullCrfService, NullDomainModelService, NullMissionService, NullTerminologyService,
        NullUserService,
    };

    use apis::auth::{
        AuthApiError, AuthClaims as ApisAuthClaims, AuthService, CreateUserCredentialRequest,
        LoginWithDomainUserInfoRequest, LoginWithPasswordRequest, LogoutRequest, LogoutResponse,
        RefreshRequest, RefreshResponse, RegisterUserRequest, RegisterUserResponse,
        RemoveUserCredentialResponse, TokenPair, UpdateUserCredentialRequest, UserCredentialView,
        VerifyRequest,
    };
    use apis::user::UserService as ApiUserService;

    /// An auth service whose `verify` accepts any non-empty token and
    /// answers with the given role.
    #[derive(Clone)]
    pub struct MockAuth {
        role: apis::user::Role,
    }

    #[async_trait]
    impl AuthService for MockAuth {
        async fn login_with_password(
            &self,
            _req: LoginWithPasswordRequest,
        ) -> Result<TokenPair, AuthApiError> {
            unimplemented!()
        }
        async fn login_with_domain_user_info(
            &self,
            _req: LoginWithDomainUserInfoRequest,
        ) -> Result<TokenPair, AuthApiError> {
            unimplemented!()
        }
        async fn verify(&self, _req: VerifyRequest) -> Result<ApisAuthClaims, AuthApiError> {
            Ok(ApisAuthClaims {
                code: "u1".into(),
                role: self.role,
                token_version: 0,
            })
        }
        async fn refresh(&self, _req: RefreshRequest) -> Result<RefreshResponse, AuthApiError> {
            unimplemented!()
        }
        async fn find_user_credential_by_code(
            &self,
            _code: &str,
        ) -> Result<UserCredentialView, AuthApiError> {
            unimplemented!()
        }
        async fn create_user_credential(
            &self,
            _req: CreateUserCredentialRequest,
        ) -> Result<UserCredentialView, AuthApiError> {
            unimplemented!()
        }
        async fn update_user_credential(
            &self,
            _req: UpdateUserCredentialRequest,
        ) -> Result<UserCredentialView, AuthApiError> {
            unimplemented!()
        }
        async fn remove_user_credential(
            &self,
            _code: &str,
        ) -> Result<RemoveUserCredentialResponse, AuthApiError> {
            unimplemented!()
        }
        async fn logout(&self, _req: LogoutRequest) -> Result<LogoutResponse, AuthApiError> {
            unimplemented!()
        }
        async fn register_user(
            &self,
            _req: RegisterUserRequest,
        ) -> Result<RegisterUserResponse, AuthApiError> {
            unimplemented!()
        }
    }

    /// A conversation service that records the actor it was called
    /// with, and answers with an empty conversation.
    #[derive(Clone, Default)]
    pub struct MockConversationService {
        /// The actor of the most recent call.
        pub last_actor: Arc<Mutex<Option<apis::agent::Actor>>>,
    }

    fn empty_conversation() -> apis::agent::ConversationView {
        apis::agent::ConversationView {
            id: uuid::Uuid::new_v4(),
            owner_code: "u1".into(),
            title: "New conversation".into(),
            current_leaf_turn_id: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            turns: Vec::new(),
            active_path: Vec::new(),
            summaries: Vec::new(),
        }
    }

    fn empty_turn() -> apis::agent::TurnView {
        apis::agent::TurnView {
            id: uuid::Uuid::new_v4(),
            parent_turn_id: None,
            role: apis::agent::TurnRole::User,
            created_at: chrono::Utc::now(),
            parts: Vec::new(),
        }
    }

    #[async_trait]
    impl apis::agent::ConversationService for MockConversationService {
        async fn list_conversations(
            &self,
            actor: &apis::agent::Actor,
        ) -> Result<apis::agent::ConversationList, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            Ok(apis::agent::ConversationList {
                conversations: Vec::new(),
            })
        }
        async fn create_conversation(
            &self,
            actor: &apis::agent::Actor,
            _req: apis::agent::CreateConversationRequest,
        ) -> Result<apis::agent::ConversationView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            Ok(empty_conversation())
        }
        async fn get_conversation(
            &self,
            actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
        ) -> Result<apis::agent::ConversationView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            Ok(empty_conversation())
        }
        async fn delete_conversation(
            &self,
            actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
        ) -> Result<(), apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            Ok(())
        }
        async fn send_message(
            &self,
            actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::SendMessageRequest,
        ) -> Result<apis::agent::TurnView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            Ok(empty_turn())
        }
        async fn record_reply(
            &self,
            actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::RecordReplyRequest,
        ) -> Result<apis::agent::TurnView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            Ok(empty_turn())
        }
        async fn fork(
            &self,
            actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::ForkRequest,
        ) -> Result<apis::agent::TurnView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            Ok(empty_turn())
        }
        async fn switch_branch(
            &self,
            actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::SwitchBranchRequest,
        ) -> Result<(), apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            Ok(())
        }
        async fn set_system_prompt(
            &self,
            actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::SetSystemPromptRequest,
        ) -> Result<(), apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            Ok(())
        }
        async fn create_summary(
            &self,
            actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::CreateSummaryRequest,
        ) -> Result<apis::agent::SummaryView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            Ok(apis::agent::SummaryView {
                id: uuid::Uuid::new_v4(),
                upto_turn_id: uuid::Uuid::new_v4(),
                text: "the gist".into(),
                created_at: chrono::Utc::now(),
            })
        }
    }

    /// A credential service that records the actor it was called with
    /// and refuses a general user the way the crate's usecase does.
    #[derive(Clone, Default)]
    pub struct MockCredentialService {
        pub last_actor: Arc<Mutex<Option<apis::agent::Actor>>>,
    }

    fn a_credential() -> apis::agent::CredentialView {
        apis::agent::CredentialView {
            id: uuid::Uuid::new_v4(),
            name: "local".into(),
            base_url: "http://localhost:11434".into(),
            api_key: Some("key".into()),
            model_id: "gpt-oss:20b".into(),
            context_window: Some(4096),
            is_active: true,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }
    }

    /// The rule the crate's usecase applies: writing a credential
    /// needs the admin or root role.
    fn require_admin_or_root(actor: &apis::agent::Actor) -> Result<(), apis::agent::AgentApiError> {
        match actor.role {
            apis::user::Role::Root | apis::user::Role::Admin => Ok(()),
            apis::user::Role::General => Err(apis::agent::AgentApiError::Forbidden),
        }
    }

    #[async_trait]
    impl apis::agent::CredentialService for MockCredentialService {
        async fn list_credentials(
            &self,
            actor: &apis::agent::Actor,
        ) -> Result<apis::agent::CredentialList, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            Ok(apis::agent::CredentialList {
                credentials: Vec::new(),
            })
        }
        async fn get_credential(
            &self,
            actor: &apis::agent::Actor,
            _credential_id: uuid::Uuid,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            Ok(a_credential())
        }
        async fn get_active_credential(
            &self,
            actor: &apis::agent::Actor,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            // Any authenticated caller may fetch the active one.
            Ok(a_credential())
        }
        async fn create_credential(
            &self,
            actor: &apis::agent::Actor,
            _req: apis::agent::CreateCredentialRequest,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            Ok(a_credential())
        }
        async fn update_credential(
            &self,
            actor: &apis::agent::Actor,
            _credential_id: uuid::Uuid,
            _req: apis::agent::UpdateCredentialRequest,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            Ok(a_credential())
        }
        async fn delete_credential(
            &self,
            actor: &apis::agent::Actor,
            _credential_id: uuid::Uuid,
        ) -> Result<(), apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            Ok(())
        }
        async fn activate_credential(
            &self,
            actor: &apis::agent::Actor,
            _credential_id: uuid::Uuid,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            Ok(a_credential())
        }
        async fn deactivate_credential(
            &self,
            actor: &apis::agent::Actor,
            _credential_id: uuid::Uuid,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            Ok(a_credential())
        }
    }

    /// The in-memory custom agent service.
    #[derive(Clone, Default)]
    pub struct MockCustomAgentService {
        last_actor: Arc<Mutex<Option<apis::agent::Actor>>>,
    }

    fn a_custom_agent() -> apis::agent::CustomAgentView {
        apis::agent::CustomAgentView {
            code: "sdtm-reviewer".into(),
            description: "Reviews a CRF form against the SDTM variables.".into(),
            preamble: "You review CRF forms against SDTM variables.".into(),
            tools: vec!["list_projects".into()],
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }
    }

    #[async_trait]
    impl apis::agent::CustomAgentService for MockCustomAgentService {
        async fn list_custom_agents(
            &self,
            actor: &apis::agent::Actor,
        ) -> Result<apis::agent::CustomAgentList, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            // Any authenticated caller may read a custom agent.
            Ok(apis::agent::CustomAgentList {
                custom_agents: vec![a_custom_agent()],
            })
        }

        async fn get_custom_agent(
            &self,
            actor: &apis::agent::Actor,
            code: &str,
        ) -> Result<apis::agent::CustomAgentView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            if code != "sdtm-reviewer" {
                return Err(apis::agent::AgentApiError::NotFound);
            }
            Ok(a_custom_agent())
        }

        async fn create_custom_agent(
            &self,
            actor: &apis::agent::Actor,
            _req: apis::agent::CreateCustomAgentRequest,
        ) -> Result<apis::agent::CustomAgentView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            Ok(a_custom_agent())
        }

        async fn update_custom_agent(
            &self,
            actor: &apis::agent::Actor,
            code: &str,
            _req: apis::agent::UpdateCustomAgentRequest,
        ) -> Result<apis::agent::CustomAgentView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            if code != "sdtm-reviewer" {
                return Err(apis::agent::AgentApiError::NotFound);
            }
            Ok(a_custom_agent())
        }

        async fn delete_custom_agent(
            &self,
            actor: &apis::agent::Actor,
            code: &str,
        ) -> Result<(), apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            if code != "sdtm-reviewer" {
                return Err(apis::agent::AgentApiError::NotFound);
            }
            Ok(())
        }
    }

    /// A `RegisteredToolService` for the tool register's routes.
    #[derive(Clone, Default)]
    pub struct MockRegisteredToolService {
        last_actor: Arc<Mutex<Option<apis::agent::Actor>>>,
    }

    fn a_registered_tool() -> apis::agent::RegisteredToolView {
        apis::agent::RegisteredToolView {
            code: "list_projects".into(),
            description: "List the projects in the workspace.".into(),
            client: "aegis-desktop".into(),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        }
    }

    #[async_trait]
    impl apis::agent::RegisteredToolService for MockRegisteredToolService {
        async fn list_registered_tools(
            &self,
            actor: &apis::agent::Actor,
        ) -> Result<apis::agent::RegisteredToolList, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            // Any authenticated caller may read the register.
            Ok(apis::agent::RegisteredToolList {
                registered_tools: vec![a_registered_tool()],
            })
        }

        async fn get_registered_tool(
            &self,
            actor: &apis::agent::Actor,
            code: &str,
        ) -> Result<apis::agent::RegisteredToolView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            if code != "list_projects" {
                return Err(apis::agent::AgentApiError::NotFound);
            }
            Ok(a_registered_tool())
        }

        async fn create_registered_tool(
            &self,
            actor: &apis::agent::Actor,
            _req: apis::agent::CreateRegisteredToolRequest,
        ) -> Result<apis::agent::RegisteredToolView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            Ok(a_registered_tool())
        }

        async fn update_registered_tool(
            &self,
            actor: &apis::agent::Actor,
            code: &str,
            _req: apis::agent::UpdateRegisteredToolRequest,
        ) -> Result<apis::agent::RegisteredToolView, apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            if code != "list_projects" {
                return Err(apis::agent::AgentApiError::NotFound);
            }
            Ok(a_registered_tool())
        }

        async fn delete_registered_tool(
            &self,
            actor: &apis::agent::Actor,
            code: &str,
        ) -> Result<(), apis::agent::AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.clone());
            require_admin_or_root(actor)?;
            if code != "list_projects" {
                return Err(apis::agent::AgentApiError::NotFound);
            }
            Ok(())
        }
    }

    // ---- state + router ------------------------------------------------

    fn test_state(
        conversations: MockConversationService,
        credentials: MockCredentialService,
        custom_agents: MockCustomAgentService,
        registered_tools: MockRegisteredToolService,
        role: apis::user::Role,
    ) -> AppState {
        AppState {
            auth: Arc::new(MockAuth { role }) as Arc<dyn AuthService>,
            user: Arc::new(NullUserService) as Arc<dyn ApiUserService>,
            project: Arc::new(crate::state::test_support::NullProjectService)
                as Arc<dyn apis::project::ProjectService>,
            terminology: Arc::new(NullTerminologyService)
                as Arc<dyn apis::terminology::TerminologyService>,
            domain_model: Arc::new(NullDomainModelService)
                as Arc<dyn apis::domain_model::DomainModelService>,
            mission: Arc::new(NullMissionService) as Arc<dyn apis::mission::MissionService>,
            crf: Arc::new(NullCrfService) as Arc<dyn apis::crf::CrfService>,
            sdtm_project: Arc::new(crate::state::test_support::NullSdtmProjectService)
                as Arc<dyn apis::sdtm_project::SdtmProjectService>,
            structures: Arc::new(crate::state::test_support::NullStructureService)
                as Arc<dyn apis::structures::StructureService>,
            agent_conversations: Arc::new(conversations)
                as Arc<dyn apis::agent::ConversationService>,
            agent_credentials: Arc::new(credentials) as Arc<dyn apis::agent::CredentialService>,
            agent_custom_agents: Arc::new(custom_agents)
                as Arc<dyn apis::agent::CustomAgentService>,
            agent_registered_tools: Arc::new(registered_tools)
                as Arc<dyn apis::agent::RegisteredToolService>,
            agent_missions: std::sync::Arc::new(crate::state::test_support::NullAgentMissionService)
                as Arc<dyn apis::agent::AgentMissionService>,
            log_ingestor: crate::state::test_support::unused_log_ingestor(),
        }
    }

    /// The **real** top-level router, so the `/api/agent` mount and
    /// every path parameter are exercised exactly as a client would
    /// meet them.
    fn app(state: AppState) -> Router {
        crate::transport::http::router::router(state)
    }

    fn get(uri: &str) -> Request<Body> {
        Request::builder()
            .method("GET")
            .uri(uri)
            .header("Authorization", "Bearer token")
            .body(Body::empty())
            .unwrap()
    }

    fn get_without_token(uri: &str) -> Request<Body> {
        Request::builder()
            .method("GET")
            .uri(uri)
            .body(Body::empty())
            .unwrap()
    }

    fn post(uri: &str, body: serde_json::Value) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri(uri)
            .header("Authorization", "Bearer token")
            .header("Content-Type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    fn patch(uri: &str, body: serde_json::Value) -> Request<Body> {
        Request::builder()
            .method("PATCH")
            .uri(uri)
            .header("Authorization", "Bearer token")
            .header("Content-Type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    fn delete(uri: &str) -> Request<Body> {
        Request::builder()
            .method("DELETE")
            .uri(uri)
            .header("Authorization", "Bearer token")
            .body(Body::empty())
            .unwrap()
    }

    fn post_without_token(uri: &str, body: serde_json::Value) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri(uri)
            .header("Content-Type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    fn patch_without_token(uri: &str, body: serde_json::Value) -> Request<Body> {
        Request::builder()
            .method("PATCH")
            .uri(uri)
            .header("Content-Type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    fn delete_without_token(uri: &str) -> Request<Body> {
        Request::builder()
            .method("DELETE")
            .uri(uri)
            .body(Body::empty())
            .unwrap()
    }

    /// The `code` of an error response.
    async fn error_code(response: axum::response::Response) -> String {
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        json["code"].as_str().unwrap_or_default().to_string()
    }

    // ---- tests ---------------------------------------------------------

    #[tokio::test]
    async fn the_agent_routes_require_a_token() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let response = app
            .oneshot(get_without_token("/api/agent/conversations"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn the_caller_is_identified_by_the_token() {
        let conversations = MockConversationService::default();
        let app = app(test_state(
            conversations.clone(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app.oneshot(get("/api/agent/conversations")).await.unwrap();

        assert_eq!(response.status(), AxStatus::OK);
        let actor = conversations.last_actor.lock().unwrap().clone().unwrap();
        assert_eq!(actor.user_code, "u1");
        assert_eq!(actor.role, apis::user::Role::General);
    }

    #[tokio::test]
    async fn creating_a_conversation_returns_201() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(post(
                "/api/agent/conversations",
                serde_json::json!({"systemPrompt": "Be brief."}),
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::CREATED);
    }

    #[tokio::test]
    async fn a_general_user_is_refused_the_credential_list() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app.oneshot(get("/api/agent/credentials")).await.unwrap();

        assert_eq!(response.status(), AxStatus::FORBIDDEN);
    }

    #[tokio::test]
    async fn a_general_user_may_fetch_the_active_credential() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(get("/api/agent/credentials/active"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::OK);
    }

    #[tokio::test]
    async fn an_admin_may_list_the_credentials() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let response = app.oneshot(get("/api/agent/credentials")).await.unwrap();

        assert_eq!(response.status(), AxStatus::OK);
    }

    #[tokio::test]
    async fn a_credential_id_does_not_reach_the_active_credential_route() {
        // `/credentials/active` is open to every caller;
        // `/credentials/{id}` is admin-only. A router that matched the
        // wrong one would either leak the credential or refuse a
        // general user.
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(get(
                "/api/agent/credentials/6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::FORBIDDEN);
    }

    #[tokio::test]
    async fn a_fork_returns_201() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(post(
                "/api/agent/conversations/6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11/forks",
                serde_json::json!({
                    "fromTurnId": "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
                    "text": "a different question",
                }),
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::CREATED);
    }

    #[tokio::test]
    async fn the_custom_agent_routes_require_a_token() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let response = app
            .oneshot(get_without_token("/api/agent/custom-agents"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn a_general_user_may_list_the_custom_agents() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app.oneshot(get("/api/agent/custom-agents")).await.unwrap();

        assert_eq!(response.status(), AxStatus::OK);
    }

    #[tokio::test]
    async fn a_general_user_may_read_a_custom_agent() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(get("/api/agent/custom-agents/sdtm-reviewer"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::OK);
    }

    #[tokio::test]
    async fn an_admin_may_create_a_custom_agent() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let response = app
            .oneshot(post(
                "/api/agent/custom-agents",
                serde_json::json!({
                    "code": "sdtm-reviewer",
                    "description": "Reviews a CRF form against the SDTM variables.",
                    "preamble": "You review CRF forms against SDTM variables.",
                    "tools": ["list_projects"],
                }),
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::CREATED);
    }

    #[tokio::test]
    async fn a_general_user_is_refused_the_custom_agent_create() {
        let custom_agents = MockCustomAgentService::default();
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            custom_agents.clone(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(post(
                "/api/agent/custom-agents",
                serde_json::json!({
                    "code": "sdtm-reviewer",
                    "description": "Reviews a CRF form against the SDTM variables.",
                    "preamble": "You review CRF forms against SDTM variables.",
                    "tools": [],
                }),
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::FORBIDDEN);
        assert_eq!(error_code(response).await, "forbidden");
        // The refusal came from the service, not the transport: the
        // service saw the caller's role and refused it.
        let actor = custom_agents.last_actor.lock().unwrap().clone().unwrap();
        assert_eq!(actor.role, apis::user::Role::General);
    }

    #[tokio::test]
    async fn an_admin_may_update_a_custom_agent() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let response = app
            .oneshot(patch(
                "/api/agent/custom-agents/sdtm-reviewer",
                serde_json::json!({"description": "Something else."}),
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::OK);
    }

    #[tokio::test]
    async fn a_general_user_is_refused_the_custom_agent_update() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(patch(
                "/api/agent/custom-agents/sdtm-reviewer",
                serde_json::json!({"description": "Something else."}),
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::FORBIDDEN);
    }

    #[tokio::test]
    async fn an_admin_may_remove_a_custom_agent() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let response = app
            .oneshot(delete("/api/agent/custom-agents/sdtm-reviewer"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::NO_CONTENT);
    }

    #[tokio::test]
    async fn a_general_user_is_refused_the_custom_agent_delete() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(delete("/api/agent/custom-agents/sdtm-reviewer"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::FORBIDDEN);
    }

    #[tokio::test]
    async fn an_unknown_custom_agent_code_is_not_found() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(get("/api/agent/custom-agents/nope"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::NOT_FOUND);
        assert_eq!(error_code(response).await, "not_found");
    }

    #[tokio::test]
    async fn the_custom_agent_routes_require_a_token_on_every_route() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let body = serde_json::json!({
            "code": "sdtm-reviewer",
            "description": "Reviews a CRF form against the SDTM variables.",
            "preamble": "You review CRF forms against SDTM variables.",
            "tools": [],
        });

        for response in [
            app.clone()
                .oneshot(get_without_token("/api/agent/custom-agents"))
                .await
                .unwrap(),
            app.clone()
                .oneshot(get_without_token("/api/agent/custom-agents/sdtm-reviewer"))
                .await
                .unwrap(),
            app.clone()
                .oneshot(post_without_token("/api/agent/custom-agents", body.clone()))
                .await
                .unwrap(),
            app.clone()
                .oneshot(patch_without_token(
                    "/api/agent/custom-agents/sdtm-reviewer",
                    body.clone(),
                ))
                .await
                .unwrap(),
            app.oneshot(delete_without_token(
                "/api/agent/custom-agents/sdtm-reviewer",
            ))
            .await
            .unwrap(),
        ] {
            assert_eq!(response.status(), AxStatus::UNAUTHORIZED);
        }
    }

    #[tokio::test]
    async fn the_custom_agent_list_carries_the_custom_agents() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app.oneshot(get("/api/agent/custom-agents")).await.unwrap();

        assert_eq!(response.status(), AxStatus::OK);
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let custom_agents = &json["customAgents"];
        assert_eq!(custom_agents.as_array().unwrap().len(), 1);
        assert_eq!(custom_agents[0]["code"], "sdtm-reviewer");
        assert_eq!(custom_agents[0]["tools"][0], "list_projects");
    }

    #[tokio::test]
    async fn the_custom_agent_read_carries_the_custom_agent() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(get("/api/agent/custom-agents/sdtm-reviewer"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::OK);
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["code"], "sdtm-reviewer");
        assert_eq!(
            json["preamble"],
            "You review CRF forms against SDTM variables."
        );
        assert_eq!(json["tools"][0], "list_projects");
    }

    #[tokio::test]
    async fn an_unknown_custom_agent_code_is_not_found_on_every_write_too() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        for response in [
            app.clone()
                .oneshot(patch(
                    "/api/agent/custom-agents/nope",
                    serde_json::json!({"description": "Something else."}),
                ))
                .await
                .unwrap(),
            app.clone()
                .oneshot(delete("/api/agent/custom-agents/nope"))
                .await
                .unwrap(),
        ] {
            assert_eq!(response.status(), AxStatus::NOT_FOUND);
        }
    }

    // ---- the registered tools --------------------------------------------

    #[tokio::test]
    async fn registering_a_tool_returns_201() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let response = app
            .oneshot(post(
                "/api/agent/registered-tools",
                serde_json::json!({
                    "code": "list_projects",
                    "description": "List the projects in the workspace.",
                    "client": "aegis-desktop",
                }),
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::CREATED);
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["code"], "list_projects");
        assert_eq!(json["description"], "List the projects in the workspace.");
        assert_eq!(json["client"], "aegis-desktop");
    }

    #[tokio::test]
    async fn a_general_user_is_refused_the_registered_tool_create() {
        let registered_tools = MockRegisteredToolService::default();
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            registered_tools.clone(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(post(
                "/api/agent/registered-tools",
                serde_json::json!({
                    "code": "list_projects",
                    "description": "List the projects in the workspace.",
                    "client": "aegis-desktop",
                }),
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::FORBIDDEN);
        assert_eq!(error_code(response).await, "forbidden");
        // The refusal came from the service, not the transport: the
        // service saw the caller's role and refused it.
        let actor = registered_tools.last_actor.lock().unwrap().clone().unwrap();
        assert_eq!(actor.role, apis::user::Role::General);
    }

    #[tokio::test]
    async fn registering_a_tool_requires_a_token() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let response = app
            .oneshot(post_without_token(
                "/api/agent/registered-tools",
                serde_json::json!({
                    "code": "list_projects",
                    "description": "List the projects in the workspace.",
                    "client": "aegis-desktop",
                }),
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn any_authenticated_caller_can_list_the_registered_tools() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(get("/api/agent/registered-tools"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::OK);
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["registeredTools"][0]["code"], "list_projects");
        assert_eq!(json["registeredTools"][0]["client"], "aegis-desktop");
    }

    #[tokio::test]
    async fn any_authenticated_caller_can_read_a_registered_tool() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::General,
        ));

        let response = app
            .oneshot(get("/api/agent/registered-tools/list_projects"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::OK);
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["code"], "list_projects");
        assert_eq!(json["description"], "List the projects in the workspace.");
    }

    #[tokio::test]
    async fn an_unknown_registered_tool_code_is_not_found() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let response = app
            .oneshot(get("/api/agent/registered-tools/nope"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::NOT_FOUND);
    }

    #[tokio::test]
    async fn the_registered_tool_reads_require_a_token() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        for response in [
            app.clone()
                .oneshot(get_without_token("/api/agent/registered-tools"))
                .await
                .unwrap(),
            app.clone()
                .oneshot(get_without_token(
                    "/api/agent/registered-tools/list_projects",
                ))
                .await
                .unwrap(),
        ] {
            assert_eq!(response.status(), AxStatus::UNAUTHORIZED);
        }
    }

    #[tokio::test]
    async fn editing_a_registered_tool_returns_200() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let response = app
            .oneshot(patch(
                "/api/agent/registered-tools/list_projects",
                serde_json::json!({
                    "description": "List the projects in the workspace.",
                    "client": "aegis-desktop",
                }),
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::OK);
    }

    #[tokio::test]
    async fn a_general_user_is_refused_the_registered_tool_writes() {
        let registered_tools = MockRegisteredToolService::default();
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            registered_tools.clone(),
            apis::user::Role::General,
        ));

        for response in [
            app.clone()
                .oneshot(patch(
                    "/api/agent/registered-tools/list_projects",
                    serde_json::json!({"description": "Something else."}),
                ))
                .await
                .unwrap(),
            app.clone()
                .oneshot(delete("/api/agent/registered-tools/list_projects"))
                .await
                .unwrap(),
        ] {
            assert_eq!(response.status(), AxStatus::FORBIDDEN);
            assert_eq!(error_code(response).await, "forbidden");
        }
        // The refusal came from the service, not the transport.
        let actor = registered_tools.last_actor.lock().unwrap().clone().unwrap();
        assert_eq!(actor.role, apis::user::Role::General);
    }

    #[tokio::test]
    async fn removing_a_registered_tool_returns_204() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        let response = app
            .oneshot(delete("/api/agent/registered-tools/list_projects"))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::NO_CONTENT);
    }

    #[tokio::test]
    async fn an_unknown_registered_tool_code_is_not_found_on_every_write_too() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        for response in [
            app.clone()
                .oneshot(patch(
                    "/api/agent/registered-tools/nope",
                    serde_json::json!({"description": "Something else."}),
                ))
                .await
                .unwrap(),
            app.clone()
                .oneshot(delete("/api/agent/registered-tools/nope"))
                .await
                .unwrap(),
        ] {
            assert_eq!(response.status(), AxStatus::NOT_FOUND);
        }
    }

    #[tokio::test]
    async fn the_registered_tool_writes_require_a_token() {
        let app = app(test_state(
            MockConversationService::default(),
            MockCredentialService::default(),
            MockCustomAgentService::default(),
            MockRegisteredToolService::default(),
            apis::user::Role::Admin,
        ));

        for response in [
            app.clone()
                .oneshot(patch_without_token(
                    "/api/agent/registered-tools/list_projects",
                    serde_json::json!({"description": "Something else."}),
                ))
                .await
                .unwrap(),
            app.clone()
                .oneshot(delete_without_token(
                    "/api/agent/registered-tools/list_projects",
                ))
                .await
                .unwrap(),
        ] {
            assert_eq!(response.status(), AxStatus::UNAUTHORIZED);
        }
    }
}
