//! The custom agent a turn runs under.
//!
//! A **custom agent** is the server's record: it is fetched by its code.
//! The desktop never creates one — a custom agent is the admin's to
//! configure — so a turn that names one that is not there is told so,
//! and told who has to configure it.
//!
//! The code names the custom agent and nothing else does, so the code is
//! all a caller has to say. Two callers say it: the agent mission
//! controller, which runs a mission under the agent that kind of mission
//! names, and the chat command, which runs a turn under the agent the
//! page named.

use crate::http::agent::custom_agent::{self, CustomAgentViewResponse};
use crate::http::dto::ApiError;
use crate::state::SharedAppState;

/// The custom agent the code names.
pub async fn resolve(
    app_state: &SharedAppState,
    code: &str,
) -> Result<CustomAgentViewResponse, ApiError> {
    match custom_agent::get_by_code(app_state.http_client(), code).await {
        Ok(agent) => Ok(agent),
        Err(ApiError::Http { status: 404, .. }) => Err(missing(code)),
        Err(error) => Err(error),
    }
}

/// The error a custom agent that is not there is reported with.
///
/// The custom agent is the admin's to configure, and the root's: the
/// desktop does not write one, so the user is told who has to.
pub fn missing(code: &str) -> ApiError {
    ApiError::Http {
        status: 0,
        code: "agent_custom_agent_missing".into(),
        message: format!(
            "the custom agent {code} is not found, and a root or admin user has to configure it"
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use logging_utils::{
        init_tracing, LogSender, LogSubmitter, LogSubmitterConfig, LoggingConfig, SubmitterError,
        TraceIdGenerator,
    };
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::http::client::{HttpClient, MemoryStore};

    /// A sender that throws the batches away.
    #[derive(Debug)]
    struct NullSender;

    #[async_trait::async_trait]
    impl LogSender for NullSender {
        async fn send(
            &self,
            _batch_id: &str,
            _log_entries: Vec<String>,
        ) -> Result<(), SubmitterError> {
            Ok(())
        }
    }

    /// The application state, wired to a base url.
    fn app_state(base_url: &str, temp: &tempfile::TempDir) -> SharedAppState {
        let submitter = LogSubmitter::new(LogSubmitterConfig::new(
            "test".to_owned(),
            Arc::new(NullSender),
            temp.path().join("pending"),
        ))
        .expect("the submitter starts");
        let guard = init_tracing(
            &LoggingConfig {
                log_dir: temp.path().join("logs"),
                file_name_prefix: "aegis-desktop-test.log".to_owned(),
            },
            Vec::new(),
        )
        .expect("the tracing installs");
        SharedAppState::new(
            HttpClient::new(base_url.to_owned(), Arc::new(MemoryStore::default())),
            TraceIdGenerator::new(None),
            submitter,
            guard,
        )
    }

    /// The custom agent the server would send.
    fn agent_body() -> serde_json::Value {
        serde_json::json!({
            "code": "mission-assignor",
            "description": "The agent that staffs a project's missions.",
            "preamble": "You staff the missions.",
            "tools": ["list_missions_by_project", "add_assignee"],
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        })
    }

    #[tokio::test]
    async fn the_custom_agent_is_fetched_by_its_code() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/custom-agents/mission-assignor"))
            .respond_with(ResponseTemplate::new(200).set_body_json(agent_body()))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);

        let agent = resolve(&state, "mission-assignor")
            .await
            .expect("the custom agent is there");

        assert_eq!(agent.code, "mission-assignor");
        assert_eq!(agent.preamble, "You staff the missions.");
        assert_eq!(
            agent.tools,
            vec!["list_missions_by_project", "add_assignee"]
        );
    }

    #[tokio::test]
    async fn a_custom_agent_that_is_not_there_is_refused_and_named() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/custom-agents/mission-assignor"))
            .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
                "code": "not_found",
                "message": "the custom agent is not there"
            })))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);

        let error = resolve(&state, "mission-assignor")
            .await
            .expect_err("the custom agent is refused");

        let ApiError::Http { code, message, .. } = &error else {
            panic!("the error is an http error: {error:?}");
        };
        assert_eq!(code, "agent_custom_agent_missing");
        assert!(
            message.contains("mission-assignor"),
            "the refusal does not name the custom agent: {message}"
        );
        assert!(
            message.contains("root or admin"),
            "the refusal does not say who has to configure it: {message}"
        );
    }
}
