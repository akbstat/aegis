//! Agent mission HTTP routes.
//!
//! Mounted at `/api/agent/agent-missions` by the agent namespace's
//! router.
//!
//! URL map (mounted at `/api/agent/agent-missions`):
//!
//! - `POST   /`                                create_agent_mission
//! - `POST   /batch`                           batch_create_agent_missions
//! - `GET    /{id}`                            get_agent_mission
//! - `GET    /by-project/{project_code}`       list_agent_missions (?kind= filter)
//! - `GET    /by-natural-key/{project_code}/{kind}/{mission_code}` get_agent_mission_by_natural_key
//! - `POST   /by-mission/{id}/attempts`         create_agent_mission_attempt
//! - `GET    /by-mission/{id}/attempts`         list_agent_mission_attempts
//! - `GET    /attempts/{attempt_id}`             get_agent_mission_attempt
//! - `DELETE /attempts/{attempt_id}`             delete_agent_mission_attempt
//! - `PATCH  /{id}/summary`                      update_agent_mission_summary
//! - `DELETE /{id}`                              delete_agent_mission

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::state::AppState;
use crate::transport::http::agent::agent_mission::handlers;

/// Compose every handler under `/`; the caller
/// (`transport::http::agent::router`) is responsible for nesting this
/// under `/api/agent/agent-missions`.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handlers::create_agent_mission))
        .routes(routes!(handlers::batch_create_agent_missions))
        .routes(routes!(handlers::get_agent_mission))
        .routes(routes!(handlers::list_agent_missions))
        .routes(routes!(handlers::get_agent_mission_by_natural_key))
        .routes(routes!(handlers::create_agent_mission_attempt))
        .routes(routes!(handlers::get_agent_mission_attempt))
        .routes(routes!(handlers::list_agent_mission_attempts))
        .routes(routes!(handlers::delete_agent_mission_attempt))
        .routes(routes!(handlers::update_agent_mission_summary))
        .routes(routes!(handlers::delete_agent_mission))
}
