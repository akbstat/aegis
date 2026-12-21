//! Agent mission HTTP routes.
//!
//! Mounted at `/api/agent-mission` by the top-level router.
//!
//! URL map (mounted at `/api/agent-mission`):
//!
//! - `POST   /`                                create_agent_mission
//! - `GET    /{id}`                            get_agent_mission
//! - `GET    /by-project/{project_code}`       list_agent_missions (?kind= filter)
//! - `GET    /by-nature/{project_code}/{kind}/{mission_code}` get_agent_mission_by_nature
//! - `POST   /by-mission/{id}/attempts`         create_agent_mission_attempt
//! - `GET    /attempts/{attempt_id}`             get_agent_mission_attempt

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::state::AppState;
use crate::transport::http::agent_mission::handlers;

/// Compose every handler under `/`; the caller
/// (`transport::http::router`) is responsible for nesting this under
/// `/api/agent-mission`.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handlers::create_agent_mission))
        .routes(routes!(handlers::get_agent_mission))
        .routes(routes!(handlers::list_agent_missions))
        .routes(routes!(handlers::get_agent_mission_by_nature))
        .routes(routes!(handlers::create_agent_mission_attempt))
        .routes(routes!(handlers::get_agent_mission_attempt))
}
