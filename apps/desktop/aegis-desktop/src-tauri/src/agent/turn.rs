//! The turn: the user's message, the model's answer, and the transcript.
//!
//! A turn is the whole round trip, in this order:
//!
//! 1. the conversation is created when there is none;
//! 2. the user's turn is persisted, with the turn id the caller minted;
//! 3. the conversation and the active credential are fetched;
//! 4. the agent's view and the model history are assembled from them;
//! 5. the request is measured against the context window, and the older
//!    part of the branch is summarized when it does not fit;
//! 6. the **`started`** event goes out, carrying the conversation's id
//!    and the reply's turn id;
//! 7. the model runs, and every event it produces is streamed out;
//! 8. the reply's turn is persisted, one part per thing the model
//!    produced;
//! 9. the turn resolves with the conversation's id and the reply's
//!    turn id.
//!
//! **The `started` event is the turn's own.** The runner never emits
//! it: it carries the two ids the frontend cannot know before the turn
//! runs, and the desktop is what owns them. The reply's turn id is
//! minted here and handed to the runner, so the runner's `completed`
//! event carries the same id.
//!
//! **A failure before the first event rejects the command; a failure
//! during the turn is an event.** The turn has already sent `started`
//! by the time the model runs, so a failure from that point on is
//! reported as a `failed` event and recorded in the transcript. A
//! failure *before* `started` — no active credential, the server
//! unreachable, the summary could not be written — has nothing to
//! report through, so it rejects the command and the frontend's
//! existing error handling applies unchanged.
//!
//! **A viewer that goes away does not stop the turn.** The events go
//! out to a sink, and the sink may fail to deliver them — the window
//! closed, the webview was torn down. That is not the turn's failure:
//! the model keeps working and the reply is persisted when the turn
//! ends. So a failed delivery is swallowed, and the reply is waiting in
//! the transcript for the user who looked away.
//!
//! The reply's parts are written with the same types the history reads
//! them back with, so the write and the read cannot drift apart.

use std::sync::Arc;

use agent_runner::{
    AgentEvent, Cancellation, ModelConfig, ModelHistory, RunOutcome, RunPart, RunResult,
    Summarization,
};
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use crate::http::agent::conversation::{
    self, CreateConversationRequest, CreateSummaryRequest, PartDataRequest, PartKind,
    RecordReplyRequest, SendMessageRequest,
};
use crate::http::agent::credential::{self, CredentialViewResponse};
use crate::http::agent::custom_agent::CustomAgentViewResponse;
use crate::http::dto::ApiError;
use crate::state::SharedAppState;

use super::history::{model_history, ToolCallData, ToolResultData};
use super::running::{watch_cancel, TurnGuard};
use super::tools;
use super::view::{AgentView, BranchSummary};

/// What a turn is asked to do.
#[derive(Debug, Clone)]
pub struct TurnRequest {
    /// The conversation to answer in. `None` means "create one".
    pub conversation_id: Option<Uuid>,
    /// The caller's own id for the user's turn — the id the frontend
    /// rendered the message under.
    pub turn_id: Uuid,
    /// The user's text.
    pub text: String,
    /// The custom agent the turn runs under, when it runs under one.
    ///
    /// The custom agent's preamble becomes the conversation's own prompt
    /// — the copy is made when the conversation comes into being — and
    /// its tool names are the tools the model may call.
    ///
    /// `None` is a turn with no custom agent: it applies no preamble and
    /// is offered every tool the desktop implements.
    pub custom_agent: Option<CustomAgentViewResponse>,
}

/// What a turn produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnOutcome {
    /// The conversation the reply belongs to.
    pub conversation_id: Uuid,
    /// The reply's own turn id.
    pub turn_id: Uuid,
}

/// Run one turn.
///
/// The events go into `sink` as they happen. The **`started`** event is
/// the turn's own: it goes out before the model is asked, carrying the
/// conversation's id and the reply's turn id, and the runner never
/// emits it.
///
/// A failure **before** that event rejects the command — there is
/// nothing to report through — and a failure **after** it is a
/// `failed` event, recorded in the transcript as well.
///
/// A sink that fails to deliver an event does not fail the turn: the
/// viewer has gone away, and the reply is still produced and still
/// persisted.
pub async fn run<S>(
    app_state: &SharedAppState,
    request: &TurnRequest,
    mut sink: S,
) -> Result<TurnOutcome, ApiError>
where
    S: FnMut(AgentEvent) -> Result<(), String> + Send,
{
    // The turn's stop. The registry holds it while the turn runs, so a
    // stop from the frontend can be routed to this turn — and the turn
    // is named by the id of the message that began it, which the
    // frontend knows before the turn starts.
    let cancel = app_state.turns().register(request.turn_id);
    let _turn = TurnGuard::new(app_state.turns().clone(), request.turn_id);
    let cancellation: Cancellation = Box::pin(watch_cancel(cancel.clone()));

    let conversation_id = match request.conversation_id {
        Some(id) => id,
        None => {
            // The custom agent's preamble is copied into the
            // conversation when the conversation comes into being: from
            // that moment the conversation holds its own prompt.
            let preamble = request
                .custom_agent
                .as_ref()
                .map(|agent| agent.preamble.clone());
            create_conversation(app_state, preamble).await?
        }
    };

    // The user's turn comes first: the branch is what the model is
    // shown, and the turn has to be in it before the history is built.
    conversation::send_message(
        app_state.http_client(),
        conversation_id,
        SendMessageRequest {
            turn_id: Some(request.turn_id),
            text: request.text.clone(),
        },
    )
    .await?;

    let conversation = conversation::get_by_id(app_state.http_client(), conversation_id).await?;
    let credential = credential::get_active(app_state.http_client()).await?;
    let config = model_config(&credential)?;

    let mut view = AgentView::of(&conversation);
    let mut history = model_history(&conversation, &view)?;

    // The window: the request is measured against it, and the older
    // part of the branch is summarized when it does not fit. The
    // summary is written by the conversation's own model, and it stands
    // in for the turns it covers from then on — so it is recorded
    // before the request is made, and the request is made against the
    // shortened branch.
    if let Some(summarization) = summarize(&config, &history).await? {
        let upto_turn_id =
            summary_turn(&view, summarization.group_index).ok_or_else(|| ApiError::Http {
                status: 0,
                code: "agent_summary_failed".into(),
                message: "the summary covers a turn the branch does not hold".into(),
            })?;
        conversation::create_summary(
            app_state.http_client(),
            conversation_id,
            CreateSummaryRequest {
                upto_turn_id,
                text: summarization.text.clone(),
            },
        )
        .await?;
        view = view.with_summary(BranchSummary {
            upto_turn_id,
            text: summarization.text,
        });
        history = model_history(&conversation, &view)?;
    }

    // The reply's own turn id: the desktop mints it and hands it to the
    // runner, so the completion event carries the same id.
    let turn_id = Uuid::new_v4();
    let turn_id_text = turn_id.to_string();
    deliver(
        app_state,
        &mut sink,
        request.turn_id,
        AgentEvent::Started {
            conversation_id: conversation_id.to_string(),
            turn_id: turn_id_text.clone(),
        },
    );

    // The turn was stopped before the model ran. It ends as cancelled,
    // and nothing is recorded: the model said nothing, and an empty
    // reply would be a turn the model never took.
    if *cancel.borrow() {
        deliver(
            app_state,
            &mut sink,
            request.turn_id,
            AgentEvent::Cancelled {
                turn_id: turn_id_text.clone(),
            },
        );
        return Ok(TurnOutcome {
            conversation_id,
            turn_id,
        });
    }

    // The tools own a share of the state: their handlers live for the
    // length of the turn, so they cannot borrow it.
    let shared = Arc::new(app_state.clone());
    // The repository is the desktop's own map of the tools the model may
    // be offered. A turn under a custom agent is offered the tools that
    // custom agent names; a turn with no custom agent is offered every
    // one of them.
    let repository = tools::repository(Arc::clone(&shared));
    let tools = match &request.custom_agent {
        Some(agent) => repository.for_codes(&agent.tools),
        None => repository.all(),
    };

    // The runner's sink fails when the turn's own sink does, and a
    // failed delivery stops the run. A viewer that has gone away is
    // not the turn's failure, so the runner is handed a sink that
    // never fails.
    let mut runner_sink = |event: AgentEvent| {
        deliver(app_state, &mut sink, request.turn_id, event);
        Ok::<(), String>(())
    };

    let outcome = match agent_runner::run(
        &config,
        &history,
        tools,
        &turn_id_text,
        &mut runner_sink,
        cancellation,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) => {
            // The turn has already started: the failure is an event, and
            // the transcript records it too.
            let message = error.to_string();
            let _ = runner_sink(AgentEvent::Failed {
                message: message.clone(),
            });
            RunOutcome::Failed {
                message,
                partial: RunResult::default(),
            }
        }
    };

    let parts = match outcome {
        RunOutcome::Completed(result) => reply_parts(&result.parts)?,
        RunOutcome::Failed { message, partial } => {
            // What the turn had produced survives the failure, and the
            // failure is recorded beside it.
            let mut parts = reply_parts(&partial.parts)?;
            parts.push(error_part(&message));
            parts
        }
        RunOutcome::Cancelled { partial } => {
            // A stop is not a failure: what the model had said stays in
            // the transcript, and no error is recorded beside it.
            reply_parts(&partial.parts)?
        }
    };

    // A turn that was stopped before the model said anything records
    // nothing.
    if parts.is_empty() {
        return Ok(TurnOutcome {
            conversation_id,
            turn_id,
        });
    }

    conversation::record_reply(
        app_state.http_client(),
        conversation_id,
        RecordReplyRequest {
            turn_id: Some(turn_id),
            parent_turn_id: request.turn_id,
            parts,
        },
    )
    .await?;

    Ok(TurnOutcome {
        conversation_id,
        turn_id,
    })
}

/// Record what the turn produced, and tell the viewer.
///
/// The turn is recorded **before** the viewer is told: the desktop
/// holds what a running turn has said, so that a viewer arriving late
/// is handed it and the reply is not lost.
///
/// A delivery that fails means the viewer has gone away: the window
/// closed, or the webview was torn down. That is **not** the turn's
/// failure. The model keeps working, the reply keeps being produced,
/// and the reply is persisted when the turn ends — so a user who looks
/// away does not lose the answer.
///
/// The failure is therefore swallowed. The turn carries on without a
/// viewer, and the reply is waiting in the transcript when the user
/// comes back.
fn deliver<S>(app_state: &SharedAppState, sink: &mut S, turn_id: Uuid, event: AgentEvent)
where
    S: FnMut(AgentEvent) -> Result<(), String>,
{
    app_state.turns().record(turn_id, &event);
    let _ = sink(event);
}

/// The turn the summary covers through.
///
/// The runner's cut lands at the first exchange that **survives** it,
/// so the exchange the summary covers through is the one before it.
/// The desktop owns the turn ids, so it turns the runner's group index
/// into the id of the turn it holds.
pub fn summary_turn(view: &AgentView, group_index: usize) -> Option<Uuid> {
    view.exchange_end(group_index.checked_sub(1)?)
}

/// Create the conversation the turn answers in.
///
/// A session that never sends a message creates nothing: the
/// conversation is made when the first turn arrives. The preamble is the
/// conversation's own prompt — the custom agent's instructions, copied
/// in — and a turn with no custom agent has none.
async fn create_conversation(
    app_state: &SharedAppState,
    preamble: Option<String>,
) -> Result<Uuid, ApiError> {
    let conversation = conversation::create(
        app_state.http_client(),
        CreateConversationRequest {
            system_prompt: preamble,
        },
    )
    .await?;
    Ok(conversation.id)
}

/// The model configuration the active credential describes.
///
/// The api key never leaves the Rust process: it goes into the
/// configuration, and the configuration's `Debug` keeps it out of the
/// log.
fn model_config(credential: &CredentialViewResponse) -> Result<ModelConfig, ApiError> {
    let api_key = credential.api_key.clone().ok_or_else(|| ApiError::Http {
        status: 0,
        code: "agent_credential_failed".into(),
        message: "the active credential carries no api key".into(),
    })?;
    Ok(ModelConfig {
        base_url: credential.base_url.clone(),
        api_key,
        model_id: credential.model_id.clone(),
        // A credential with no measured window is assumed to have the
        // runner's own default; a negative one is not a window at all.
        context_window: credential
            .context_window
            .and_then(|window| u32::try_from(window).ok()),
    })
}

/// The summary the request needs, when it does not fit the window.
///
/// `None` when the request already fits: the runner measures it
/// against the window, keeping the reply's own reserve free.
async fn summarize(
    config: &ModelConfig,
    history: &ModelHistory,
) -> Result<Option<Summarization>, ApiError> {
    agent_runner::summarize(config, history)
        .await
        .map_err(|error| ApiError::Http {
            status: 0,
            code: "agent_summary_failed".into(),
            message: error.to_string(),
        })
}

/// The reply's parts, as the server stores them.
///
/// One part per thing the model produced: its text, its reasoning, the
/// tools it called and the results that answered them. The order is
/// the order the model produced them in.
///
/// The tool call's and the tool result's payloads are the desktop's
/// own types — the same ones the history reads back — so a reply the
/// desktop wrote is a reply the desktop can replay to the model.
pub fn reply_parts(parts: &[RunPart]) -> Result<Vec<PartDataRequest>, ApiError> {
    let mut written = Vec::with_capacity(parts.len());
    for part in parts {
        if let Some(part) = write_part(part)? {
            written.push(part);
        }
    }
    Ok(written)
}

/// The part that records a failure.
///
/// An error part is a structured part: it carries the message in its
/// payload and no text. It is **not** replayed to the model — it stays
/// in the transcript, where the user can read it — so a failed turn
/// leaves a record the next turn does not carry.
pub fn error_part(message: &str) -> PartDataRequest {
    PartDataRequest {
        kind: PartKind::Error,
        text: None,
        data: Some(serde_json::json!({ "message": message })),
    }
}

/// One of the model's parts, as the server stores it.
///
/// `None` for a part the server would refuse: a prose part with no
/// text is refused, and a reply the server refuses is a reply the
/// transcript loses.
fn write_part(part: &RunPart) -> Result<Option<PartDataRequest>, ApiError> {
    let written = match part {
        RunPart::Text { text } => {
            if text.trim().is_empty() {
                return Ok(None);
            }
            PartDataRequest {
                kind: PartKind::Text,
                text: Some(text.clone()),
                data: None,
            }
        }
        RunPart::Reasoning { text } => {
            if text.trim().is_empty() {
                return Ok(None);
            }
            PartDataRequest {
                kind: PartKind::Reasoning,
                text: Some(text.clone()),
                data: None,
            }
        }
        RunPart::ToolCall {
            call_id,
            name,
            arguments,
        } => PartDataRequest {
            kind: PartKind::ToolCall,
            text: None,
            data: Some(payload(ToolCallData {
                call_id: call_id.clone(),
                name: name.clone(),
                arguments: Some(arguments.clone()),
            })?),
        },
        RunPart::ToolResult {
            call_id,
            name,
            output,
        } => PartDataRequest {
            kind: PartKind::ToolResult,
            text: None,
            data: Some(payload(ToolResultData {
                call_id: call_id.clone(),
                name: name.clone(),
                output: output.clone(),
            })?),
        },
    };
    Ok(Some(written))
}

/// A payload the server stores, as JSON.
///
/// The payload is one of the desktop's own types, so the write and the
/// read the history makes of it are the same shape by construction.
fn payload<T: Serialize>(value: T) -> Result<Value, ApiError> {
    serde_json::to_value(value).map_err(|error| ApiError::Http {
        status: 0,
        code: "agent_reply_failed".into(),
        message: format!("the reply's payload could not be written: {error}"),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    use agent_runner::RunPart;
    use chrono::{TimeZone, Utc};
    use logging_utils::{LogSubmitter, LogSubmitterConfig, LoggingConfig, TraceIdGenerator};
    use serde_json::{json, Value};
    use tauri::ipc::{Channel, InvokeResponseBody};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use wiremock::matchers::{body_json, method, path};
    use wiremock::{Mock, MockServer, Request, ResponseTemplate};

    use super::*;
    use crate::agent::history::{ToolCallData, ToolResultData};
    use crate::http::agent::conversation::{
        PartKind, PartViewResponse, TurnRole, TurnViewResponse,
    };
    use crate::http::client::{HttpClient, MemoryStore};

    /// The ids the server would hand out.
    const CONVERSATION: &str = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
    const SYSTEM: &str = "11111111-1111-4111-8111-111111111111";
    const USER_1: &str = "22222222-2222-4222-8222-222222222222";
    const AGENT_1: &str = "33333333-3333-4333-8333-333333333333";
    const USER_2: &str = "44444444-4444-4444-8444-444444444444";
    const CREDENTIAL: &str = "55555555-5555-4555-8555-555555555555";
    const PART: &str = "66666666-6666-4666-8666-666666666666";

    /// An id the server would hand out.
    fn uuid(value: &str) -> Uuid {
        Uuid::parse_str(value).expect("the id parses")
    }

    /// A turn holding one text part.
    fn turn(id: &str, role: TurnRole, text: &str) -> TurnViewResponse {
        TurnViewResponse {
            id: uuid(id),
            parent_turn_id: None,
            role,
            created_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            parts: vec![PartViewResponse {
                id: uuid(PART),
                ordinal: 0,
                kind: PartKind::Text,
                text: Some(text.to_owned()),
                data: None,
            }],
        }
    }

    /// A conversation with two exchanges: a question, the reply that
    /// answered it, and the question being asked now.
    fn conversation() -> crate::http::agent::conversation::ConversationViewResponse {
        crate::http::agent::conversation::ConversationViewResponse {
            id: uuid(CONVERSATION),
            owner_code: "u1".to_owned(),
            title: "New conversation".to_owned(),
            current_leaf_turn_id: Some(uuid(USER_2)),
            created_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 1, 2, 0, 0, 0).unwrap(),
            turns: vec![
                turn(SYSTEM, TurnRole::System, "Be brief."),
                turn(USER_1, TurnRole::User, "what studies exist?"),
                turn(AGENT_1, TurnRole::Agent, "two studies."),
                turn(USER_2, TurnRole::User, "and their missions?"),
            ],
            active_path: vec![uuid(SYSTEM), uuid(USER_1), uuid(AGENT_1), uuid(USER_2)],
            summaries: Vec::new(),
        }
    }

    /// The agent's view of that conversation.
    fn view() -> AgentView {
        AgentView::of(&conversation())
    }

    #[test]
    fn the_reply_carries_one_part_for_each_thing_the_model_produced() {
        let parts = reply_parts(&[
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
        ])
        .expect("the parts are written");

        assert_eq!(parts.len(), 4);
        assert_eq!(parts[0].kind, PartKind::Text);
        assert_eq!(parts[0].text.as_deref(), Some("looking"));
        assert_eq!(parts[0].data, None);
        assert_eq!(parts[1].kind, PartKind::Reasoning);
        assert_eq!(parts[1].text.as_deref(), Some("thinking"));
        assert_eq!(parts[2].kind, PartKind::ToolCall);
        assert_eq!(parts[3].kind, PartKind::ToolResult);
    }

    #[test]
    fn the_tool_calls_payload_is_the_one_the_history_reads_back() {
        let parts = reply_parts(&[
            RunPart::ToolCall {
                call_id: "call-1".to_owned(),
                name: "list_projects".to_owned(),
                arguments: json!({ "projectCode": "AEGIS-1" }),
            },
            RunPart::ToolResult {
                call_id: "call-1".to_owned(),
                name: "list_projects".to_owned(),
                output: "[]".to_owned(),
            },
        ])
        .expect("the parts are written");

        let call: ToolCallData =
            serde_json::from_value(parts[0].data.clone().expect("the call carries a payload"))
                .expect("the history reads the call back");
        assert_eq!(call.call_id, "call-1");
        assert_eq!(call.name, "list_projects");
        assert_eq!(call.arguments, Some(json!({ "projectCode": "AEGIS-1" })));

        let result: ToolResultData =
            serde_json::from_value(parts[1].data.clone().expect("the result carries a payload"))
                .expect("the history reads the result back");
        assert_eq!(result.call_id, "call-1");
        assert_eq!(result.name, "list_projects");
        assert_eq!(result.output, "[]");
    }

    #[test]
    fn a_failure_is_recorded_as_a_part_of_its_own() {
        let part = error_part("the provider gave up");

        assert_eq!(part.kind, PartKind::Error);
        assert_eq!(part.text, None);
        assert_eq!(
            part.data,
            Some(json!({ "message": "the provider gave up" }))
        );
    }

    #[test]
    fn a_prose_part_with_no_text_is_not_written() {
        // The server refuses a prose part with no text, and a reply it
        // refuses is a reply the transcript loses.
        let parts = reply_parts(&[
            RunPart::Text {
                text: "  ".to_owned(),
            },
            RunPart::Text {
                text: "the answer".to_owned(),
            },
        ])
        .expect("the parts are written");

        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].text.as_deref(), Some("the answer"));
    }

    #[test]
    fn the_summary_covers_the_exchange_before_the_cut() {
        let view = view();

        // The runner's cut lands at the first exchange that survives it,
        // so the exchange the summary covers through is the one before
        // it — and the summary is keyed by that exchange's last turn.
        assert_eq!(summary_turn(&view, 1), Some(uuid(AGENT_1)));
        assert_eq!(summary_turn(&view, 2), Some(uuid(USER_2)));
    }

    #[test]
    fn a_cut_that_drops_nothing_covers_no_turn() {
        let view = view();

        assert_eq!(summary_turn(&view, 0), None);
    }

    // -- the turn, end to end over the mock servers ---------------------

    /// The application state, wired to a base url.
    fn app_state(base_url: &str, temp: &tempfile::TempDir) -> SharedAppState {
        let submitter = LogSubmitter::new(LogSubmitterConfig::new(
            "test".to_owned(),
            Arc::new(NullSender),
            temp.path().join("pending"),
        ))
        .expect("the submitter starts");
        let guard = logging_utils::init_tracing(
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

    /// A sender that throws the batches away.
    #[derive(Debug)]
    struct NullSender;

    #[async_trait::async_trait]
    impl logging_utils::LogSender for NullSender {
        async fn send(
            &self,
            _batch_id: &str,
            _log_entries: Vec<String>,
        ) -> Result<(), logging_utils::SubmitterError> {
            Ok(())
        }
    }

    /// The conversation the server sends back: the system turn that
    /// roots the tree and the user's turn that is being answered.
    fn conversation_body() -> Value {
        conversation_body_with("Be brief.")
    }

    /// The same conversation, carrying the instructions the custom agent
    /// brought.
    fn conversation_body_with(instructions: &str) -> Value {
        json!({
            "id": CONVERSATION,
            "ownerCode": "u1",
            "title": "New conversation",
            "currentLeafTurnId": USER_1,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:01:00Z",
            "turns": [
                {
                    "id": SYSTEM,
                    "parentTurnId": null,
                    "role": "system",
                    "createdAt": "2026-01-01T00:00:00Z",
                    "parts": [{
                        "id": PART, "ordinal": 0, "kind": "text",
                        "text": instructions, "data": null
                    }]
                },
                {
                    "id": USER_1,
                    "parentTurnId": SYSTEM,
                    "role": "user",
                    "createdAt": "2026-01-01T00:01:00Z",
                    "parts": [{
                        "id": PART, "ordinal": 0, "kind": "text",
                        "text": "hello", "data": null
                    }]
                }
            ],
            "activePath": [SYSTEM, USER_1],
            "summaries": []
        })
    }

    /// The user's turn, as the server sends it back.
    fn user_turn_body(id: &str, text: &str) -> Value {
        json!({
            "id": id,
            "parentTurnId": SYSTEM,
            "role": "user",
            "createdAt": "2026-01-01T00:01:00Z",
            "parts": [{
                "id": PART, "ordinal": 0, "kind": "text",
                "text": text, "data": null
            }]
        })
    }

    /// The agent's turn, as the server sends it back.
    fn agent_turn_body() -> Value {
        json!({
            "id": "77777777-7777-4777-8777-777777777777",
            "parentTurnId": USER_1,
            "role": "agent",
            "createdAt": "2026-01-01T00:02:00Z",
            "parts": []
        })
    }

    /// The active credential, pointing at the provider, with the context
    /// window it carries.
    fn credential_body(base_url: &str, context_window: i32) -> Value {
        json!({
            "id": CREDENTIAL,
            "name": "local",
            "baseUrl": base_url,
            "apiKey": "sk-secret",
            "modelId": MODEL,
            "contextWindow": context_window,
            "isActive": true,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        })
    }

    /// The server the turn talks to: the conversation's endpoints and the
    /// active credential.
    ///
    /// The message endpoint answers **only** the request the turn makes —
    /// the caller's own turn id and the text — so a turn that persisted
    /// something else finds nothing there.
    async fn mount_server(
        server: &MockServer,
        conversation: Value,
        credential: Value,
        sent_turn: &str,
        sent_text: &str,
    ) {
        Mock::given(method("POST"))
            .and(path("/api/agent/conversations"))
            .respond_with(ResponseTemplate::new(201).set_body_json(conversation.clone()))
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path(format!(
                "/api/agent/conversations/{CONVERSATION}/messages"
            )))
            .and(body_json(json!({ "turnId": sent_turn, "text": sent_text })))
            .respond_with(
                ResponseTemplate::new(201).set_body_json(user_turn_body(sent_turn, sent_text)),
            )
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path(format!("/api/agent/conversations/{CONVERSATION}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(conversation))
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/agent/credentials/active"))
            .respond_with(ResponseTemplate::new(200).set_body_json(credential))
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path(format!(
                "/api/agent/conversations/{CONVERSATION}/replies"
            )))
            .respond_with(ResponseTemplate::new(201).set_body_json(agent_turn_body()))
            .mount(server)
            .await;
    }

    #[tokio::test]
    async fn a_turn_starts_the_reply_persists_the_users_turn_and_records_the_failure() {
        // The provider: it refuses every request.
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .mount(&provider)
            .await;

        // The server: the conversation endpoints and the credential.
        let server = MockServer::start().await;
        mount_server(
            &server,
            conversation_body(),
            credential_body(&provider.uri(), 32_000),
            USER_1,
            "hello",
        )
        .await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);
        let events = Arc::new(Mutex::new(Vec::new()));
        let collected = Arc::clone(&events);

        let outcome = super::run(
            &state,
            &TurnRequest {
                conversation_id: None,
                turn_id: uuid(USER_1),
                text: "hello".to_owned(),
                custom_agent: None,
            },
            move |event| {
                collected.lock().unwrap().push(event);
                Ok(())
            },
        )
        .await
        .expect("the turn runs");

        assert_eq!(outcome.conversation_id, uuid(CONVERSATION));

        // The started event is the first one, and it carries the two
        // ids the frontend cannot know before the turn runs.
        let events = events.lock().unwrap().clone();
        let AgentEvent::Started {
            conversation_id,
            turn_id,
        } = &events[0]
        else {
            panic!("the turn starts with the started event: {:?}", events[0]);
        };
        assert_eq!(conversation_id, &CONVERSATION.to_owned());
        assert_eq!(turn_id, &outcome.turn_id.to_string());
        // The provider refused, so the turn ends with a failure.
        assert!(
            events
                .iter()
                .any(|event| matches!(event, AgentEvent::Failed { .. })),
            "the failure was not reported: {events:?}"
        );

        // The user's turn reached the server with the id the caller
        // minted, and the reply reached it with the failure beside it.
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let message = requests
            .iter()
            .find(|request| request.url.path().ends_with("/messages"))
            .expect("the user's turn was persisted");
        let body: Value = serde_json::from_slice(&message.body).expect("the body is json");
        assert_eq!(body["turnId"], USER_1);
        assert_eq!(body["text"], "hello");

        let reply = requests
            .iter()
            .find(|request| request.url.path().ends_with("/replies"))
            .expect("the reply was persisted");
        let body: Value = serde_json::from_slice(&reply.body).expect("the body is json");
        assert_eq!(body["parentTurnId"], USER_1);
        assert_eq!(body["turnId"], outcome.turn_id.to_string());
        assert_eq!(body["parts"][0]["kind"], "error");
    }

    // -- the handoff, end to end over the two mock servers ---------------

    /// The conversation's instructions.
    const INSTRUCTIONS: &str = "Be brief.";
    /// The question the branch asked before.
    const FIRST_QUESTION: &str =
        "list every study in the workspace, with its code and its description";
    /// The reply that answered it.
    const FIRST_ANSWER: &str =
        "there are two studies: AEGIS-1, the first one, and AEGIS-2, the second one.";
    /// The question being asked now.
    const QUESTION: &str = "and their missions?";
    /// The model the credential names.
    ///
    /// The Anthropic wire knows a default `max_tokens` only for the models
    /// its own catalogue lists, so the credential names one the catalogue
    /// does not know: the request has to carry the cap itself.
    const MODEL: &str = "qwen3-coder";
    /// The tool the model calls.
    const TOOL: &str = "list_projects";
    /// The call's id, as the provider issues it.
    const CALL: &str = "toolu_1";
    /// The reasoning the model shows before it answers.
    const REASONING: &str = "let me look";
    /// The summary the provider writes for the branch's prefix.
    const SUMMARY_TEXT: &str = "the branch asked for the studies and was told of two";
    /// The id the server gives the summary.
    const SUMMARY_ID: &str = "88888888-8888-4888-8888-888888888888";

    /// The context window a credential carries when the branch does not
    /// fit into it.
    ///
    /// The reply's room is bounded by the window — a quarter of it, and
    /// never more than the flat 4096 tokens — so 64 leaves 16 for the
    /// reply and 48 for the history. The branch costs about 60: it
    /// leaves room for the branch's last exchange (the instructions and
    /// the newest question cost about 16 tokens) and not for the first
    /// one (about 44 more), so the cut lands between them.
    const TIGHT_WINDOW: i32 = 64;

    /// The conversation the server sends back: the system turn that roots
    /// the tree, a question and the reply that answered it, and the
    /// question being asked now.
    fn branch_body() -> Value {
        json!({
            "id": CONVERSATION,
            "ownerCode": "u1",
            "title": "New conversation",
            "currentLeafTurnId": USER_2,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:03:00Z",
            "turns": [
                {
                    "id": SYSTEM, "parentTurnId": null, "role": "system",
                    "createdAt": "2026-01-01T00:00:00Z",
                    "parts": [{
                        "id": PART, "ordinal": 0, "kind": "text",
                        "text": INSTRUCTIONS, "data": null
                    }]
                },
                {
                    "id": USER_1, "parentTurnId": SYSTEM, "role": "user",
                    "createdAt": "2026-01-01T00:01:00Z",
                    "parts": [{
                        "id": PART, "ordinal": 0, "kind": "text",
                        "text": FIRST_QUESTION, "data": null
                    }]
                },
                {
                    "id": AGENT_1, "parentTurnId": USER_1, "role": "agent",
                    "createdAt": "2026-01-01T00:02:00Z",
                    "parts": [{
                        "id": PART, "ordinal": 0, "kind": "text",
                        "text": FIRST_ANSWER, "data": null
                    }]
                },
                {
                    "id": USER_2, "parentTurnId": AGENT_1, "role": "user",
                    "createdAt": "2026-01-01T00:03:00Z",
                    "parts": [{
                        "id": PART, "ordinal": 0, "kind": "text",
                        "text": QUESTION, "data": null
                    }]
                }
            ],
            "activePath": [SYSTEM, USER_1, AGENT_1, USER_2],
            "summaries": []
        })
    }

    /// The summary the server would hand back.
    fn summary_body() -> Value {
        json!({
            "id": SUMMARY_ID,
            "uptoTurnId": AGENT_1,
            "text": SUMMARY_TEXT,
            "createdAt": "2026-01-01T00:04:00Z"
        })
    }

    /// The projects the server would send the tool.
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

    /// The frame that opens the provider's reply.
    fn message_start() -> Value {
        json!({"type": "message_start", "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": MODEL,
            "content": [], "stop_reason": null, "stop_sequence": null,
            "usage": {"input_tokens": 3, "output_tokens": 1}
        }})
    }

    /// The frame that ends the provider's reply.
    fn message_delta(stop_reason: &str) -> Value {
        json!({"type": "message_delta",
               "delta": {"stop_reason": stop_reason, "stop_sequence": null},
               "usage": {"output_tokens": 5}})
    }

    /// The frames of a text reply, as the provider streams them.
    fn text_frames(text: &str) -> Vec<Value> {
        vec![
            message_start(),
            json!({"type": "content_block_start", "index": 0,
                   "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 0,
                   "delta": {"type": "text_delta", "text": text}}),
            json!({"type": "content_block_stop", "index": 0}),
            message_delta("end_turn"),
        ]
    }

    /// The frames of a reply that shows its reasoning and answers after
    /// it.
    ///
    /// The model reasons first and answers second, so the reply carries
    /// a reasoning part beside its text one.
    fn reasoning_frames(text: &str) -> Vec<Value> {
        vec![
            message_start(),
            json!({"type": "content_block_start", "index": 0,
                   "content_block": {"type": "thinking", "thinking": ""}}),
            json!({"type": "content_block_delta", "index": 0,
                   "delta": {"type": "thinking_delta", "thinking": REASONING}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1,
                   "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 1,
                   "delta": {"type": "text_delta", "text": text}}),
            json!({"type": "content_block_stop", "index": 1}),
            message_delta("end_turn"),
        ]
    }

    /// The frames of a tool call, as the provider streams them.
    fn tool_frames(call_id: &str, name: &str, arguments: &str) -> Vec<Value> {
        vec![
            message_start(),
            json!({"type": "content_block_start", "index": 0,
                   "content_block": {"type": "tool_use", "id": call_id,
                                     "name": name, "input": {}}}),
            json!({"type": "content_block_delta", "index": 0,
                   "delta": {"type": "input_json_delta", "partial_json": arguments}}),
            json!({"type": "content_block_stop", "index": 0}),
            message_delta("tool_use"),
        ]
    }

    /// The frames, as the event stream carries them.
    fn sse(frames: &[Value]) -> String {
        frames
            .iter()
            .map(|frame| format!("data: {frame}\n\n"))
            .collect::<String>()
    }

    /// The provider's streamed answer.
    ///
    /// The content type is the event stream's: the provider reads a
    /// streamed reply as one only when it says so.
    fn streamed(frames: Vec<Value>) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_raw(sse(&frames).into_bytes(), "text/event-stream")
    }

    /// The provider's plain answer: a whole message, not a stream.
    fn plain(text: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({
            "id": "msg_2", "type": "message", "role": "assistant", "model": MODEL,
            "content": [{"type": "text", "text": text}],
            "stop_reason": "end_turn", "stop_sequence": null,
            "usage": {"input_tokens": 3, "output_tokens": 5}
        }))
    }

    /// The request's body, as JSON.
    fn body_of(request: &Request) -> Option<Value> {
        serde_json::from_slice(&request.body).ok()
    }

    /// Whether the request is the streamed one the turn makes.
    ///
    /// The summarization is a plain call, so it carries no `stream` flag —
    /// which is what tells the two requests apart.
    fn is_streamed(request: &Request) -> bool {
        body_of(request)
            .and_then(|body| body.get("stream").and_then(Value::as_bool))
            .unwrap_or(false)
    }

    /// Whether the request's messages carry a block of the given kind.
    fn carries_block(request: &Request, kind: &str) -> bool {
        let Some(body) = body_of(request) else {
            return false;
        };
        body.get("messages")
            .and_then(Value::as_array)
            .is_some_and(|messages| {
                messages.iter().any(|message| {
                    message
                        .get("content")
                        .and_then(Value::as_array)
                        .is_some_and(|blocks| {
                            blocks
                                .iter()
                                .any(|block| block.get("type") == Some(&Value::from(kind)))
                        })
                })
            })
    }

    /// The blocks of a request's messages, in order.
    fn blocks_of(body: &Value) -> Vec<Value> {
        body.get("messages")
            .and_then(Value::as_array)
            .map(|messages| {
                messages
                    .iter()
                    .filter_map(|message| message.get("content").and_then(Value::as_array))
                    .flatten()
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The channel the turn streams into, and the events it carried.
    ///
    /// The channel is the real one: the events arrive as the JSON the
    /// frontend reads, so the test pins the wire the frontend sees and
    /// not only the values the turn produced.
    fn channel() -> (Channel<AgentEvent>, Arc<Mutex<Vec<Value>>>) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let collected = Arc::clone(&events);
        let channel = Channel::new(move |body: InvokeResponseBody| {
            let InvokeResponseBody::Json(json) = body else {
                panic!("the event arrives as json");
            };
            let event: Value = serde_json::from_str(&json).expect("the event is json");
            collected.lock().unwrap().push(event);
            Ok(())
        });
        (channel, events)
    }

    /// The kinds of the events the channel carried, in order.
    fn kinds(events: &[Value]) -> Vec<&str> {
        events
            .iter()
            .map(|event| event["type"].as_str().expect("the event names itself"))
            .collect()
    }

    #[tokio::test]
    async fn the_turn_asks_the_provider_with_the_instructions_the_branch_and_the_tools() {
        // The provider: it shows its reasoning and then answers.
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(streamed(reasoning_frames("two studies, and no missions.")))
            .mount(&provider)
            .await;

        // The server: the conversation, and the credential that points at
        // the provider.
        let server = MockServer::start().await;
        mount_server(
            &server,
            branch_body(),
            credential_body(&provider.uri(), 32_000),
            USER_2,
            QUESTION,
        )
        .await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);
        let (channel, events) = channel();

        let outcome = super::run(
            &state,
            &TurnRequest {
                conversation_id: None,
                turn_id: uuid(USER_2),
                text: QUESTION.to_owned(),
                custom_agent: None,
            },
            move |event| channel.send(event).map_err(|error| error.to_string()),
        )
        .await
        .expect("the turn runs");

        // The provider was asked with the conversation's instructions...
        let requests = provider
            .received_requests()
            .await
            .expect("the requests are recorded");
        assert_eq!(requests.len(), 1, "the provider was asked once");
        let body = body_of(&requests[0]).expect("the body is json");
        assert_eq!(
            body["system"],
            json!([{ "type": "text", "text": INSTRUCTIONS }]),
            "the instructions did not reach the provider: {body}"
        );
        // ...the branch's turns, the newest one last...
        let messages = body["messages"]
            .as_array()
            .expect("the messages are a list");
        assert_eq!(messages.len(), 3, "the branch was not replayed: {body}");
        assert_eq!(messages[0]["role"], "user");
        assert_eq!(messages[0]["content"][0]["text"], FIRST_QUESTION);
        assert_eq!(messages[1]["role"], "assistant");
        assert_eq!(messages[1]["content"][0]["text"], FIRST_ANSWER);
        assert_eq!(messages[2]["role"], "user");
        assert_eq!(messages[2]["content"][0]["text"], QUESTION);
        // ...and the tools the model may call.
        let tools = body["tools"].as_array().expect("the tools are a list");
        assert_eq!(
            tools.len(),
            16,
            "the tools did not reach the provider: {body}"
        );
        assert_eq!(tools[0]["name"], "list_projects");
        assert_eq!(tools[1]["name"], "list_missions_by_project");
        assert_eq!(tools[1]["input_schema"]["required"], json!(["projectCode"]));
        // The CRF's tools are among them, and they are named after the
        // commands they wrap.
        let names: Vec<&str> = tools
            .iter()
            .map(|tool| tool["name"].as_str().expect("a name"))
            .collect();
        assert!(
            names.contains(&"get_crf_form_details"),
            "the CRF's tools did not reach the provider: {body}"
        );
        assert!(
            names.contains(&"set_crf_form_not_submitted"),
            "the CRF's tools did not reach the provider: {body}"
        );
        // ...and the cap on the model's own reply: the room the window
        // arithmetic keeps free for it.
        assert_eq!(
            body["max_tokens"], 4_096,
            "the request carries no output cap: {body}"
        );

        // The server was told about the user's turn, with the id the
        // caller minted...
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let message = requests
            .iter()
            .find(|request| request.url.path().ends_with("/messages"))
            .expect("the user's turn was persisted");
        let body = body_of(message).expect("the body is json");
        assert_eq!(body["turnId"], USER_2);
        assert_eq!(body["text"], QUESTION);

        // ...and about the reply, one part per thing the model produced.
        let reply = requests
            .iter()
            .find(|request| request.url.path().ends_with("/replies"))
            .expect("the reply was persisted");
        let body = body_of(reply).expect("the body is json");
        assert_eq!(body["turnId"], outcome.turn_id.to_string());
        assert_eq!(body["parentTurnId"], USER_2);
        let parts = body["parts"].as_array().expect("the parts are a list");
        assert_eq!(parts.len(), 2, "the reply was not recorded: {body}");
        assert_eq!(parts[0]["kind"], "reasoning");
        assert_eq!(parts[0]["text"], REASONING);
        assert_eq!(parts[1]["kind"], "text");
        assert_eq!(parts[1]["text"], "two studies, and no missions.");

        // The channel carried the events in order, ending with the
        // completed event and the reply's turn id.
        let events = events.lock().unwrap().clone();
        assert_eq!(
            kinds(&events),
            vec!["started", "reasoningDelta", "textDelta", "completed"]
        );
        assert_eq!(events[0]["conversationId"], CONVERSATION);
        assert_eq!(events[0]["turnId"], outcome.turn_id.to_string());
        assert_eq!(events[1]["text"], REASONING);
        assert_eq!(events[2]["text"], "two studies, and no missions.");
        assert_eq!(events[3]["turnId"], outcome.turn_id.to_string());
    }

    /// The custom agent a turn runs under.
    fn custom_agent(code: &str, preamble: &str, tools: &[&str]) -> CustomAgentViewResponse {
        CustomAgentViewResponse {
            code: code.to_owned(),
            description: "the annotator".to_owned(),
            preamble: preamble.to_owned(),
            tools: tools.iter().map(|tool| (*tool).to_owned()).collect(),
            created_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
        }
    }

    /// The turn runs under the custom agent it was given: the custom
    /// agent's preamble is the conversation's instructions, and the model
    /// is offered only the tools it named.
    ///
    /// The custom agent names a tool this build does not have. The name
    /// is ignored — the run carries on with the tools that do exist —
    /// because one stale name must not cost the whole mission.
    #[tokio::test]
    async fn a_turn_under_a_custom_agent_carries_its_preamble_and_its_tools() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(streamed(text_frames("the form is annotated.")))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(
            &server,
            conversation_body_with("Be a careful annotator."),
            credential_body(&provider.uri(), 32_000),
            USER_1,
            "annotate the form",
        )
        .await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);

        super::run(
            &state,
            &TurnRequest {
                conversation_id: None,
                turn_id: uuid(USER_1),
                text: "annotate the form".to_owned(),
                custom_agent: Some(custom_agent(
                    "crf-annotator",
                    "Be a careful annotator.",
                    &["get_crf_form_details", "a_tool_this_build_does_not_have"],
                )),
            },
            |_event| Ok(()),
        )
        .await
        .expect("the turn runs");

        // The model was asked with the custom agent's preamble...
        let requests = provider
            .received_requests()
            .await
            .expect("the requests are recorded");
        let body = body_of(&requests[0]).expect("the body is json");
        assert_eq!(
            body["system"],
            json!([{ "type": "text", "text": "Be a careful annotator." }]),
            "the custom agent's preamble did not reach the provider: {body}"
        );
        // ...and with only the tools it named. The name this build does
        // not have is ignored.
        let tools = body["tools"].as_array().expect("the tools are a list");
        assert_eq!(
            tools.len(),
            1,
            "the model was offered the wrong tools: {body}"
        );
        assert_eq!(tools[0]["name"], "get_crf_form_details");

        // The conversation was created with the preamble as its own
        // prompt: the copy is made when the conversation comes into
        // being.
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let create = requests
            .iter()
            .find(|request| request.url.path() == "/api/agent/conversations")
            .expect("the conversation was created");
        let body: Value = serde_json::from_slice(&create.body).expect("the body is json");
        assert_eq!(
            body["systemPrompt"], "Be a careful annotator.",
            "the preamble did not reach the conversation: {body}"
        );
    }

    /// A viewer that has gone away does not stop the turn.
    ///
    /// The sink fails to deliver every event, as it does when the
    /// window closed or the webview was torn down. The model keeps
    /// working, the reply is produced, and the reply is persisted — the
    /// user who looked away does not lose the answer.
    #[tokio::test]
    async fn a_viewer_that_has_gone_away_does_not_stop_the_turn() {
        // The provider: it shows its reasoning and then answers.
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(streamed(reasoning_frames("two studies, and no missions.")))
            .mount(&provider)
            .await;

        // The server: the conversation, and the credential that points at
        // the provider.
        let server = MockServer::start().await;
        mount_server(
            &server,
            branch_body(),
            credential_body(&provider.uri(), 32_000),
            USER_2,
            QUESTION,
        )
        .await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);

        let outcome = super::run(
            &state,
            &TurnRequest {
                conversation_id: None,
                turn_id: uuid(USER_2),
                text: QUESTION.to_owned(),
                custom_agent: None,
            },
            // Every delivery fails: the viewer is not there.
            |_event| Err::<(), String>("the viewer has gone away".to_owned()),
        )
        .await
        .expect("the turn runs to the end");

        // The reply was persisted, whole, even though nobody was there
        // to watch it arrive.
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let reply = requests
            .iter()
            .find(|request| request.url.path().ends_with("/replies"))
            .expect("the reply was persisted");
        let body = body_of(reply).expect("the body is json");
        assert_eq!(body["turnId"], outcome.turn_id.to_string());
        let parts = body["parts"].as_array().expect("the parts are a list");
        assert_eq!(parts.len(), 2, "the reply was not recorded: {body}");
        assert_eq!(parts[0]["kind"], "reasoning");
        assert_eq!(parts[0]["text"], REASONING);
        assert_eq!(parts[1]["kind"], "text");
        assert_eq!(parts[1]["text"], "two studies, and no missions.");
    }

    #[tokio::test]
    async fn a_tool_call_is_answered_and_the_result_is_replayed_to_the_provider() {
        // The provider: it calls a tool first, and answers once the tool
        // has answered. The two requests are told apart by what they
        // carry — the second one holds the call.
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .and(|request: &Request| !carries_block(request, "tool_use"))
            .respond_with(streamed(tool_frames(CALL, TOOL, "{}")))
            .mount(&provider)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .and(|request: &Request| carries_block(request, "tool_use"))
            .respond_with(streamed(text_frames("there is one project.")))
            .mount(&provider)
            .await;

        // The server: the conversation, the credential, and the projects
        // the tool lists.
        let server = MockServer::start().await;
        mount_server(
            &server,
            branch_body(),
            credential_body(&provider.uri(), 32_000),
            USER_2,
            QUESTION,
        )
        .await;
        Mock::given(method("GET"))
            .and(path("/api/project"))
            .respond_with(ResponseTemplate::new(200).set_body_json(projects_body()))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);
        let (channel, events) = channel();

        let outcome = super::run(
            &state,
            &TurnRequest {
                conversation_id: None,
                turn_id: uuid(USER_2),
                text: QUESTION.to_owned(),
                custom_agent: None,
            },
            move |event| channel.send(event).map_err(|error| error.to_string()),
        )
        .await
        .expect("the turn runs");

        // The tool ran: the server was asked for the projects.
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        assert!(
            requests
                .iter()
                .any(|request| request.url.path() == "/api/project"),
            "the tool did not run: {requests:?}"
        );

        // The reply recorded the call and the result that answered it.
        let reply = requests
            .iter()
            .find(|request| request.url.path().ends_with("/replies"))
            .expect("the reply was persisted");
        let body = body_of(reply).expect("the body is json");
        let parts = body["parts"].as_array().expect("the parts are a list");
        assert_eq!(parts.len(), 3, "the reply was not recorded: {body}");
        assert_eq!(parts[0]["kind"], "tool_call");
        assert_eq!(parts[0]["data"]["callId"], CALL);
        assert_eq!(parts[0]["data"]["name"], TOOL);
        assert_eq!(parts[1]["kind"], "tool_result");
        assert_eq!(parts[1]["data"]["callId"], CALL);
        assert_eq!(parts[1]["data"]["name"], TOOL);
        assert!(
            parts[1]["data"]["output"]
                .as_str()
                .expect("the output is text")
                .contains("AEGIS-1"),
            "the tool's answer was not recorded: {body}"
        );
        assert_eq!(parts[2]["kind"], "text");
        assert_eq!(parts[2]["text"], "there is one project.");

        // The second request carried the call and the result that
        // answered it, and the two are matched.
        let requests = provider
            .received_requests()
            .await
            .expect("the requests are recorded");
        assert_eq!(requests.len(), 2, "the provider was asked twice");
        let body = body_of(&requests[1]).expect("the body is json");
        let blocks = blocks_of(&body);
        let call = blocks
            .iter()
            .find(|block| block["type"] == "tool_use")
            .expect("the call was not replayed");
        assert_eq!(call["name"], TOOL);
        let result = blocks
            .iter()
            .find(|block| block["type"] == "tool_result")
            .expect("the result was not replayed");
        assert_eq!(
            result["tool_use_id"], call["id"],
            "the result does not answer the call: {body}"
        );
        assert!(
            result["content"].to_string().contains("AEGIS-1"),
            "the tool's answer did not reach the model: {body}"
        );

        // The channel carried the call and its answer.
        let events = events.lock().unwrap().clone();
        assert_eq!(
            kinds(&events),
            vec![
                "started",
                "toolCallStarted",
                "toolCallFinished",
                "textDelta",
                "completed"
            ]
        );
        assert_eq!(events[1]["callId"], CALL);
        assert_eq!(events[1]["name"], TOOL);
        assert_eq!(events[2]["callId"], CALL);
        assert_eq!(events[2]["name"], TOOL);
        assert_eq!(events[4]["turnId"], outcome.turn_id.to_string());
    }

    #[tokio::test]
    async fn a_window_that_does_not_fit_summarizes_the_prefix_and_shortens_the_branch() {
        // The provider: it answers the summary with a plain call, and the
        // turn with a streamed one. The two requests are told apart by
        // what they carry, not by the order they arrive in.
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .and(|request: &Request| !is_streamed(request))
            .respond_with(plain(SUMMARY_TEXT))
            .mount(&provider)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .and(|request: &Request| is_streamed(request))
            .respond_with(streamed(text_frames("their missions are listed.")))
            .mount(&provider)
            .await;

        // The server: the conversation, the credential with the tight
        // window, and the summary the turn writes.
        let server = MockServer::start().await;
        mount_server(
            &server,
            branch_body(),
            credential_body(&provider.uri(), TIGHT_WINDOW),
            USER_2,
            QUESTION,
        )
        .await;
        Mock::given(method("POST"))
            .and(path(format!(
                "/api/agent/conversations/{CONVERSATION}/summaries"
            )))
            .respond_with(ResponseTemplate::new(201).set_body_json(summary_body()))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);
        let (channel, events) = channel();

        let outcome = super::run(
            &state,
            &TurnRequest {
                conversation_id: None,
                turn_id: uuid(USER_2),
                text: QUESTION.to_owned(),
                custom_agent: None,
            },
            move |event| channel.send(event).map_err(|error| error.to_string()),
        )
        .await
        .expect("the turn runs");

        // The summary was asked for and stored, keyed by the turn it
        // covers through.
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let summary = requests
            .iter()
            .find(|request| request.url.path().ends_with("/summaries"))
            .expect("the summary was not stored");
        let body = body_of(summary).expect("the body is json");
        assert_eq!(
            body["uptoTurnId"], AGENT_1,
            "the summary covers the wrong turn: {body}"
        );
        assert_eq!(body["text"], SUMMARY_TEXT);

        // The provider was asked twice: once for the summary, once for
        // the turn.
        let requests = provider
            .received_requests()
            .await
            .expect("the requests are recorded");
        assert_eq!(requests.len(), 2, "the provider was asked twice");
        assert!(
            !is_streamed(&requests[0]),
            "the summary is asked for with a plain call"
        );
        let summarizing = body_of(&requests[0]).expect("the body is json");
        assert!(
            summarizing.to_string().contains(FIRST_QUESTION),
            "the summary was not asked for: {summarizing}"
        );

        // The request that followed carried the summary beside the
        // instructions...
        let body = body_of(&requests[1]).expect("the body is json");
        assert_eq!(
            body["system"],
            json!([
                { "type": "text", "text": INSTRUCTIONS },
                { "type": "text", "text": SUMMARY_TEXT },
            ]),
            "the summary did not reach the provider: {body}"
        );
        // ...and the shortened branch: the newest question, and not the
        // turns the summary covers.
        let messages = body["messages"]
            .as_array()
            .expect("the messages are a list");
        assert_eq!(messages.len(), 1, "the branch was not shortened: {body}");
        assert_eq!(messages[0]["content"][0]["text"], QUESTION);
        assert!(
            !body.to_string().contains(FIRST_QUESTION),
            "a turn the summary covers reached the model: {body}"
        );
        assert!(
            !body.to_string().contains(FIRST_ANSWER),
            "a turn the summary covers reached the model: {body}"
        );

        // The turn still ended with its reply.
        let events = events.lock().unwrap().clone();
        assert_eq!(kinds(&events), vec!["started", "textDelta", "completed"]);
        assert_eq!(events[2]["turnId"], outcome.turn_id.to_string());
    }

    // -- the stop ------------------------------------------------------------

    /// A provider that streams an answer and then waits for the client.
    ///
    /// The connection is held open after the last frame, so the turn is
    /// still running when the answer has arrived — and the provider
    /// notices when the client closes the request, which is what a stop
    /// does.
    struct SlowProvider {
        /// The base url the credential points at.
        base_url: String,
        /// Whether the client closed the request.
        closed: Arc<AtomicBool>,
    }

    impl SlowProvider {
        /// Start the provider, streaming the given frames.
        async fn start(frames: Vec<Value>) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0")
                .await
                .expect("the provider listens");
            let address = listener.local_addr().expect("the provider has an address");
            let closed = Arc::new(AtomicBool::new(false));
            let seen = Arc::clone(&closed);

            tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.expect("the provider accepts");
                read_request(&mut socket).await;
                let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n{}",
                sse(&frames)
            );
                if socket.write_all(response.as_bytes()).await.is_err() {
                    return;
                }
                let _ = socket.flush().await;
                // The model is still answering: the connection stays open
                // until the client closes it.
                let mut chunk = [0u8; 1024];
                loop {
                    match socket.read(&mut chunk).await {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                }
                seen.store(true, Ordering::SeqCst);
            });

            Self {
                base_url: format!("http://{address}"),
                closed,
            }
        }

        /// Whether the client closed the request, waiting a moment for it.
        async fn closed(&self) -> bool {
            for _ in 0..100 {
                if self.closed.load(Ordering::SeqCst) {
                    return true;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            false
        }
    }

    /// Read the request: the headers, and the body they announce.
    async fn read_request(socket: &mut TcpStream) {
        let mut buffer = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let Ok(read) = socket.read(&mut chunk).await else {
                return;
            };
            if read == 0 {
                return;
            }
            buffer.extend_from_slice(&chunk[..read]);
            let Some(end) = buffer.windows(4).position(|window| window == b"\r\n\r\n") else {
                continue;
            };
            let headers = String::from_utf8_lossy(&buffer[..end]).to_lowercase();
            let length = headers
                .lines()
                .find_map(|line| line.strip_prefix("content-length:"))
                .and_then(|value| value.trim().parse::<usize>().ok())
                .unwrap_or(0);
            if buffer.len() >= end + 4 + length {
                return;
            }
        }
    }

    #[tokio::test]
    async fn a_stopped_turn_keeps_the_answer_that_had_arrived_and_closes_the_request() {
        // The provider: it streams an answer and then waits, so the turn
        // is still running when the answer has arrived.
        let provider = SlowProvider::start(vec![
            message_start(),
            json!({"type": "content_block_start", "index": 0,
               "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 0,
               "delta": {"type": "text_delta", "text": "looking"}}),
        ])
        .await;

        // The server: the conversation endpoints and the credential.
        let server = MockServer::start().await;
        mount_server(
            &server,
            conversation_body(),
            credential_body(&provider.base_url, 32_000),
            USER_1,
            "hello",
        )
        .await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);
        let events = Arc::new(Mutex::new(Vec::new()));
        let collected = Arc::clone(&events);
        // The stop: the turn is stopped as soon as the answer arrives.
        let turns = state.turns().clone();

        let outcome = super::run(
            &state,
            &TurnRequest {
                conversation_id: None,
                turn_id: uuid(USER_1),
                text: "hello".to_owned(),
                custom_agent: None,
            },
            move |event| {
                collected.lock().unwrap().push(event.clone());
                if matches!(event, AgentEvent::TextDelta { .. }) {
                    turns.stop(uuid(USER_1));
                }
                Ok(())
            },
        )
        .await
        .expect("the turn ran");

        // The turn ends as cancelled, and not as a failure: the user asked
        // for it.
        let events = events.lock().unwrap().clone();
        assert_eq!(events.len(), 3, "the turn's events: {events:?}");
        assert!(matches!(events[0], AgentEvent::Started { .. }));
        assert!(matches!(events[1], AgentEvent::TextDelta { .. }));
        let AgentEvent::Cancelled { turn_id } = &events[2] else {
            panic!("the turn did not end as cancelled: {:?}", events[2]);
        };
        assert_eq!(turn_id, &outcome.turn_id.to_string());

        // The answer that had arrived is in the transcript, and no error is
        // recorded beside it.
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let reply = requests
            .iter()
            .find(|request| request.url.path().ends_with("/replies"))
            .expect("the reply was persisted");
        let body: Value = serde_json::from_slice(&reply.body).expect("the body is json");
        assert_eq!(body["turnId"], outcome.turn_id.to_string());
        let parts = body["parts"].as_array().expect("the reply has parts");
        assert_eq!(
            parts.len(),
            1,
            "the reply carries more than the answer: {body}"
        );
        assert_eq!(parts[0]["kind"], "text");
        assert_eq!(parts[0]["text"], "looking");

        // And the provider's request was closed: the model stopped working.
        assert!(
            provider.closed().await,
            "the request to the provider was not closed"
        );
    }

    #[tokio::test]
    async fn a_turn_stopped_before_the_model_ran_ends_as_cancelled_and_records_nothing() {
        // The provider: it would answer, but the turn never reaches it.
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .mount(&provider)
            .await;

        // The server: the conversation endpoints and the credential.
        let server = MockServer::start().await;
        mount_server(
            &server,
            conversation_body(),
            credential_body(&provider.uri(), 32_000),
            USER_1,
            "hello",
        )
        .await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);
        let events = Arc::new(Mutex::new(Vec::new()));
        let collected = Arc::clone(&events);
        // The stop: the turn is stopped as soon as it starts.
        let turns = state.turns().clone();

        let outcome = super::run(
            &state,
            &TurnRequest {
                conversation_id: None,
                turn_id: uuid(USER_1),
                text: "hello".to_owned(),
                custom_agent: None,
            },
            move |event| {
                collected.lock().unwrap().push(event.clone());
                if matches!(event, AgentEvent::Started { .. }) {
                    turns.stop(uuid(USER_1));
                }
                Ok(())
            },
        )
        .await
        .expect("the turn ran");

        // The turn ends as cancelled.
        let events = events.lock().unwrap().clone();
        assert_eq!(events.len(), 2, "the turn's events: {events:?}");
        assert!(matches!(events[0], AgentEvent::Started { .. }));
        let AgentEvent::Cancelled { turn_id } = &events[1] else {
            panic!("the turn did not end as cancelled: {:?}", events[1]);
        };
        assert_eq!(turn_id, &outcome.turn_id.to_string());

        // The model was never asked, and nothing was recorded: it said
        // nothing.
        let provider_requests = provider
            .received_requests()
            .await
            .expect("the requests are recorded");
        assert!(
            provider_requests.is_empty(),
            "the model was asked: {provider_requests:?}"
        );
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        assert!(
            !requests
                .iter()
                .any(|request| request.url.path().ends_with("/replies")),
            "a reply was recorded: {requests:?}"
        );
    }
}
