//! The command that tells the frontend which tools this build of the
//! desktop implements.
//!
//! The desktop knows its own tools — their codes and their descriptions —
//! and that knowledge is in Rust. The registered tool's page offers those
//! codes as suggestions, and both tables mark the rows this build
//! implements, so that an administrator is not left typing the codes the
//! desktop answers to from memory.
//!
//! The command is read-only in the strongest sense: it holds no client
//! and takes no state, so there is nothing it could send. The desktop
//! never registers a tool with the server — the register is filled in by
//! hand.

use serde::{Deserialize, Serialize};

use crate::agent::tools::{self, ToolDescriptor};
use crate::http::dto::ApiError;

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
pub async fn list_local_agent_tools() -> Result<Vec<LocalAgentTool>, ApiError> {
    list_local_agent_tools_impl()
}

/// The catalogue, without the command's shell around it.
pub fn list_local_agent_tools_impl() -> Result<Vec<LocalAgentTool>, ApiError> {
    Ok(tools::catalogue().into_iter().map(tool).collect())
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
    use super::*;
    use crate::commands::test_support::assert_invoke_keys;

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

    #[test]
    fn the_command_answers_with_the_sixteen_codes_the_desktop_implements() {
        let tools = list_local_agent_tools_impl().expect("the catalogue is listed");

        let codes: Vec<&str> = tools.iter().map(|tool| tool.code.as_str()).collect();
        assert_eq!(
            codes,
            vec![
                "list_projects",
                "list_missions_by_project",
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
        for tool in list_local_agent_tools_impl().expect("the catalogue is listed") {
            assert!(
                !tool.description.trim().is_empty(),
                "{} carries no description",
                tool.code
            );
        }
    }

    #[test]
    fn the_command_writes_nothing_to_the_server() {
        // The command holds no client and takes no state, so there is
        // nothing it could send. The test reads the module's own source
        // for the same reason the invoke-key test does. The names are
        // built at run time so that the test's own text does not hold
        // the very names it is looking for.
        let source = include_str!("local_tool.rs");
        let state_type = ["Shared", "AppState"].concat();
        let client_type = ["Http", "Client"].concat();
        assert!(
            !source.contains(&state_type),
            "the command takes the shared state"
        );
        assert!(
            !source.contains(&client_type),
            "the command reaches for the server"
        );
    }
}
