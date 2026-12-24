//! The general tool wrapper, the tools the agent ships with, and the
//! repository of them.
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
//! The tools this ships **read and write**: they list the projects and
//! a project's missions, they read a project, and they put people on a
//! mission and take them off it. A tool that writes says so in its own
//! description, so the model is not misled about what it is about to
//! change.
//!
//! The mission-kind and mission-role arguments are taken as the wire's
//! own string form, so a value the model invents is rejected by the
//! command's existing parse rather than by a schema the model cannot
//! satisfy.
//!
//! The authority does not move with the tool. A tool's call is made
//! under the signed-in user's own standing, so a write the server
//! refuses to that user is refused to the model too.
//!
//! The CRF's tools live in [`crf`], beside this module.
//!
//! A tool's failure reaches the model as a plain message. The detail
//! behind it stays in the log.

pub mod crf;

use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;

use agent_runner::{ToolFailure, ToolSpec};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde::Serialize;
use serde_json::{json, Value};

use crate::commands::mission::{
    add_assignee_impl, list_missions_by_project_impl, parse_role, remove_assignee_impl,
};
use crate::commands::project::{get_project_by_code_impl, list_projects_impl};
use crate::http::dto::ApiError;
use crate::http::mission::{AssigneeDataArg, AssigneeViewResponse, MissionViewResponse};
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

/// The arguments of the tool that reads a project.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetProjectArguments {
    /// The code of the project that is read.
    pub code: String,
}

/// The arguments of the tool that puts a person on a mission.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddAssigneeArguments {
    /// The identifier of the mission the person is put on.
    pub mission_id: i64,
    /// The code of the person who is put on it.
    pub user_code: String,
    /// The role the person holds on the mission, in the wire's own string
    /// form: `dev` or `qc`.
    pub role: String,
}

/// The arguments of the tool that takes a person off a mission.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveAssigneeArguments {
    /// The identifier of the mission the person is taken off.
    pub mission_id: i64,
    /// The identifier of the assignee that is taken off it.
    pub assignee_id: i64,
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

/// The tool that reads a project.
const GET_PROJECT_BY_CODE: ToolDescriptor = ToolDescriptor {
    code: "get_project_by_code",
    description: "Read a project by its code: its description and its members — the people who \
                  may be put on its missions, and the code each of them is called by. \
                  Read-only — it changes nothing.",
};

/// The tool that puts a person on a mission.
const ADD_ASSIGNEE: ToolDescriptor = ToolDescriptor {
    code: "add_assignee",
    description: "Put a person on a mission, in the dev or the qc role. It changes the \
                  mission's people. The mission's identifier comes from \
                  list_missions_by_project, and the person's code from get_project_by_code.",
};

/// The tool that takes a person off a mission.
const REMOVE_ASSIGNEE: ToolDescriptor = ToolDescriptor {
    code: "remove_assignee",
    description: "Take a person off a mission. It changes the mission's people. The \
                  assignee's identifier comes from list_missions_by_project, which lists the \
                  people on the mission and their identifiers.",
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

/// The tool that reads a project.
pub fn get_project_by_code(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<GetProjectArguments, ProjectViewResponse, _, _>(
        GET_PROJECT_BY_CODE.code,
        GET_PROJECT_BY_CODE.description,
        json!({
            "type": "object",
            "properties": {
                "code": {
                    "type": "string",
                    "description": "The code of the project that is read."
                }
            },
            "required": ["code"]
        }),
        move |arguments: GetProjectArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                get_project_by_code_impl(app_state.as_ref(), &request, arguments.code)
                    .await
                    .map_err(|error| failure("reading the project", &error))
            }
        },
    )
}

/// The tool that puts a person on a mission.
pub fn add_assignee(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<AddAssigneeArguments, AssigneeViewResponse, _, _>(
        ADD_ASSIGNEE.code,
        ADD_ASSIGNEE.description,
        json!({
            "type": "object",
            "properties": {
                "missionId": {
                    "type": "integer",
                    "description": "The identifier of the mission the person is put on."
                },
                "userCode": {
                    "type": "string",
                    "description": "The code of the person who is put on the mission."
                },
                "role": {
                    "type": "string",
                    "description": "The role the person holds on the mission: dev or qc."
                }
            },
            "required": ["missionId", "userCode", "role"]
        }),
        move |arguments: AddAssigneeArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                // The role is the wire's own string form, so a value the
                // model invents is refused by the command's own parse.
                let role = parse_role(&arguments.role)
                    .map_err(|error| failure("putting the person on the mission", &error))?;
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                add_assignee_impl(
                    app_state.as_ref(),
                    &request,
                    arguments.mission_id,
                    AssigneeDataArg {
                        user_code: arguments.user_code,
                        role,
                    },
                )
                .await
                .map_err(|error| failure("putting the person on the mission", &error))
            }
        },
    )
}

/// The tool that takes a person off a mission.
pub fn remove_assignee(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<RemoveAssigneeArguments, (), _, _>(
        REMOVE_ASSIGNEE.code,
        REMOVE_ASSIGNEE.description,
        json!({
            "type": "object",
            "properties": {
                "missionId": {
                    "type": "integer",
                    "description": "The identifier of the mission the person is taken off."
                },
                "assigneeId": {
                    "type": "integer",
                    "description": "The identifier of the assignee that is taken off it."
                }
            },
            "required": ["missionId", "assigneeId"]
        }),
        move |arguments: RemoveAssigneeArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                remove_assignee_impl(
                    app_state.as_ref(),
                    &request,
                    arguments.mission_id,
                    arguments.assignee_id,
                )
                .await
                .map_err(|error| failure("taking the person off the mission", &error))
            }
        },
    )
}

/// Every tool this build of the desktop implements.
///
/// The repository is what the application shows: the codes a custom agent
/// may name and the descriptions an administrator reads. It is read from
/// the tools themselves, so it cannot drift from them.
pub fn entries(app_state: Arc<SharedAppState>) -> Vec<(ToolDescriptor, ToolSpec)> {
    let mut all = vec![
        (LIST_PROJECTS, list_projects(Arc::clone(&app_state))),
        (
            LIST_MISSIONS_BY_PROJECT,
            list_missions_by_project(Arc::clone(&app_state)),
        ),
        (
            GET_PROJECT_BY_CODE,
            get_project_by_code(Arc::clone(&app_state)),
        ),
        (ADD_ASSIGNEE, add_assignee(Arc::clone(&app_state))),
        (REMOVE_ASSIGNEE, remove_assignee(Arc::clone(&app_state))),
    ];
    all.extend(crf::entries(app_state));
    all
}

/// The desktop's tools: the map the model may be offered.
///
/// A tool's code names it, and its value is the tool itself. The
/// catalogue — the codes and the descriptions the application shows an
/// administrator — is read from this map, so the two cannot drift: a code
/// the catalogue shows is a code the model may call.
///
/// The map is built from the state's tools, because a tool's body closes
/// over the state it runs in.
pub struct ToolRepository {
    /// The tools, by the code the model calls each one by.
    tools: HashMap<String, ToolEntry>,
    /// The codes, in the order the desktop declares them.
    order: Vec<String>,
}

/// One tool in the repository: what the application shows of it, and what
/// the model calls.
struct ToolEntry {
    /// The tool's code and description, written once.
    declaration: ToolDescriptor,
    /// The tool itself.
    spec: ToolSpec,
}

impl ToolRepository {
    /// The tools this build implements, in the order they are declared.
    pub fn all(&self) -> Vec<ToolSpec> {
        self.order
            .iter()
            .filter_map(|code| self.tools.get(code))
            .map(|entry| entry.spec.clone())
            .collect()
    }

    /// The tool the code names, if the repository holds it.
    pub fn get(&self, code: &str) -> Option<&ToolSpec> {
        self.tools.get(code).map(|entry| &entry.spec)
    }

    /// The tools the codes name.
    ///
    /// A code the repository does not hold is **ignored**, and the miss is
    /// logged. The custom agent's names are not the server's to
    /// validate — the server holds no catalogue it could check them
    /// against — and one stale name must not cost the whole run.
    pub fn for_codes(&self, codes: &[String]) -> Vec<ToolSpec> {
        let mut tools = Vec::with_capacity(codes.len());
        for code in codes {
            match self.get(code) {
                Some(spec) => tools.push(spec.clone()),
                None => tracing::warn!(
                    tool = %code,
                    "the custom agent names a tool this build does not have"
                ),
            }
        }
        tools
    }

    /// The codes and descriptions the application shows an administrator.
    pub fn catalogue(&self) -> Vec<ToolDescriptor> {
        self.order
            .iter()
            .filter_map(|code| self.tools.get(code))
            .map(|entry| entry.declaration)
            .collect()
    }
}

/// The desktop's tools, as a map the model may be offered.
pub fn repository(app_state: Arc<SharedAppState>) -> ToolRepository {
    let mut tools = HashMap::new();
    let mut order = Vec::new();

    for (declaration, spec) in entries(app_state) {
        let code = declaration.code.to_owned();
        if !tools.contains_key(&code) {
            order.push(code.clone());
        }
        tools.insert(code, ToolEntry { declaration, spec });
    }

    ToolRepository { tools, order }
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
    use wiremock::matchers::{body_json, method, path};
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
    fn the_repository_holds_every_tool_the_desktop_implements() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state("http://localhost:1", &temp));

        let repository = repository(Arc::clone(&state));

        let codes: Vec<&str> = repository
            .catalogue()
            .iter()
            .map(|descriptor| descriptor.code)
            .collect();

        assert_eq!(codes.len(), 19);
        assert!(codes.contains(&"list_projects"));
        assert!(codes.contains(&"list_missions_by_project"));
        assert!(codes.contains(&"get_crf_form_details"));
        assert!(codes.contains(&"add_assignee"));
        assert!(codes.contains(&"remove_assignee"));
        assert!(codes.contains(&"get_project_by_code"));
    }

    /// The project the server would send.
    fn project_body() -> Value {
        json!({
            "id": 1,
            "code": "AEGIS-1",
            "description": "the first study",
            "configurations": {
                "language": "en",
                "tags": [],
                "sdtmig": null,
                "sdtmTerminology": null
            },
            "members": {
                "leaders": [{ "code": "alice", "name": "Alice" }],
                "workers": [{ "code": "bob", "name": "Bob" }]
            },
            "unblindMembers": { "leaders": [], "workers": [] },
            "active": true,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        })
    }

    /// The assignee the server would send.
    fn assignee_body() -> Value {
        json!({
            "id": 100,
            "userCode": "alice",
            "role": "dev",
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        })
    }

    #[test]
    fn the_tools_that_write_say_so_in_their_own_description() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state("http://localhost:1", &temp));

        for tool in [add_assignee(state.clone()), remove_assignee(state.clone())] {
            assert!(
                tool.description.contains("It changes"),
                "the model is not told the tool changes anything: {}",
                tool.description
            );
        }
    }

    /// Every tool says plainly whether it changes anything.
    ///
    /// The model decides what to call by what the description says, and a
    /// tool that writes must not read as one that does not.
    #[test]
    fn every_tool_says_plainly_whether_it_changes_anything() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state("http://localhost:1", &temp));

        for descriptor in repository(Arc::clone(&state)).catalogue() {
            let read_only = descriptor.description.contains("Read-only");
            let writes = descriptor.description.contains("It changes");
            assert!(
                read_only ^ writes,
                "{} does not say plainly whether it changes anything: {}",
                descriptor.code,
                descriptor.description
            );
        }
    }

    #[tokio::test]
    async fn the_assignee_tool_adds_a_person_to_a_mission() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/mission/10/assignee"))
            .and(body_json(json!({ "userCode": "alice", "role": "dev" })))
            .respond_with(ResponseTemplate::new(200).set_body_json(assignee_body()))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tool = add_assignee(state);
        let output = (tool.handler)(json!({
            "missionId": 10,
            "userCode": "alice",
            "role": "dev"
        }))
        .await
        .expect("the tool succeeds");

        assert_eq!(output["id"], json!(100));
        assert_eq!(output["userCode"], json!("alice"));
        assert_eq!(output["role"], json!("dev"));
    }

    #[tokio::test]
    async fn the_remove_assignee_tool_removes_a_person_from_a_mission() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/mission/10/assignee/100"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tool = remove_assignee(state);
        let output = (tool.handler)(json!({ "missionId": 10, "assigneeId": 100 }))
            .await
            .expect("the tool succeeds");

        assert!(output.is_null());
    }

    #[tokio::test]
    async fn the_project_tool_answers_the_project_with_its_members() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/project/AEGIS-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(project_body()))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tool = get_project_by_code(state);
        let output = (tool.handler)(json!({ "code": "AEGIS-1" }))
            .await
            .expect("the tool succeeds");

        // The people who may be assigned are on the project, and this is
        // the only tool that says so.
        assert_eq!(output["code"], json!("AEGIS-1"));
        assert_eq!(output["members"]["leaders"][0]["code"], json!("alice"));
        assert_eq!(output["members"]["workers"][0]["name"], json!("Bob"));
    }

    #[tokio::test]
    async fn a_write_the_server_refuses_reaches_the_model_as_a_plain_message() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/mission/10/assignee"))
            .respond_with(ResponseTemplate::new(403).set_body_json(json!({
                "code": "forbidden",
                "message": "the caller does not lead the project"
            })))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tool = add_assignee(state);
        let failure = (tool.handler)(json!({
            "missionId": 10,
            "userCode": "alice",
            "role": "dev"
        }))
        .await
        .expect_err("the write is refused");

        assert!(
            failure.message.contains("could not be completed"),
            "the model is not told the write failed: {}",
            failure.message
        );
    }

    #[test]
    fn the_catalogue_is_read_from_the_repository() {
        // A code the catalogue shows is a code the repository holds, and
        // the tool the repository holds under it is the tool the
        // catalogue describes. The two are read from one place, so they
        // cannot drift.
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state("http://localhost:1", &temp));

        let repository = repository(Arc::clone(&state));

        for descriptor in repository.catalogue() {
            let tool = repository
                .get(descriptor.code)
                .unwrap_or_else(|| panic!("the repository holds {}", descriptor.code));
            assert_eq!(tool.name, descriptor.code);
            assert_eq!(tool.description, descriptor.description);
        }
    }

    #[test]
    fn the_repository_offers_the_tools_in_the_order_they_are_declared() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state("http://localhost:1", &temp));

        let repository = repository(Arc::clone(&state));

        let all = repository.all();
        let offered: Vec<&str> = all.iter().map(|tool| tool.name.as_str()).collect();
        let catalogued: Vec<&str> = repository
            .catalogue()
            .iter()
            .map(|descriptor| descriptor.code)
            .collect();

        assert_eq!(offered, catalogued);
    }
}
