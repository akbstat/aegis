//! HTTP handlers for the agent mission namespace.
//!
//! Each handler is a thin adapter that:
//! 1. Derives the actor from the JWT claims — the caller is never
//!    named in the URL or the body.
//! 2. Translates the wire DTO (from `dto`) into an apis DTO.
//! 3. Calls the corresponding service on `AppState`.
//! 4. Translates the apis response back into a wire DTO.
//!
//! The leader rule — only a leader of the project may set the agent to
//! work — lives in the `agent` crate's usecase, not here. The
//! transport only identifies the caller.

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

/// `POST /api/agent/agent-missions` — record the work the agent is set to do.
///
/// Only a leader of the project may do this, and the project must
/// exist. The refusal comes from the crate rather than from here.
#[utoipa::path(
    post, path = "/", tag = "agent-mission",
    operation_id = "agent_mission_create",
    request_body = dto::CreateAgentMissionRequest,
    responses(
        (status = 201, description = "Agent mission created", body = dto::AgentMissionViewResponse),
        (status = 400, description = "Blank field or unknown kind", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "The caller does not lead the project", body = crate::transport::http::error::ErrorBody),
        (status = 409, description = "The project, kind and code are already taken", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn create_agent_mission(
    State(state): State<AppState>,
    claims: AuthClaims,
    Json(req): Json<dto::CreateAgentMissionRequest>,
) -> Result<(StatusCode, Json<dto::AgentMissionViewResponse>), ApiError> {
    // The kind is carried as a string on the wire so a malformed one
    // is a validation failure — a 400 — rather than a deserializer
    // 422.
    let mission_kind = req
        .mission_kind
        .parse::<apis::agent::AgentMissionKind>()
        .map_err(ApiError::from)?;
    let view = state
        .agent_missions
        .create_agent_mission(
            &to_actor(&claims),
            apis::agent::CreateAgentMissionRequest {
                project_code: req.project_code,
                mission_kind,
                mission_code: req.mission_code,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}

/// `POST /api/agent/agent-missions/batch` — create several agent
/// missions at once.
///
/// Every agent mission in the batch shares one project and one kind,
/// and differs only in its mission code. The batch is atomic: either
/// every code lands or none of them does, and a code that is already
/// taken fails the whole batch and names the offending code.
#[utoipa::path(
    post, path = "/batch", tag = "agent-mission",
    operation_id = "agent_mission_batch_create",
    request_body = dto::BatchCreateAgentMissionsRequest,
    responses(
        (status = 201, description = "Agent missions created", body = dto::AgentMissionListResponse),
        (status = 400, description = "Blank field, an empty batch or an unknown kind", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "The caller does not lead the project", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "The project is not there", body = crate::transport::http::error::ErrorBody),
        (status = 409, description = "A code in the batch is already taken", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn batch_create_agent_missions(
    State(state): State<AppState>,
    claims: AuthClaims,
    Json(req): Json<dto::BatchCreateAgentMissionsRequest>,
) -> Result<(StatusCode, Json<dto::AgentMissionListResponse>), ApiError> {
    // The kind is carried as a string on the wire so a malformed one
    // is a validation failure — a 400 — rather than a deserializer
    // 422.
    let mission_kind = req
        .mission_kind
        .parse::<apis::agent::AgentMissionKind>()
        .map_err(ApiError::from)?;
    let views = state
        .agent_missions
        .batch_create_agent_missions(
            &to_actor(&claims),
            apis::agent::BatchCreateAgentMissionsRequest {
                project_code: req.project_code,
                mission_kind,
                mission_codes: req.mission_codes,
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(dto::AgentMissionListResponse {
            agent_missions: views.into_iter().map(Into::into).collect(),
        }),
    ))
}

/// `GET /api/agent/agent-missions/{id}` — one agent mission.
///
/// Any authenticated caller may read one: the agent mission is the
/// project's work, and its existence is not a secret.
#[utoipa::path(
    get, path = "/{id}", tag = "agent-mission",
    operation_id = "agent_mission_get",
    params(("id" = Uuid, Path, description = "Agent mission id")),
    responses(
        (status = 200, description = "Agent mission found", body = dto::AgentMissionViewResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Agent mission not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn get_agent_mission(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(id): Path<uuid::Uuid>,
) -> Result<Json<dto::AgentMissionViewResponse>, ApiError> {
    let view = state
        .agent_missions
        .get_agent_mission(&to_actor(&claims), id)
        .await?;
    Ok(Json(view.into()))
}

/// `GET /api/agent/agent-missions/by-project/{project_code}` — the agent
/// missions of a project.
///
/// The `kind` query parameter narrows the list to one kind of work.
/// It is captured as a `String` at the wire so a malformed value is a
/// `400` rather than a deserializer 422.
#[utoipa::path(
    get, path = "/by-project/{project_code}", tag = "agent-mission",
    operation_id = "agent_mission_list_by_project",
    params(
        ("project_code" = String, Path, description = "Project code"),
        ("kind" = Option<String>, Query, description = "Narrow the list to one kind"),
    ),
    responses(
        (status = 200, description = "The project's agent missions", body = dto::AgentMissionListResponse),
        (status = 400, description = "Unknown kind", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn list_agent_missions(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(project_code): Path<String>,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Result<Json<dto::AgentMissionListResponse>, ApiError> {
    let mission_kind = q
        .get("kind")
        .map(|s| s.parse::<apis::agent::AgentMissionKind>())
        .transpose()
        .map_err(ApiError::from)?;
    let missions = state
        .agent_missions
        .list_agent_missions(
            &to_actor(&claims),
            apis::agent::ListAgentMissionsRequest {
                project_code,
                mission_kind,
            },
        )
        .await?;
    Ok(Json(dto::AgentMissionListResponse {
        agent_missions: missions.into_iter().map(Into::into).collect(),
    }))
}

/// `GET /api/agent/agent-missions/by-natural-key/{project_code}/{kind}/{mission_code}`
/// — one agent mission by the three things that name it.
///
/// The kind is carried as a string on the wire so a malformed one is a
/// validation failure — a `400` — rather than a deserializer 422.
#[utoipa::path(
    get, path = "/by-natural-key/{project_code}/{kind}/{mission_code}", tag = "agent-mission",
    operation_id = "agent_mission_get_by_natural_key",
    params(
        ("project_code" = String, Path, description = "Project code"),
        ("kind" = String, Path, description = "Agent mission kind"),
        ("mission_code" = String, Path, description = "Mission code"),
    ),
    responses(
        (status = 200, description = "Agent mission found", body = dto::AgentMissionViewResponse),
        (status = 400, description = "Unknown kind", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Agent mission not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn get_agent_mission_by_natural_key(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path((project_code, kind, mission_code)): Path<(String, String, String)>,
) -> Result<Json<dto::AgentMissionViewResponse>, ApiError> {
    let mission_kind = kind
        .parse::<apis::agent::AgentMissionKind>()
        .map_err(ApiError::from)?;
    let view = state
        .agent_missions
        .get_agent_mission_by_natural_key(
            &to_actor(&claims),
            &project_code,
            mission_kind,
            &mission_code,
        )
        .await?;
    Ok(Json(view.into()))
}

/// `POST /api/agent/agent-missions/by-mission/{id}/attempts` — record the
/// attempt: the work that has been started.
///
/// The owner is the caller's own code, or the reserved `system` word
/// for the work the application does on its own. The refusal comes
/// from the crate rather than from here.
#[utoipa::path(
    post, path = "/by-mission/{id}/attempts", tag = "agent-mission",
    operation_id = "agent_mission_create_attempt",
    params(("id" = Uuid, Path, description = "Agent mission id")),
    request_body = dto::CreateAgentMissionAttemptRequest,
    responses(
        (status = 201, description = "Attempt recorded", body = dto::AgentMissionAttemptViewResponse),
        (status = 400, description = "Blank field", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "The caller may not record this attempt", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "The agent mission, the conversation or the custom agent is not there", body = crate::transport::http::error::ErrorBody),
        (status = 409, description = "The owner already holds an attempt on this agent mission", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn create_agent_mission_attempt(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(agent_mission_id): Path<uuid::Uuid>,
    Json(req): Json<dto::CreateAgentMissionAttemptRequest>,
) -> Result<(StatusCode, Json<dto::AgentMissionAttemptViewResponse>), ApiError> {
    let view = state
        .agent_missions
        .create_agent_mission_attempt(
            &to_actor(&claims),
            apis::agent::CreateAgentMissionAttemptRequest {
                agent_mission_id,
                owner: req.owner,
                custom_agent_code: req.custom_agent_code,
                conversation_id: req.conversation_id,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}

/// `GET /api/agent/agent-missions/attempts/{attempt_id}` — one attempt.
#[utoipa::path(
    get, path = "/attempts/{attempt_id}", tag = "agent-mission",
    operation_id = "agent_mission_get_attempt",
    params(("attempt_id" = Uuid, Path, description = "Attempt id")),
    responses(
        (status = 200, description = "Attempt found", body = dto::AgentMissionAttemptViewResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "The caller may not read this attempt", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Attempt not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn get_agent_mission_attempt(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(attempt_id): Path<uuid::Uuid>,
) -> Result<Json<dto::AgentMissionAttemptViewResponse>, ApiError> {
    let view = state
        .agent_missions
        .get_agent_mission_attempt(&to_actor(&claims), attempt_id)
        .await?;
    Ok(Json(view.into()))
}

/// `GET /api/agent/agent-missions/by-mission/{id}/attempts` — the attempts
/// made on one agent mission.
///
/// A leader of the project sees all of them; anybody else sees only
/// their own, and one owner holds at most one attempt on an agent
/// mission.
#[utoipa::path(
    get, path = "/by-mission/{id}/attempts", tag = "agent-mission",
    operation_id = "agent_mission_list_attempts",
    params(("id" = Uuid, Path, description = "Agent mission id")),
    responses(
        (status = 200, description = "The attempts made on the agent mission", body = dto::AgentMissionAttemptListResponse),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Agent mission not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn list_agent_mission_attempts(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(agent_mission_id): Path<uuid::Uuid>,
) -> Result<Json<dto::AgentMissionAttemptListResponse>, ApiError> {
    let attempts = state
        .agent_missions
        .list_agent_mission_attempts(&to_actor(&claims), agent_mission_id)
        .await?;
    Ok(Json(dto::AgentMissionAttemptListResponse {
        attempts: attempts.into_iter().map(Into::into).collect(),
    }))
}

/// `DELETE /api/agent/agent-missions/attempts/{attempt_id}` — remove an
/// attempt.
///
/// The owner who holds it may remove it, and so may a leader of the
/// project.
#[utoipa::path(
    delete, path = "/attempts/{attempt_id}", tag = "agent-mission",
    operation_id = "agent_mission_delete_attempt",
    params(("attempt_id" = Uuid, Path, description = "Attempt id")),
    responses(
        (status = 204, description = "Attempt removed"),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "The caller may not remove this attempt", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Attempt not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn delete_agent_mission_attempt(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(attempt_id): Path<uuid::Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .agent_missions
        .delete_agent_mission_attempt(&to_actor(&claims), attempt_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PATCH /api/agent/agent-missions/{id}/summary` — write the agent's account
/// of what it did.
///
/// A leader of the project may write it, and so may the owner of an
/// attempt on it: the person who did the work is the person whose
/// account of it is the mission's account of it.
#[utoipa::path(
    patch, path = "/{id}/summary", tag = "agent-mission",
    operation_id = "agent_mission_update_summary",
    params(("id" = Uuid, Path, description = "Agent mission id")),
    request_body = dto::UpdateAgentMissionSummaryRequest,
    responses(
        (status = 200, description = "The summary written", body = dto::AgentMissionViewResponse),
        (status = 400, description = "Blank summary", body = crate::transport::http::error::ErrorBody),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "The caller may not write this summary", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Agent mission not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn update_agent_mission_summary(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(agent_mission_id): Path<uuid::Uuid>,
    Json(req): Json<dto::UpdateAgentMissionSummaryRequest>,
) -> Result<Json<dto::AgentMissionViewResponse>, ApiError> {
    let view = state
        .agent_missions
        .update_agent_mission_summary(
            &to_actor(&claims),
            agent_mission_id,
            apis::agent::UpdateAgentMissionSummaryRequest {
                mission_summary: req.mission_summary,
            },
        )
        .await?;
    Ok(Json(view.into()))
}

/// `DELETE /api/agent/agent-missions/{id}` — withdraw the work.
///
/// Removes the agent mission and the attempts made on it. Only a
/// leader of the project may do it, and the removal obeys the same
/// rule the create does.
#[utoipa::path(
    delete, path = "/{id}", tag = "agent-mission",
    operation_id = "agent_mission_delete",
    params(("id" = Uuid, Path, description = "Agent mission id")),
    responses(
        (status = 204, description = "Agent mission removed"),
        (status = 401, description = "Missing / invalid token", body = crate::transport::http::error::ErrorBody),
        (status = 403, description = "The caller does not lead the project", body = crate::transport::http::error::ErrorBody),
        (status = 404, description = "Agent mission not found", body = crate::transport::http::error::ErrorBody),
        (status = 500, description = "Repository failure", body = crate::transport::http::error::ErrorBody),
    ),
    security(("BearerAuth" = [])),
)]
pub async fn delete_agent_mission(
    State(state): State<AppState>,
    claims: AuthClaims,
    Path(agent_mission_id): Path<uuid::Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .agent_missions
        .delete_agent_mission(&to_actor(&claims), agent_mission_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use apis::agent::{
        Actor, AgentApiError, AgentMissionAttemptView, AgentMissionKind, AgentMissionService,
        AgentMissionView, BatchCreateAgentMissionsRequest, CreateAgentMissionAttemptRequest,
        CreateAgentMissionRequest, ListAgentMissionsRequest, UpdateAgentMissionSummaryRequest,
    };
    use async_trait::async_trait;
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode as AxStatus};
    use tower::ServiceExt;

    use crate::state::AppState;
    use crate::transport::http::agent::agent_mission::handlers::{
        batch_create_agent_missions, create_agent_mission, create_agent_mission_attempt,
        delete_agent_mission, delete_agent_mission_attempt, get_agent_mission,
        get_agent_mission_attempt, get_agent_mission_by_natural_key, list_agent_mission_attempts,
        list_agent_missions, update_agent_mission_summary,
    };

    /// A service that records what reached it and answers with a
    /// canned outcome.
    #[derive(Clone, Default)]
    struct MockAgentMissionService {
        create_err: Option<AgentApiError>,
        batch_err: Option<AgentApiError>,
        create_attempt_err: Option<AgentApiError>,
        get_err: Option<AgentApiError>,
        get_attempt_err: Option<AgentApiError>,
        list_err: Option<AgentApiError>,
        delete_attempt_err: Option<AgentApiError>,
        update_summary_err: Option<AgentApiError>,
        delete_mission_err: Option<AgentApiError>,
        last_actor: Arc<Mutex<Option<String>>>,
        last_create: Arc<Mutex<Option<CreateAgentMissionRequest>>>,
        last_batch: Arc<Mutex<Option<BatchCreateAgentMissionsRequest>>>,
        last_list: Arc<Mutex<Option<ListAgentMissionsRequest>>>,
        last_attempt: Arc<Mutex<Option<CreateAgentMissionAttemptRequest>>>,
        last_natural_key_kind: Arc<Mutex<Option<AgentMissionKind>>>,
        /// The kind the service answers with. The default is the kind
        /// the other tests are about.
        mission_kind: Option<AgentMissionKind>,
    }

    impl MockAgentMissionService {
        /// The agent mission the service answers with.
        fn mission(&self) -> AgentMissionView {
            AgentMissionView {
                mission_kind: self
                    .mission_kind
                    .unwrap_or(AgentMissionKind::SdtmProgramming),
                ..sample_agent_mission()
            }
        }
    }

    #[async_trait]
    impl AgentMissionService for MockAgentMissionService {
        async fn create_agent_mission(
            &self,
            actor: &Actor,
            req: CreateAgentMissionRequest,
        ) -> Result<AgentMissionView, AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.user_code.clone());
            *self.last_create.lock().unwrap() = Some(req);
            if let Some(err) = self.create_err.clone() {
                return Err(err);
            }
            Ok(self.mission())
        }

        async fn get_agent_mission(
            &self,
            actor: &Actor,
            _agent_mmission_id: uuid::Uuid,
        ) -> Result<AgentMissionView, AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.user_code.clone());
            if let Some(err) = self.get_err.clone() {
                return Err(err);
            }
            Ok(self.mission())
        }

        async fn batch_create_agent_missions(
            &self,
            actor: &Actor,
            req: BatchCreateAgentMissionsRequest,
        ) -> Result<Vec<AgentMissionView>, AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.user_code.clone());
            *self.last_batch.lock().unwrap() = Some(req);
            if let Some(err) = self.batch_err.clone() {
                return Err(err);
            }
            Ok(vec![
                self.mission(),
                AgentMissionView {
                    mission_code: "SDV".into(),
                    ..self.mission()
                },
            ])
        }

        async fn list_agent_missions(
            &self,
            actor: &Actor,
            req: ListAgentMissionsRequest,
        ) -> Result<Vec<AgentMissionView>, AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.user_code.clone());
            *self.last_list.lock().unwrap() = Some(req);
            if let Some(err) = self.list_err.clone() {
                return Err(err);
            }
            Ok(vec![self.mission()])
        }

        async fn get_agent_mission_by_natural_key(
            &self,
            actor: &Actor,
            _project_code: &str,
            mission_kind: AgentMissionKind,
            _mission_code: &str,
        ) -> Result<AgentMissionView, AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.user_code.clone());
            *self.last_natural_key_kind.lock().unwrap() = Some(mission_kind);
            if let Some(err) = self.get_err.clone() {
                return Err(err);
            }
            Ok(self.mission())
        }

        async fn create_agent_mission_attempt(
            &self,
            actor: &Actor,
            req: CreateAgentMissionAttemptRequest,
        ) -> Result<AgentMissionAttemptView, AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.user_code.clone());
            *self.last_attempt.lock().unwrap() = Some(req);
            if let Some(err) = self.create_attempt_err.clone() {
                return Err(err);
            }
            Ok(sample_agent_mission_attempt())
        }

        async fn get_agent_mission_attempt(
            &self,
            actor: &Actor,
            _attempt_id: uuid::Uuid,
        ) -> Result<AgentMissionAttemptView, AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.user_code.clone());
            if let Some(err) = self.get_attempt_err.clone() {
                return Err(err);
            }
            Ok(sample_agent_mission_attempt())
        }

        async fn list_agent_mission_attempts(
            &self,
            actor: &Actor,
            _agent_mission_id: uuid::Uuid,
        ) -> Result<Vec<AgentMissionAttemptView>, AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.user_code.clone());
            if let Some(err) = self.list_err.clone() {
                return Err(err);
            }
            Ok(vec![sample_agent_mission_attempt()])
        }

        async fn delete_agent_mission_attempt(
            &self,
            actor: &Actor,
            _attempt_id: uuid::Uuid,
        ) -> Result<(), AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.user_code.clone());
            if let Some(err) = self.delete_attempt_err.clone() {
                return Err(err);
            }
            Ok(())
        }

        async fn update_agent_mission_summary(
            &self,
            actor: &Actor,
            _agent_mission_id: uuid::Uuid,
            _req: UpdateAgentMissionSummaryRequest,
        ) -> Result<AgentMissionView, AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.user_code.clone());
            if let Some(err) = self.update_summary_err.clone() {
                return Err(err);
            }
            Ok(self.mission())
        }

        async fn delete_agent_mission(
            &self,
            actor: &Actor,
            _agent_mission_id: uuid::Uuid,
        ) -> Result<(), AgentApiError> {
            *self.last_actor.lock().unwrap() = Some(actor.user_code.clone());
            if let Some(err) = self.delete_mission_err.clone() {
                return Err(err);
            }
            Ok(())
        }
    }

    fn sample_time() -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339("2026-01-02T03:04:05Z")
            .unwrap()
            .with_timezone(&chrono::Utc)
    }

    fn sample_agent_mission() -> AgentMissionView {
        AgentMissionView {
            id: uuid::Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap(),
            project_code: "AEGIS-1".into(),
            mission_kind: AgentMissionKind::SdtmProgramming,
            mission_code: "DM".into(),
            mission_summary: None,
            created_at: sample_time(),
            updated_at: sample_time(),
        }
    }

    fn sample_agent_mission_attempt() -> AgentMissionAttemptView {
        AgentMissionAttemptView {
            id: uuid::Uuid::parse_str("66666666-7777-8888-9999-000000000000").unwrap(),
            agent_mission_id: uuid::Uuid::parse_str("11111111-2222-3333-4444-555555555555")
                .unwrap(),
            owner: "u1".into(),
            custom_agent_code: "sdtm-reviewer".into(),
            conversation_id: uuid::Uuid::parse_str("99999999-8888-7777-6666-555555555555").unwrap(),
            created_at: sample_time(),
            updated_at: sample_time(),
        }
    }

    fn test_state(service: MockAgentMissionService) -> AppState {
        AppState {
            auth: Arc::new(crate::state::test_support::MockAuth::default())
                as Arc<dyn apis::auth::AuthService>,
            user: Arc::new(crate::state::test_support::NullUserService)
                as Arc<dyn apis::user::UserService>,
            project: Arc::new(crate::state::test_support::NullProjectService)
                as Arc<dyn apis::project::ProjectService>,
            terminology: Arc::new(crate::state::test_support::NullTerminologyService)
                as Arc<dyn apis::terminology::TerminologyService>,
            domain_model: Arc::new(crate::state::test_support::NullDomainModelService)
                as Arc<dyn apis::domain_model::DomainModelService>,
            mission: Arc::new(crate::state::test_support::NullMissionService)
                as Arc<dyn apis::mission::MissionService>,
            crf: Arc::new(crate::state::test_support::NullCrfService)
                as Arc<dyn apis::crf::CrfService>,
            sdtm_project: Arc::new(crate::state::test_support::NullSdtmProjectService)
                as Arc<dyn apis::sdtm_project::SdtmProjectService>,
            structures: Arc::new(crate::state::test_support::NullStructureService)
                as Arc<dyn apis::structures::StructureService>,
            agent_conversations: std::sync::Arc::new(
                crate::state::test_support::NullAgentConversationService,
            ) as Arc<dyn apis::agent::ConversationService>,
            agent_credentials: std::sync::Arc::new(
                crate::state::test_support::NullAgentCredentialService,
            ) as Arc<dyn apis::agent::CredentialService>,
            agent_custom_agents: std::sync::Arc::new(
                crate::state::test_support::NullAgentCustomAgentService,
            ) as Arc<dyn apis::agent::CustomAgentService>,
            agent_registered_tools: std::sync::Arc::new(
                crate::state::test_support::NullAgentRegisteredToolService,
            ) as Arc<dyn apis::agent::RegisteredToolService>,
            agent_missions: std::sync::Arc::new(service)
                as Arc<dyn apis::agent::AgentMissionService>,
            log_ingestor: crate::state::test_support::unused_log_ingestor(),
        }
    }

    /// Mount the agent-mission routes at the same paths the production
    /// router uses.
    fn app(state: AppState) -> Router {
        Router::new()
            .route(
                "/api/agent/agent-missions",
                axum::routing::post(create_agent_mission),
            )
            .route(
                "/api/agent/agent-missions/batch",
                axum::routing::post(batch_create_agent_missions),
            )
            .route(
                "/api/agent/agent-missions/{id}",
                axum::routing::get(get_agent_mission).delete(delete_agent_mission),
            )
            .route(
                "/api/agent/agent-missions/{id}/summary",
                axum::routing::patch(update_agent_mission_summary),
            )
            .route(
                "/api/agent/agent-missions/by-project/{project_code}",
                axum::routing::get(list_agent_missions),
            )
            .route(
                "/api/agent/agent-missions/by-natural-key/{project_code}/{kind}/{mission_code}",
                axum::routing::get(get_agent_mission_by_natural_key),
            )
            .route(
                "/api/agent/agent-missions/by-mission/{id}/attempts",
                axum::routing::post(create_agent_mission_attempt).get(list_agent_mission_attempts),
            )
            .route(
                "/api/agent/agent-missions/attempts/{attempt_id}",
                axum::routing::get(get_agent_mission_attempt).delete(delete_agent_mission_attempt),
            )
            .with_state(state)
    }

    fn authed(method: &str, uri: &str, body: Option<serde_json::Value>) -> Request<Body> {
        let builder = Request::builder()
            .method(method)
            .uri(uri)
            .header("Authorization", "Bearer test-token");
        match body {
            Some(v) => builder
                .header("content-type", "application/json")
                .body(Body::from(v.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        }
    }

    async fn read_json(response: axum::response::Response) -> (AxStatus, serde_json::Value) {
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let value = serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
        (status, value)
    }

    fn create_body() -> serde_json::Value {
        serde_json::json!({
            "projectCode": "AEGIS-1",
            "missionKind": "sdtm_programming",
            "missionCode": "DM"
        })
    }

    fn batch_body() -> serde_json::Value {
        serde_json::json!({
            "projectCode": "AEGIS-1",
            "missionKind": "sdtm_programming",
            "missionCodes": ["DM", "SDV"]
        })
    }

    #[tokio::test]
    async fn create_agent_mission_returns_201_with_the_agent_mission() {
        let service = MockAgentMissionService::default();
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions",
                Some(create_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::CREATED);
        assert_eq!(body["projectCode"], "AEGIS-1");
        assert_eq!(body["missionKind"], "sdtm_programming");
        assert_eq!(body["missionCode"], "DM");
        // The work has not been done yet, so there is no summary.
        assert!(body["missionSummary"].is_null());
    }

    #[tokio::test]
    async fn the_create_body_carries_the_project_the_kind_and_the_code() {
        let service = MockAgentMissionService::default();
        let app = app(test_state(service.clone()));

        let _ = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions",
                Some(create_body()),
            ))
            .await
            .unwrap();

        let req = service.last_create.lock().unwrap().clone().unwrap();
        assert_eq!(req.project_code, "AEGIS-1");
        assert_eq!(req.mission_kind, AgentMissionKind::SdtmProgramming);
        assert_eq!(req.mission_code, "DM");
    }

    #[tokio::test]
    async fn the_actor_comes_from_the_session_and_not_the_body() {
        let service = MockAgentMissionService::default();
        let app = app(test_state(service.clone()));

        let _ = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions",
                Some(create_body()),
            ))
            .await
            .unwrap();

        // The body names no user, and the caller is the session's.
        assert_eq!(service.last_actor.lock().unwrap().clone().unwrap(), "u1");
    }

    #[tokio::test]
    async fn a_refused_create_is_403() {
        let service = MockAgentMissionService {
            create_err: Some(AgentApiError::Forbidden),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions",
                Some(create_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::FORBIDDEN);
        assert_eq!(body["code"], "forbidden");
    }

    #[tokio::test]
    async fn a_duplicate_is_409() {
        let service = MockAgentMissionService {
            create_err: Some(AgentApiError::DuplicateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            }),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions",
                Some(create_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::CONFLICT);
        assert_eq!(body["code"], "duplicate_agent_mission");
    }

    #[tokio::test]
    async fn a_missing_project_is_404() {
        let service = MockAgentMissionService {
            create_err: Some(AgentApiError::ProjectNotFound("AEGIS-1".into())),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions",
                Some(create_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::NOT_FOUND);
        assert_eq!(body["code"], "project_not_found");
    }

    #[tokio::test]
    async fn an_unknown_kind_is_400() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions",
                Some(serde_json::json!({
                    "projectCode": "AEGIS-1",
                    "missionKind": "sdtm",
                    "missionCode": "DM"
                })),
            ))
            .await
            .unwrap();

        // The body does not parse: there is no plain "sdtm" agent
        // mission, only a specification or a programming job.
        assert_eq!(response.status(), AxStatus::BAD_REQUEST);
    }

    #[tokio::test]
    async fn batch_create_agent_missions_returns_201_with_the_agent_missions() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/batch",
                Some(batch_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::CREATED);
        assert_eq!(body["agentMissions"][0]["missionCode"], "DM");
        assert_eq!(body["agentMissions"][1]["missionCode"], "SDV");
    }

    #[tokio::test]
    async fn the_batch_body_carries_the_project_the_kind_and_the_codes() {
        let service = MockAgentMissionService::default();
        let app = app(test_state(service.clone()));

        let _ = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/batch",
                Some(batch_body()),
            ))
            .await
            .unwrap();

        let req = service.last_batch.lock().unwrap().clone().unwrap();
        assert_eq!(req.project_code, "AEGIS-1");
        assert_eq!(req.mission_kind, AgentMissionKind::SdtmProgramming);
        assert_eq!(req.mission_codes, vec!["DM".to_string(), "SDV".to_string()]);
    }

    #[tokio::test]
    async fn a_refused_batch_is_403() {
        let service = MockAgentMissionService {
            batch_err: Some(AgentApiError::Forbidden),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/batch",
                Some(batch_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::FORBIDDEN);
        assert_eq!(body["code"], "forbidden");
    }

    #[tokio::test]
    async fn a_taken_code_in_the_batch_is_409() {
        let service = MockAgentMissionService {
            batch_err: Some(AgentApiError::DuplicateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            }),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/batch",
                Some(batch_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::CONFLICT);
        assert_eq!(body["code"], "duplicate_agent_mission");
    }

    #[tokio::test]
    async fn a_blank_field_in_the_batch_is_400() {
        let service = MockAgentMissionService {
            batch_err: Some(AgentApiError::Validation("the batch is empty".into())),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/batch",
                Some(batch_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::BAD_REQUEST);
        assert_eq!(body["code"], "validation_failed");
    }

    #[tokio::test]
    async fn a_missing_project_in_the_batch_is_404() {
        let service = MockAgentMissionService {
            batch_err: Some(AgentApiError::ProjectNotFound("AEGIS-1".into())),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/batch",
                Some(batch_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::NOT_FOUND);
        assert_eq!(body["code"], "project_not_found");
    }

    #[tokio::test]
    async fn an_unknown_kind_in_the_batch_is_400() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/batch",
                Some(serde_json::json!({
                    "projectCode": "AEGIS-1",
                    "missionKind": "sdtm",
                    "missionCodes": ["DM"]
                })),
            ))
            .await
            .unwrap();

        // The body does not parse: there is no plain "sdtm" agent
        // mission, only a specification or a programming job.
        assert_eq!(response.status(), AxStatus::BAD_REQUEST);
    }

    #[tokio::test]
    async fn the_batch_route_requires_a_token() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/agent/agent-missions/batch")
                    .header("content-type", "application/json")
                    .body(Body::from(batch_body().to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn get_agent_mission_returns_200_with_the_agent_mission() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/11111111-2222-3333-4444-555555555555",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::OK);
        assert_eq!(body["missionCode"], "DM");
    }

    #[tokio::test]
    async fn a_missing_agent_mission_is_404() {
        let service = MockAgentMissionService {
            get_err: Some(AgentApiError::NotFound),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/11111111-2222-3333-4444-555555555555",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::NOT_FOUND);
        assert_eq!(body["code"], "not_found");
    }

    #[tokio::test]
    async fn an_anonymous_caller_is_401() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/agent/agent-missions/11111111-2222-3333-4444-555555555555")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn list_agent_missions_returns_200_with_the_agent_missions() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/by-project/AEGIS-1",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::OK);
        assert_eq!(body["agentMissions"][0]["missionCode"], "DM");
    }

    #[tokio::test]
    async fn the_list_carries_the_project_and_the_kind_filter() {
        let service = MockAgentMissionService::default();
        let app = app(test_state(service.clone()));

        let _ = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/by-project/AEGIS-1?kind=sdtm_programming",
                None,
            ))
            .await
            .unwrap();

        let req = service.last_list.lock().unwrap().clone().unwrap();
        assert_eq!(req.project_code, "AEGIS-1");
        assert_eq!(req.mission_kind, Some(AgentMissionKind::SdtmProgramming));
    }

    #[tokio::test]
    async fn the_assignment_kind_travels_over_the_wire() {
        let service = MockAgentMissionService {
            mission_kind: Some(AgentMissionKind::Assignment),
            ..Default::default()
        };
        let app = app(test_state(service.clone()));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions",
                Some(serde_json::json!({
                    "projectCode": "AEGIS-1",
                    "missionKind": "assignment",
                    "missionCode": "CRF"
                })),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::CREATED);
        assert_eq!(body["missionKind"], "assignment");

        // The kind reached the port as the assignment, and the code
        // came with it — the code names what the work applies to, and
        // it is free text.
        let req = service.last_create.lock().unwrap().clone().unwrap();
        assert_eq!(req.mission_kind, AgentMissionKind::Assignment);
        assert_eq!(req.mission_code, "CRF");
    }

    #[tokio::test]
    async fn the_list_can_be_narrowed_to_the_assignment_kind() {
        let service = MockAgentMissionService::default();
        let app = app(test_state(service.clone()));

        let _ = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/by-project/AEGIS-1?kind=assignment",
                None,
            ))
            .await
            .unwrap();

        let req = service.last_list.lock().unwrap().clone().unwrap();
        assert_eq!(req.project_code, "AEGIS-1");
        assert_eq!(req.mission_kind, Some(AgentMissionKind::Assignment));
    }

    #[tokio::test]
    async fn the_assignment_kind_is_answered_by_its_natural_key() {
        let service = MockAgentMissionService {
            mission_kind: Some(AgentMissionKind::Assignment),
            ..Default::default()
        };
        let app = app(test_state(service.clone()));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/by-natural-key/AEGIS-1/assignment/CRF",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;
        assert_eq!(status, AxStatus::OK);
        assert_eq!(body["missionKind"], "assignment");

        let kind = *service.last_natural_key_kind.lock().unwrap();
        assert_eq!(kind, Some(AgentMissionKind::Assignment));
    }

    #[tokio::test]
    async fn the_list_without_a_kind_filter_asks_for_every_kind() {
        let service = MockAgentMissionService::default();
        let app = app(test_state(service.clone()));

        let _ = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/by-project/AEGIS-1",
                None,
            ))
            .await
            .unwrap();

        let req = service.last_list.lock().unwrap().clone().unwrap();
        assert_eq!(req.mission_kind, None);
    }

    #[tokio::test]
    async fn an_unknown_kind_in_the_filter_is_400() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/by-project/AEGIS-1?kind=sdtm",
                None,
            ))
            .await
            .unwrap();

        // There is no plain "sdtm" agent mission, only a specification
        // or a programming job.
        assert_eq!(response.status(), AxStatus::BAD_REQUEST);
    }

    #[tokio::test]
    async fn get_agent_mission_by_natural_key_returns_200_with_the_agent_mission() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/by-natural-key/AEGIS-1/sdtm_programming/DM",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::OK);
        assert_eq!(body["missionCode"], "DM");
    }

    #[tokio::test]
    async fn an_unknown_kind_in_the_natural_key_route_is_400() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/by-natural-key/AEGIS-1/sdtm/DM",
                None,
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::BAD_REQUEST);
    }

    #[tokio::test]
    async fn a_missing_agent_mission_by_natural_key_is_404() {
        let service = MockAgentMissionService {
            get_err: Some(AgentApiError::NotFound),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/by-natural-key/AEGIS-1/crf/NOTHING",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::NOT_FOUND);
        assert_eq!(body["code"], "not_found");
    }

    fn attempt_body() -> serde_json::Value {
        serde_json::json!({
            "owner": "u1",
            "customAgentCode": "sdtm-reviewer",
            "conversationId": "99999999-8888-7777-6666-555555555555"
        })
    }

    #[tokio::test]
    async fn create_agent_mission_attempt_returns_201_with_the_attempt() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/by-mission/11111111-2222-3333-4444-555555555555/attempts",
                Some(attempt_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::CREATED);
        assert_eq!(body["owner"], "u1");
        assert_eq!(body["customAgentCode"], "sdtm-reviewer");
    }

    #[tokio::test]
    async fn the_attempt_body_carries_the_owner_the_agent_and_the_conversation() {
        let service = MockAgentMissionService::default();
        let app = app(test_state(service.clone()));

        let _ = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/by-mission/11111111-2222-3333-4444-555555555555/attempts",
                Some(attempt_body()),
            ))
            .await
            .unwrap();

        let req = service.last_attempt.lock().unwrap().clone().unwrap();
        assert_eq!(
            req.agent_mission_id,
            uuid::Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap()
        );
        assert_eq!(req.owner, "u1");
        assert_eq!(req.custom_agent_code, "sdtm-reviewer");
        assert_eq!(
            req.conversation_id,
            uuid::Uuid::parse_str("99999999-8888-7777-6666-555555555555").unwrap()
        );
    }

    #[tokio::test]
    async fn a_refused_attempt_is_403() {
        let service = MockAgentMissionService {
            create_attempt_err: Some(AgentApiError::Forbidden),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/by-mission/11111111-2222-3333-4444-555555555555/attempts",
                Some(attempt_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::FORBIDDEN);
        assert_eq!(body["code"], "forbidden");
    }

    #[tokio::test]
    async fn a_blank_attempt_field_is_400() {
        let service = MockAgentMissionService {
            create_attempt_err: Some(AgentApiError::Validation("the owner is blank".into())),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/by-mission/11111111-2222-3333-4444-555555555555/attempts",
                Some(attempt_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::BAD_REQUEST);
        assert_eq!(body["code"], "validation_failed");
    }

    #[tokio::test]
    async fn a_duplicate_attempt_is_409() {
        let service = MockAgentMissionService {
            create_attempt_err: Some(AgentApiError::DuplicateAgentMissionAttempt {
                agent_mission_id: uuid::Uuid::nil(),
                owner: "u1".into(),
            }),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "POST",
                "/api/agent/agent-missions/by-mission/11111111-2222-3333-4444-555555555555/attempts",
                Some(attempt_body()),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::CONFLICT);
        assert_eq!(body["code"], "duplicate_agent_mission_attempt");
    }

    #[tokio::test]
    async fn get_agent_mission_attempt_returns_200_with_the_attempt() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/attempts/66666666-7777-8888-9999-000000000000",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::OK);
        assert_eq!(body["customAgentCode"], "sdtm-reviewer");
    }

    #[tokio::test]
    async fn a_refused_attempt_read_is_403() {
        let service = MockAgentMissionService {
            get_attempt_err: Some(AgentApiError::Forbidden),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/attempts/66666666-7777-8888-9999-000000000000",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::FORBIDDEN);
        assert_eq!(body["code"], "forbidden");
    }

    #[tokio::test]
    async fn a_missing_attempt_read_is_404() {
        let service = MockAgentMissionService {
            get_attempt_err: Some(AgentApiError::NotFound),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/attempts/66666666-7777-8888-9999-000000000000",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::NOT_FOUND);
        assert_eq!(body["code"], "not_found");
    }

    #[tokio::test]
    async fn list_agent_mission_attempts_returns_200_with_the_attempts() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "GET",
                "/api/agent/agent-missions/by-mission/11111111-2222-3333-4444-555555555555/attempts",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::OK);
        assert_eq!(body["attempts"][0]["customAgentCode"], "sdtm-reviewer");
    }

    #[tokio::test]
    async fn delete_agent_mission_attempt_returns_204() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "DELETE",
                "/api/agent/agent-missions/attempts/66666666-7777-8888-9999-000000000000",
                None,
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::NO_CONTENT);
    }

    #[tokio::test]
    async fn a_refused_attempt_removal_is_403() {
        let service = MockAgentMissionService {
            delete_attempt_err: Some(AgentApiError::Forbidden),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "DELETE",
                "/api/agent/agent-missions/attempts/66666666-7777-8888-9999-000000000000",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::FORBIDDEN);
        assert_eq!(body["code"], "forbidden");
    }

    #[tokio::test]
    async fn a_missing_attempt_removal_is_404() {
        let service = MockAgentMissionService {
            delete_attempt_err: Some(AgentApiError::NotFound),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "DELETE",
                "/api/agent/agent-missions/attempts/66666666-7777-8888-9999-000000000000",
                None,
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::NOT_FOUND);
    }

    #[tokio::test]
    async fn update_agent_mission_summary_returns_200_with_the_agent_mission() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "PATCH",
                "/api/agent/agent-missions/11111111-2222-3333-4444-555555555555/summary",
                Some(serde_json::json!({ "missionSummary": "Wrote the programs." })),
            ))
            .await
            .unwrap();

        let (status, _body) = read_json(response).await;

        assert_eq!(status, AxStatus::OK);
    }

    #[tokio::test]
    async fn a_refused_summary_write_is_403() {
        let service = MockAgentMissionService {
            update_summary_err: Some(AgentApiError::Forbidden),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "PATCH",
                "/api/agent/agent-missions/11111111-2222-3333-4444-555555555555/summary",
                Some(serde_json::json!({ "missionSummary": "Wrote the programs." })),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::FORBIDDEN);
        assert_eq!(body["code"], "forbidden");
    }

    #[tokio::test]
    async fn a_blank_summary_is_400() {
        let service = MockAgentMissionService {
            update_summary_err: Some(AgentApiError::Validation("the summary is blank".into())),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "PATCH",
                "/api/agent/agent-missions/11111111-2222-3333-4444-555555555555/summary",
                Some(serde_json::json!({ "missionSummary": "" })),
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::BAD_REQUEST);
        assert_eq!(body["code"], "validation_failed");
    }

    #[tokio::test]
    async fn delete_agent_mission_returns_204() {
        let app = app(test_state(MockAgentMissionService::default()));

        let response = app
            .oneshot(authed(
                "DELETE",
                "/api/agent/agent-missions/11111111-2222-3333-4444-555555555555",
                None,
            ))
            .await
            .unwrap();

        assert_eq!(response.status(), AxStatus::NO_CONTENT);
    }

    #[tokio::test]
    async fn a_refused_withdrawal_is_403() {
        let service = MockAgentMissionService {
            delete_mission_err: Some(AgentApiError::Forbidden),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "DELETE",
                "/api/agent/agent-missions/11111111-2222-3333-4444-555555555555",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::FORBIDDEN);
        assert_eq!(body["code"], "forbidden");
    }

    #[tokio::test]
    async fn a_missing_agent_mission_withdrawal_is_404() {
        let service = MockAgentMissionService {
            delete_mission_err: Some(AgentApiError::NotFound),
            ..Default::default()
        };
        let app = app(test_state(service));

        let response = app
            .oneshot(authed(
                "DELETE",
                "/api/agent/agent-missions/11111111-2222-3333-4444-555555555555",
                None,
            ))
            .await
            .unwrap();

        let (status, body) = read_json(response).await;

        assert_eq!(status, AxStatus::NOT_FOUND);
        assert_eq!(body["code"], "not_found");
    }
}
