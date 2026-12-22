//! Routes for the agent namespace.
//!
//! Each `routes!` call lists a single handler per HTTP verb. utoipa-axum
//! 0.2 panics if a single `routes!` call receives two handlers that
//! share the same HTTP method, so we split the surface into one call
//! per verb. The resulting `OpenApiRouter<AppState>` is then merged
//! into the API sub-tree in `transport::http::router`.
//!
//! The agent crate's resources each take a segment of their own, and
//! the agent mission is one of them: it keeps its own handlers and its
//! own router, and this router nests them under `agent-missions`, the
//! way the auth namespace nests its user-credential resource.

use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::state::AppState;
use crate::transport::http::agent::agent_mission;
use crate::transport::http::agent::handlers;

/// Compose every handler under `/`; the caller (`transport::http::router`)
/// is responsible for nesting this under `/api/agent`.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        // ---- AgentMission ----
        .nest("/agent-missions", agent_mission::router())
        // ---- Conversation ----
        .routes(routes!(handlers::list_conversations))
        .routes(routes!(handlers::create_conversation))
        .routes(routes!(handlers::get_conversation))
        .routes(routes!(handlers::delete_conversation))
        .routes(routes!(handlers::send_message))
        .routes(routes!(handlers::record_reply))
        .routes(routes!(handlers::fork))
        .routes(routes!(handlers::switch_branch))
        .routes(routes!(handlers::set_system_prompt))
        .routes(routes!(handlers::create_summary))
        // ---- Credential ----
        .routes(routes!(handlers::list_credentials))
        .routes(routes!(handlers::get_active_credential))
        .routes(routes!(handlers::get_credential))
        .routes(routes!(handlers::create_credential))
        .routes(routes!(handlers::update_credential))
        .routes(routes!(handlers::delete_credential))
        .routes(routes!(handlers::activate_credential))
        .routes(routes!(handlers::deactivate_credential))
        // ---- CustomAgent ----
        .routes(routes!(handlers::list_custom_agents))
        .routes(routes!(handlers::get_custom_agent))
        .routes(routes!(handlers::create_custom_agent))
        .routes(routes!(handlers::update_custom_agent))
        .routes(routes!(handlers::delete_custom_agent))
        // ---- RegisteredTool ----
        .routes(routes!(handlers::list_registered_tools))
        .routes(routes!(handlers::get_registered_tool))
        .routes(routes!(handlers::create_registered_tool))
        .routes(routes!(handlers::update_registered_tool))
        .routes(routes!(handlers::delete_registered_tool))
}
