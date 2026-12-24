//! The command that tells the frontend which tools this build of the
//! desktop implements.
//!
//! The desktop knows its own tools — their codes and their descriptions —
//! and that knowledge is in Rust. The registered tool's page offers those
//! codes as suggestions, and both tables mark the rows this build
//! implements, so that an administrator is not left typing the codes the
//! desktop answers to from memory.
//!
//! The codes are read from the desktop's own tool repository, so the list
//! an administrator is shown and the list the model is offered cannot
//! disagree.
//!
//! The command is read-only: it asks the repository for the catalogue and
//! returns it, and nothing else. The desktop never registers a tool with
//! the server — the register is filled in by hand.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::agent::tools::{self, ToolDescriptor};
use crate::http::dto::ApiError;
use crate::state::SharedAppState;

/// One tool this build of the desktop implements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalAgentTool {
    /// The code the model calls the tool by, and the string a custom
    /// agent names when it says the agent may call it.
    pub code: String,
    /// The description the model reads to decide whether to call it.
    pub description: String,
}

/// Every tool this build of the desktop implements.
#[tauri::command]
pub async fn list_local_agent_tools(
    app_state: tauri::State<'_, SharedAppState>,
) -> Result<Vec<LocalAgentTool>, ApiError> {
    list_local_agent_tools_impl(app_state.inner())
}

/// The catalogue, without the command's shell around it.
pub fn list_local_agent_tools_impl(
    app_state: &SharedAppState,
) -> Result<Vec<LocalAgentTool>, ApiError> {
    let repository = tools::repository(Arc::new(app_state.clone()));
    Ok(repository.catalogue().into_iter().map(tool).collect())
}

/// One descriptor, as the frontend reads it.
fn tool(descriptor: ToolDescriptor) -> LocalAgentTool {
    LocalAgentTool {
        code: descriptor.code.to_owned(),
        description: descriptor.description.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use logging_utils::{
        init_tracing, LogSender, LogSubmitter, LogSubmitterConfig, LoggingConfig, SubmitterError,
        TraceIdGenerator,
    };
    use wiremock::MockServer;

    use super::*;
    use crate::commands::test_support::assert_invoke_keys;
    use crate::http::client::{HttpClient, MemoryStore};

    /// The invoke payload keys each command expects.
    const EXPECTED_INVOKE_KEYS: &[(&str, &[&str])] = &[("list_local_agent_tools", &[])];

    /// This test extracts the parameter names from the command signatures
    /// in this very file and checks them against
    /// [`EXPECTED_INVOKE_KEYS`], so renaming a Rust parameter breaks here
    /// instead of at runtime.
    #[test]
    fn invoke_keys_match_the_documented_shape() {
        assert_invoke_keys(include_str!("local_tool.rs"), EXPECTED_INVOKE_KEYS);
    }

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

    #[test]
    fn the_command_answers_with_the_nineteen_codes_the_desktop_implements() {
        let temp = tempfile::tempdir().unwrap();
        let state = app_state("http://localhost:1", &temp);

        let tools = list_local_agent_tools_impl(&state).expect("the catalogue is listed");

        let codes: Vec<&str> = tools.iter().map(|tool| tool.code.as_str()).collect();
        assert_eq!(
            codes,
            vec![
                "list_projects",
                "list_missions_by_project",
                "get_project_by_code",
                "add_assignee",
                "remove_assignee",
                "create_crf_domain_annotation",
                "list_crf_domain_annotations_by_form",
                "update_crf_domain_annotation",
                "delete_crf_domain_annotation",
                "create_crf_annotation",
                "update_crf_annotation",
                "delete_crf_annotation",
                "list_crf_forms_by_version",
                "list_crf_reference_forms",
                "get_crf_form_details",
                "set_crf_form_not_submitted",
                "set_crf_item_not_submitted",
                "set_crf_option_not_submitted",
                "set_crf_unit_not_submitted",
            ]
        );
    }

    #[test]
    fn every_tool_carries_a_description() {
        let temp = tempfile::tempdir().unwrap();
        let state = app_state("http://localhost:1", &temp);

        for tool in list_local_agent_tools_impl(&state).expect("the catalogue is listed") {
            assert!(
                !tool.description.trim().is_empty(),
                "{} carries no description",
                tool.code
            );
        }
    }

    #[tokio::test]
    async fn the_command_writes_nothing_to_the_server() {
        // The catalogue is the desktop's own: the command reads its own
        // code and asks the server nothing. The mock server records the
        // requests it was asked for, and there are none.
        let server = MockServer::start().await;
        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);

        let tools = list_local_agent_tools_impl(&state).expect("the catalogue is listed");

        assert_eq!(tools.len(), 19);
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        assert!(
            requests.is_empty(),
            "the command asked the server for something: {requests:?}"
        );
    }
}
