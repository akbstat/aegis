//! The general tool wrapper, the tools the agent ships with, and the
//! catalogue of them.
//!
//! The wrapper is general: it turns any function with the shape of a
//! command implementation into a tool the model can call. It takes the
//! tool's name, the description the model reads, the JSON schema of its
//! arguments and a closure; the closure is where the command
//! implementation is called. The wrapper deserializes the model's JSON
//! arguments into the argument type, calls the closure, and serializes
//! the answer into the model's JSON. It produces the runner's
//! [`ToolSpec`], so the desktop never names a provider type.
//!
//! The tools this ships are **read-only**: they list the projects, and
//! they list a project's missions. The mission-kind argument is
//! taken as the wire's own string form, so a value the model invents
//! is rejected by the command's existing parse rather than by a schema
//! the model cannot satisfy.
//!
//! The CRF's tools live in [`crf`], beside this module.
//!
//! A tool's failure reaches the model as a plain message. The detail
//! behind it stays in the log.

pub mod crf;

use std::future::Future;
use std::sync::Arc;

use agent_runner::{ToolFailure, ToolSpec};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde::Serialize;
use serde_json::{json, Value};

use crate::commands::mission::list_missions_by_project_impl;
use crate::commands::project::list_projects_impl;
use crate::http::dto::ApiError;
use crate::http::mission::MissionViewResponse;
use crate::http::project::ProjectViewResponse;
use crate::state::{Caller, RequestContext, SharedAppState};

/// A tool's code and description, written once.
///
/// The code is the name the model calls the tool by, and the string a
/// custom agent names when it says the agent may call it. The
/// description is what the model reads to decide whether to call the
/// tool. Both are written here, once, so that the catalogue the
/// application shows and the tool the model calls cannot drift apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolDescriptor {
    pub code: &'static str,
    pub description: &'static str,
}

/// The arguments of a tool that takes none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub struct NoArguments {}

/// The arguments of the tool that lists a project's missions.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListMissionsArguments {
    /// The code of the project whose missions are listed.
    pub project_code: String,
    /// The mission kind to narrow the list to, in the wire's own string
    /// form. `None` lists every kind.
    #[serde(default)]
    pub kind: Option<String>,
}

/// The general tool wrapper.
///
/// It takes the tool's name, the description the model reads, the JSON
/// schema of its arguments and a closure. The closure is where a
/// command implementation is called.
pub fn tool<A, R, F, Fut>(
    name: impl Into<String>,
    description: impl Into<String>,
    parameters: Value,
    call: F,
) -> ToolSpec
where
    A: DeserializeOwned + Send + 'static,
    R: Serialize + Send + 'static,
    F: Fn(A) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<R, ToolFailure>> + Send + 'static,
{
    // The runner owns the handler for the length of the turn, so the
    // closure has to own what it calls: the call is shared, and the
    // handler takes a share of it.
    let call = Arc::new(call);
    ToolSpec::new(name, description, parameters, move |arguments: Value| {
        let call = Arc::clone(&call);
        async move {
            let arguments: A = serde_json::from_value(arguments).map_err(|error| {
                ToolFailure::new(format!("the arguments did not fit the tool: {error}"))
            })?;
            let answer = call(arguments).await?;
            serde_json::to_value(answer).map_err(|error| {
                ToolFailure::new(format!("the tool's answer could not be read: {error}"))
            })
        }
    })
}

/// The tool that lists the projects in the workspace.
const LIST_PROJECTS: ToolDescriptor = ToolDescriptor {
    code: "list_projects",
    description: "List the projects in the workspace: each project's code, description and \
                  language. Read-only — it changes nothing.",
};

/// The tool that lists a project's missions.
const LIST_MISSIONS_BY_PROJECT: ToolDescriptor = ToolDescriptor {
    code: "list_missions_by_project",
    description: "List a project's missions — the work outstanding on it. Narrow the list with \
                  the optional mission kind. Read-only — it changes nothing.",
};

/// The tool that lists the projects in the workspace.
pub fn list_projects(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<NoArguments, Vec<ProjectViewResponse>, _, _>(
        LIST_PROJECTS.code,
        LIST_PROJECTS.description,
        json!({ "type": "object", "properties": {} }),
        move |_arguments: NoArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                list_projects_impl(app_state.as_ref(), &request)
                    .await
                    .map_err(|error| failure("listing the projects", &error))
            }
        },
    )
}

/// The tool that lists a project's missions.
pub fn list_missions_by_project(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<ListMissionsArguments, Vec<MissionViewResponse>, _, _>(
        LIST_MISSIONS_BY_PROJECT.code,
        LIST_MISSIONS_BY_PROJECT.description,
        json!({
            "type": "object",
            "properties": {
                "projectCode": {
                    "type": "string",
                    "description": "The code of the project whose missions are listed."
                },
                "kind": {
                    "type": "string",
                    "description": "The mission kind to narrow the list to: crf, sdtm, \
                                    adam or tfl. Leave it out for every kind."
                }
            },
            "required": ["projectCode"]
        }),
        move |arguments: ListMissionsArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                list_missions_by_project_impl(
                    app_state.as_ref(),
                    &request,
                    arguments.project_code,
                    arguments.kind,
                )
                .await
                .map_err(|error| failure("listing the project's missions", &error))
            }
        },
    )
}

/// Every tool this build of the desktop implements.
///
/// The catalogue is what the application shows: the codes a custom agent
/// may name and the descriptions an administrator reads. It is built
/// from the same descriptors the tools are built from, so it cannot
/// drift from them.
pub fn catalogue() -> Vec<ToolDescriptor> {
    let mut all = vec![LIST_PROJECTS, LIST_MISSIONS_BY_PROJECT];
    all.extend(crf::catalogue());
    all
}

/// The message the model reads when a tool fails.
///
/// A validation failure is the model's own doing, so it is told what was
/// wrong with it. A transport failure is not: the model is told plainly
/// that the tool could not run, and the detail stays in the log.
pub(super) fn failure(what: &str, error: &ApiError) -> ToolFailure {
    tracing::error!(error = %error, "the tool failed: {what}");
    match error {
        ApiError::Parse { message } => ToolFailure::new(format!("{what} was refused: {message}")),
        _ => ToolFailure::new(format!("{what} could not be completed")),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use logging_utils::{
        init_tracing, LogSender, LogSubmitter, LogSubmitterConfig, LoggingConfig, SubmitterError,
        TraceIdGenerator,
    };
    use serde_json::json;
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

    /// The projects the server would send.
    fn projects_body() -> Value {
        json!({
            "projects": [{
                "id": 1,
                "code": "AEGIS-1",
                "description": "the first study",
                "configurations": {
                    "language": "en",
                    "tags": [],
                    "sdtmig": null,
                    "sdtmTerminology": null
                },
                "members": {"leaders": [], "workers": []},
                "unblindMembers": {"leaders": [], "workers": []},
                "active": true,
                "createdAt": "2026-01-01T00:00:00Z",
                "updatedAt": "2026-01-01T00:00:00Z"
            }]
        })
    }

    /// The missions the server would send.
    fn missions_body() -> Value {
        json!({
            "missions": [{
                "id": 10,
                "projectCode": "AEGIS-1",
                "missionKind": "crf",
                "missionCode": "CRF-1",
                "assignees": [],
                "createdAt": "2026-01-01T00:00:00Z",
                "updatedAt": "2026-01-01T00:00:00Z"
            }]
        })
    }

    #[tokio::test]
    async fn the_wrapper_deserializes_the_arguments_and_serializes_the_answer() {
        let tool = tool::<ListMissionsArguments, String, _, _>(
            "echo",
            "Echo the project code back.",
            json!({ "type": "object" }),
            |arguments: ListMissionsArguments| async move { Ok(arguments.project_code) },
        );

        let output = (tool.handler)(json!({ "projectCode": "AEGIS-1" }))
            .await
            .expect("the tool succeeds");

        assert_eq!(output, json!("AEGIS-1"));
    }

    #[tokio::test]
    async fn arguments_that_do_not_fit_the_tool_reach_the_model_as_a_message() {
        let tool = tool::<ListMissionsArguments, String, _, _>(
            "echo",
            "Echo the project code back.",
            json!({ "type": "object" }),
            |arguments: ListMissionsArguments| async move { Ok(arguments.project_code) },
        );

        let failure = (tool.handler)(json!({}))
            .await
            .expect_err("the arguments do not fit");

        assert!(
            failure.message.contains("arguments"),
            "the model is not told what was wrong: {}",
            failure.message
        );
    }

    #[test]
    fn the_projects_tool_is_read_only_and_takes_no_arguments() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state("http://localhost:1", &temp));

        let tool = list_projects(state);

        assert_eq!(tool.name, "list_projects");
        assert!(
            tool.description.to_lowercase().contains("read-only"),
            "the model is not told the tool is read-only: {}",
            tool.description
        );
        assert_eq!(tool.parameters["properties"], json!({}));
    }

    #[test]
    fn the_missions_tool_asks_for_the_project_code_and_offers_the_kind() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state("http://localhost:1", &temp));

        let tool = list_missions_by_project(state);

        assert_eq!(tool.name, "list_missions_by_project");
        assert!(
            tool.description.to_lowercase().contains("read-only"),
            "the model is not told the tool is read-only: {}",
            tool.description
        );
        assert_eq!(tool.parameters["required"], json!(["projectCode"]));
        assert!(tool.parameters["properties"]["kind"].is_object());
        // The kind is the wire's own string form: the schema does not
        // narrow it, so an invented value is refused by the command's
        // own parse rather than by a schema the model cannot satisfy.
        assert!(tool.parameters["properties"]["kind"]["enum"].is_null());
    }

    #[tokio::test]
    async fn the_projects_tool_lists_the_projects() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/project"))
            .respond_with(ResponseTemplate::new(200).set_body_json(projects_body()))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tool = list_projects(state);
        let output = (tool.handler)(json!({})).await.expect("the tool succeeds");

        let projects = output.as_array().expect("the answer is a list");
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0]["code"], "AEGIS-1");
    }

    #[tokio::test]
    async fn the_missions_tool_lists_the_projects_missions() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/mission/by-project/AEGIS-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(missions_body()))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tool = list_missions_by_project(state);
        let output = (tool.handler)(json!({ "projectCode": "AEGIS-1" }))
            .await
            .expect("the tool succeeds");

        let missions = output.as_array().expect("the answer is a list");
        assert_eq!(missions.len(), 1);
        assert_eq!(missions[0]["missionCode"], "CRF-1");
    }

    #[tokio::test]
    async fn a_mission_kind_the_model_invents_is_refused_by_the_commands_own_parse() {
        let server = MockServer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tool = list_missions_by_project(state);
        let failure = (tool.handler)(json!({ "projectCode": "AEGIS-1", "kind": "nonsense" }))
            .await
            .expect_err("the kind is refused");

        assert!(
            failure.message.contains("nonsense"),
            "the model is not told which kind was refused: {}",
            failure.message
        );
    }

    #[tokio::test]
    async fn a_tool_that_fails_reaches_the_model_as_a_plain_message() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/project"))
            .respond_with(ResponseTemplate::new(500).set_body_string("internal boom"))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tool = list_projects(state);
        let failure = (tool.handler)(json!({})).await.expect_err("the tool fails");

        assert_eq!(
            failure.message,
            "listing the projects could not be completed"
        );
        assert!(
            !failure.message.contains("internal boom"),
            "the transport error's detail reached the model: {}",
            failure.message
        );
    }

    #[test]
    fn the_catalogue_names_every_tool_the_desktop_implements() {
        let codes: Vec<&str> = catalogue()
            .iter()
            .map(|descriptor| descriptor.code)
            .collect();

        assert_eq!(codes.len(), 16);
        assert!(codes.contains(&"list_projects"));
        assert!(codes.contains(&"list_missions_by_project"));
        assert!(codes.contains(&"get_crf_form_details"));
    }
}
