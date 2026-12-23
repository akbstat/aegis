//! Compile-only safety net for the crate's public API.
//!
//! Does no I/O. It names every public item a consumer may rely on —
//! from the **crate root**, so a consumer writes
//! `agent_runner::AgentEvent` and never a provider type — pins the
//! constructor shapes as function pointers, and asserts the trait
//! bounds the desktop relies on.
//!
//! The crate is the seam between the desktop and the model framework,
//! and the desktop is its only consumer: the desktop's own types must
//! not change when the crate's internals are refactored. This file is
//! the net for that — a rename, a moved item or a changed signature
//! breaks `cargo test -p agent-runner` here, rather than at the
//! desktop's call site.

use std::path::Path;

use agent_runner::{
    AgentEvent, Cancellation, Cut, DEFAULT_CONTEXT_WINDOW, DEFAULT_MAX_TURNS, HistoryBuilder,
    HistoryError, ModelConfig, ModelHistory, REPLY_RESERVE_TOKENS, RunError, RunOutcome, RunPart,
    RunResult, Summarization, ToolError, ToolFailure, ToolHandler, ToolSpec, context_window,
    cut_for, fits, reply_reserve, run, summarize, summary_reserve,
};
use serde::Serialize;
use serde_json::{Value, json};

/// Every public type is nameable from the crate root.
///
/// The imports at the top are half the assertion; the functions below
/// are the other half. A type that is renamed, or moved out of the
/// root, fails to compile here rather than at the desktop's call
/// site.
#[test]
fn every_public_type_is_nameable_from_the_crate_root() {
    fn assert_event(_: AgentEvent) {}
    fn assert_history(_: ModelHistory) {}
    fn assert_builder(_: HistoryBuilder) {}
    fn assert_history_error(_: HistoryError) {}
    fn assert_cut(_: Cut) {}
    fn assert_config(_: ModelConfig) {}
    fn assert_tool_spec(_: ToolSpec) {}
    fn assert_tool_failure(_: ToolFailure) {}
    fn assert_tool_error(_: ToolError) {}
    fn assert_outcome(_: RunOutcome) {}
    fn assert_result(_: RunResult) {}
    fn assert_part(_: RunPart) {}
    fn assert_run_error(_: RunError) {}
    fn assert_summarization(_: Summarization) {}

    let _ = (
        assert_event,
        assert_history,
        assert_builder,
        assert_history_error,
        assert_cut,
        assert_config,
        assert_tool_spec,
        assert_tool_failure,
        assert_tool_error,
        assert_outcome,
        assert_result,
        assert_part,
        assert_run_error,
        assert_summarization,
    );
}

/// The builder's chain, pinned.
///
/// The methods are consuming, so a history reads as one chain — the
/// desktop writes `HistoryBuilder::new().preamble(..).user(..)` and
/// then `build()`, and every link of it is a contract.
#[test]
fn the_history_builder_is_a_chain_of_consuming_methods() {
    let _new: fn() -> HistoryBuilder = HistoryBuilder::new;
    let _preamble: fn(HistoryBuilder, String) -> HistoryBuilder = HistoryBuilder::preamble;
    let _summary: fn(HistoryBuilder, String) -> HistoryBuilder = HistoryBuilder::summary;
    let _user: fn(HistoryBuilder, String) -> HistoryBuilder = HistoryBuilder::user;
    let _assistant_text: fn(HistoryBuilder, String) -> HistoryBuilder =
        HistoryBuilder::assistant_text;
    let _assistant_reasoning: fn(HistoryBuilder, String) -> HistoryBuilder =
        HistoryBuilder::assistant_reasoning;
    let _assistant_tool_call: fn(
        HistoryBuilder,
        String,
        String,
        Value,
    ) -> Result<HistoryBuilder, HistoryError> = HistoryBuilder::assistant_tool_call;
    let _tool_result: fn(
        HistoryBuilder,
        String,
        String,
        String,
    ) -> Result<HistoryBuilder, HistoryError> = HistoryBuilder::tool_result;
    let _build: fn(HistoryBuilder) -> ModelHistory = HistoryBuilder::build;
}

/// The builder takes the text a consumer writes.
///
/// The methods take anything that is a string, so a consumer hands it
/// a borrowed literal as readily as an owned one.
#[test]
fn the_builder_accepts_borrowed_text() {
    let history = HistoryBuilder::new()
        .preamble("instructions")
        .summary("what happened before")
        .user("hello")
        .assistant_text("hi")
        .assistant_reasoning("thinking")
        .build();

    assert_eq!(history.groups(), 1);
}

/// The history's own reads, pinned.
///
/// The estimate is what the window is measured against, the group
/// count is what the cut is counted in, and the cut is what the
/// summary is keyed by.
#[test]
fn the_history_reports_its_own_size_and_cut() {
    let _estimate: fn(&ModelHistory) -> u64 = ModelHistory::estimate_tokens;
    let _groups: fn(&ModelHistory) -> usize = ModelHistory::groups;
    let _cut: fn(&ModelHistory, u64) -> Option<Cut> = ModelHistory::cut;
}

/// The window arithmetic, pinned.
///
/// These functions are the crate's answer to "does this request fit",
/// and the desktop keeps its own copy of the same arithmetic — so their
/// shapes are a contract, not an implementation detail.
#[test]
fn the_window_arithmetic_is_pinned() {
    let _context_window: fn(&ModelConfig) -> u64 = context_window;
    let _fits: fn(u64, u64) -> bool = fits;
    let _reply_reserve: fn(u64) -> u64 = reply_reserve;
    let _summary_reserve: fn(u64) -> u64 = summary_reserve;
    let _cut_for: fn(u64, &ModelHistory) -> Option<Cut> = cut_for;
}

/// The run, as the desktop calls it.
///
/// The signature is the contract: the configuration, the history, the
/// tools, the turn id, the sink and the cancellation, in that order —
/// and the outcome the run hands back. The body never runs; the test
/// only pins the shape.
#[allow(dead_code)]
async fn _the_run_is_called_this_way(
    config: &ModelConfig,
    history: &ModelHistory,
    tools: Vec<ToolSpec>,
    turn_id: &str,
) -> Result<RunOutcome, RunError> {
    run(
        config,
        history,
        tools,
        turn_id,
        |_event: AgentEvent| Ok::<(), String>(()),
        never_cancelled(),
    )
    .await
}

/// A cancellation that never fires.
///
/// The desktop owns what a cancellation is; the runner only knows that
/// something asked the run to stop.
fn never_cancelled() -> Cancellation {
    Box::pin(std::future::pending())
}

/// The summarization, as the desktop calls it.
#[allow(dead_code)]
async fn _the_summary_is_requested_this_way(
    config: &ModelConfig,
    history: &ModelHistory,
) -> Result<Option<Summarization>, RunError> {
    summarize(config, history).await
}

/// The trait bounds the desktop relies on.
#[test]
fn the_trait_bounds_the_desktop_relies_on_hold() {
    fn assert_send<T: Send>() {}
    fn assert_clone<T: Clone>() {}
    fn assert_serialize<T: Serialize>() {}
    fn assert_error<E: std::error::Error>() {}

    // The Tauri channel sends the event as JSON, so the event has to
    // be `Serialize`; the desktop clones it when it records the turn.
    assert_serialize::<AgentEvent>();
    assert_clone::<AgentEvent>();
    assert_send::<AgentEvent>();

    // The tool specification is handed to the runner by value, and the
    // model configuration is handed about while a turn runs.
    assert_clone::<ToolSpec>();
    assert_clone::<ModelConfig>();

    // The failures are ordinary errors, so the desktop can turn them
    // into its own.
    assert_error::<ToolFailure>();
    assert_error::<ToolError>();
    assert_error::<HistoryError>();
    assert_error::<RunError>();
}

/// The run can be driven from a spawned task.
#[test]
fn the_run_can_be_driven_from_a_spawned_task() {
    fn assert_send<T: Send>(_: T) {}

    let config = config();
    let history = history();

    // The sink the run takes is `Send`: the desktop moves it into the
    // task that drives the run.
    assert_send(|_event: AgentEvent| Ok::<(), String>(()));

    // And the future the run hands back is `Send` with it.
    let future = run(
        &config,
        &history,
        Vec::new(),
        "turn-1",
        |_event: AgentEvent| Ok::<(), String>(()),
        never_cancelled(),
    );
    assert_send(future);
}

/// The event keeps its members.
///
/// The desktop sends the `started` event and the `failed` event, and
/// the frontend reads the rest: the members' names and their payloads
/// are the wire.
#[test]
fn the_event_keeps_its_members() {
    let _started = AgentEvent::Started {
        conversation_id: "conversation-1".to_owned(),
        turn_id: "turn-1".to_owned(),
    };
    let _text = AgentEvent::TextDelta {
        text: "hello".to_owned(),
    };
    let _reasoning = AgentEvent::ReasoningDelta {
        text: "thinking".to_owned(),
    };
    let _call_started = AgentEvent::ToolCallStarted {
        call_id: "call-1".to_owned(),
        name: "list_projects".to_owned(),
        arguments: json!({ "limit": 10 }),
    };
    let _call_finished = AgentEvent::ToolCallFinished {
        call_id: "call-1".to_owned(),
        name: "list_projects".to_owned(),
        output: "[]".to_owned(),
    };
    let _completed = AgentEvent::Completed {
        turn_id: "turn-1".to_owned(),
    };
    let _failed = AgentEvent::Failed {
        message: "the provider refused".to_owned(),
    };
    let _cancelled = AgentEvent::Cancelled {
        turn_id: "turn-1".to_owned(),
    };
}

/// The outcome, the result and the parts keep their shape.
///
/// These are the parts the desktop writes into the transcript, one for
/// one — so their names and their payloads are a contract.
#[test]
fn the_outcome_keeps_its_shape() {
    let result = RunResult {
        text: "there are none".to_owned(),
        parts: vec![
            RunPart::Text {
                text: "looking".to_owned(),
            },
            RunPart::Reasoning {
                text: "thinking".to_owned(),
            },
            RunPart::ToolCall {
                call_id: "call-1".to_owned(),
                name: "list_projects".to_owned(),
                arguments: json!({}),
            },
            RunPart::ToolResult {
                call_id: "call-1".to_owned(),
                name: "list_projects".to_owned(),
                output: "[]".to_owned(),
            },
        ],
    };

    let _completed = RunOutcome::Completed(result);
    let _failed = RunOutcome::Failed {
        message: "the provider gave up".to_owned(),
        partial: RunResult::default(),
    };
}

/// The summarization keeps its shape.
///
/// The group index is what the desktop turns into the turn id it
/// owns, and the text is what it persists.
#[test]
fn the_summarization_keeps_its_shape() {
    let summarization = Summarization {
        group_index: 1,
        text: "what happened before".to_owned(),
    };

    let _group_index: usize = summarization.group_index;
    let _text: &String = &summarization.text;
}

/// The cut keeps its shape.
///
/// The cut's messages are the provider's own, and no consumer outside
/// this crate reads them — the group index is the contract.
#[test]
fn the_cut_keeps_its_shape() {
    let _group_index: fn(&Cut) -> usize = |cut| cut.group_index;
}

/// The tool specification keeps its shape.
///
/// The desktop writes the name and the description the model reads,
/// the JSON schema of the arguments, and the body — and the body
/// takes the model's JSON arguments and answers with the tool's JSON
/// result, or with the failure the model is told about.
#[test]
fn the_tool_specification_keeps_its_shape() {
    let spec = ToolSpec::new(
        "list_projects",
        "List the projects in the workspace.",
        json!({"type": "object", "properties": {}}),
        |_arguments: Value| async { Ok(json!([])) },
    );

    let _name: &String = &spec.name;
    let _description: &String = &spec.description;
    let _parameters: &Value = &spec.parameters;
    let _handler: &ToolHandler = &spec.handler;

    let handler = spec.handler.clone();
    let answer = futures::executor::block_on(handler(json!({})));
    assert_eq!(answer.expect("the tool succeeds"), json!([]));

    let _failure: fn(String) -> ToolFailure = ToolFailure::new;
    let _invalid_name = ToolError::InvalidName {
        name: String::new(),
        reason: "the name is empty".to_owned(),
    };
}

/// The model configuration keeps its fields.
///
/// The desktop builds one out of the active credential: the api key
/// goes into it and never leaves the Rust process.
#[test]
fn the_model_configuration_keeps_its_fields() {
    let config = ModelConfig {
        base_url: "http://localhost:11434/v1".to_owned(),
        api_key: "sk-test".to_owned(),
        model_id: "qwen3-coder".to_owned(),
        context_window: Some(32_000),
    };

    let _base_url: &String = &config.base_url;
    let _api_key: &String = &config.api_key;
    let _model_id: &String = &config.model_id;
    let _context_window: Option<u32> = config.context_window;
}

/// The constants the crate exports.
#[test]
fn the_constants_are_the_documented_ones() {
    assert_eq!(DEFAULT_CONTEXT_WINDOW, 32_000);
    assert_eq!(REPLY_RESERVE_TOKENS, 4_096);
    assert_eq!(DEFAULT_MAX_TURNS, 100);
}

/// The crate root's re-export block is the whole flat surface.
///
/// A consumer writes `agent_runner::AgentEvent`, never
/// `agent_runner::events::AgentEvent`, so the block below is the
/// contract — and it holds the provider's shapes and nothing else.
/// A public item that is added to the crate is added here too.
#[test]
fn the_crate_root_exports_exactly_the_provider_shaped_items() {
    let mut exported = exported_names();
    exported.sort();

    assert_eq!(
        exported,
        vec![
            "AgentEvent",
            "Cancellation",
            "Cut",
            "DEFAULT_CONTEXT_WINDOW",
            "DEFAULT_MAX_TURNS",
            "HistoryBuilder",
            "HistoryError",
            "ModelConfig",
            "ModelHistory",
            "REPLY_RESERVE_TOKENS",
            "RunError",
            "RunOutcome",
            "RunPart",
            "RunResult",
            "Summarization",
            "ToolError",
            "ToolFailure",
            "ToolHandler",
            "ToolSpec",
            "context_window",
            "cut_for",
            "fits",
            "reply_reserve",
            "run",
            "summarize",
            "summary_reserve",
        ]
    );
}

/// The crate holds no Aegis vocabulary.
///
/// The crate's own claim is that it deals in the provider's shapes —
/// messages, groups and parts — and knows nothing of the desktop's
/// nouns. The desktop's nouns live in the `agent` crate, so a public
/// item named after one of them is the leak this test is for.
#[test]
fn no_public_item_is_named_after_a_desktop_concept() {
    let desktop_concepts = [
        "Conversation",
        "Turn",
        "Part",
        "Summary",
        "Credential",
        "TurnRole",
        "PartKind",
    ];

    let names = public_item_names();
    assert!(
        !names.is_empty(),
        "the scan must see the crate's public items, or it guards nothing"
    );

    for name in &names {
        assert!(
            !desktop_concepts.contains(&name.as_str()),
            "the crate's public item `{name}` is named after a desktop concept"
        );
    }
}

/// The crate does not depend on the domain crate.
///
/// The desktop's vocabulary lives in the `agent` crate, and the runner
/// may not reach it: a dependency would make the leak possible, and
/// the crate's whole claim rests on it. The runner is the one crate in
/// the workspace that depends on the model framework, and on nothing
/// of Aegis's own.
#[test]
fn the_crate_does_not_depend_on_the_domain_crate() {
    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
            .expect("the crate's manifest is readable");

    let dependencies = manifest
        .split_once("[dependencies]")
        .map(|(_, rest)| rest)
        .expect("the manifest declares its dependencies");

    let depends_on_the_domain_crate = dependencies.lines().any(|line| {
        let line = line.trim();
        line == "agent" || line.starts_with("agent ") || line.starts_with("agent=")
    });

    assert!(
        !depends_on_the_domain_crate,
        "the runner must not depend on the `agent` crate"
    );
}

/// A credential the way the server hands one over.
fn config() -> ModelConfig {
    ModelConfig {
        base_url: "http://localhost:11434/v1".to_owned(),
        api_key: "sk-test".to_owned(),
        model_id: "qwen3-coder".to_owned(),
        context_window: Some(32_000),
    }
}

/// A history with the conversation's instructions and one exchange.
fn history() -> ModelHistory {
    HistoryBuilder::new()
        .preamble("instructions")
        .user("hello")
        .assistant_text("hi")
        .build()
}

/// The names the crate root exports.
fn exported_names() -> Vec<String> {
    public_items().0
}

/// The names of the crate's public items.
///
/// Read from the crate's own source, so an item that is added later is
/// seen here: the source is the contract, and this is the check that
/// the contract has not grown a desktop concept.
fn public_item_names() -> Vec<String> {
    let (exported, declared) = public_items();
    let mut names = exported;
    names.extend(declared);
    names
}

/// The crate's public items, read from its own source.
///
/// The names the crate root re-exports, and the names its modules
/// declare. The test module is not part of the public surface — it is
/// compiled only for the crate's own tests — so it is skipped.
fn public_items() -> (Vec<String>, Vec<String>) {
    let mut exported = Vec::new();
    let mut declared = Vec::new();

    for module in ["lib", "events", "history", "model", "runner", "tools"] {
        let source = source_of(module);
        let mut depth = 0i32;
        let mut test_module: Option<i32> = None;
        let mut lines = source.lines().peekable();

        while let Some(line) = lines.next() {
            let trimmed = line.trim();

            // Inside the test module: nothing there is public, and the
            // module's own braces carry the depth.
            if let Some(at) = test_module {
                depth += brace_delta(line);
                if depth <= at {
                    test_module = None;
                }
                continue;
            }
            if trimmed.starts_with("#[cfg(test)]") {
                test_module = Some(depth);
                continue;
            }

            if let Some(name) = name_of_a_declaration(trimmed) {
                declared.push(name.to_owned());
                depth += brace_delta(line);
                continue;
            }
            if !trimmed.starts_with("pub use ") {
                depth += brace_delta(line);
                continue;
            }

            // A `pub use` statement may run over several lines.
            let mut statement = trimmed.to_owned();
            while !statement.ends_with(';') {
                let Some(next) = lines.next() else { break };
                statement.push(' ');
                statement.push_str(next.trim());
            }
            exported.extend(names_of_a_use(&statement));
            depth += brace_delta(&statement);
        }
    }

    (exported, declared)
}

/// The name a public declaration carries.
fn name_of_a_declaration(line: &str) -> Option<&str> {
    const KEYWORDS: [&str; 8] = [
        "pub struct ",
        "pub enum ",
        "pub type ",
        "pub trait ",
        "pub const ",
        "pub static ",
        "pub fn ",
        "pub async fn ",
    ];
    for keyword in KEYWORDS {
        if let Some(rest) = line.strip_prefix(keyword) {
            return rest
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .next();
        }
    }
    None
}

/// The names a `pub use` statement exports.
fn names_of_a_use(statement: &str) -> Vec<String> {
    let statement = statement.trim();
    let statement = statement.strip_prefix("pub use ").unwrap_or(statement);
    let statement = statement.trim().trim_end_matches(';').trim();

    let (Some(open), Some(close)) = (statement.find('{'), statement.rfind('}')) else {
        // `name as alias` exports the alias.
        let name = statement.rsplit(" as ").next().unwrap_or_default();
        let name = name.rsplit("::").next().unwrap_or_default().trim();
        return if name.is_empty() {
            Vec::new()
        } else {
            vec![name.to_owned()]
        };
    };
    if close <= open {
        return Vec::new();
    }

    statement[open + 1..close]
        .split(',')
        .filter_map(|item| {
            let item = item.trim();
            if item.is_empty() {
                return None;
            }
            // `name as alias` exports the alias.
            let item = item.rsplit(" as ").next().unwrap_or(item);
            Some(item.rsplit("::").next().unwrap_or(item).trim().to_owned())
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// The braces a line opens and closes.
///
/// The braces inside a string and the ones inside a comment do not
/// count: a url in a test's fixture is not a block.
fn brace_delta(line: &str) -> i32 {
    let mut delta = 0;
    let mut in_string = false;
    let mut escaped = false;
    let mut characters = line.chars().peekable();
    while let Some(character) = characters.next() {
        if in_string {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == '"' {
                in_string = false;
            }
            continue;
        }
        match character {
            '"' => in_string = true,
            '/' if characters.peek() == Some(&'/') => break,
            '{' => delta += 1,
            '}' => delta -= 1,
            _ => {}
        }
    }
    delta
}

/// The crate's source.
fn source_of(module: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(format!("{module}.rs"));
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{} must be readable: {error}", path.display()))
}
