//! The run: the agent, the streaming, and the summarization.
//!
//! A run takes the model configuration, the model history, the tool
//! specifications and a sink, runs the agent, and streams the turn's
//! events into the sink as they happen. The agent runs the tool loop
//! itself — the results are not fed back by hand — and the provider's
//! answer together with the tool calls and their results come back
//! with the run, so the caller can persist them.
//!
//! The **history** the run is given carries the conversation's
//! instructions as its first message, so the agent is built **without a
//! preamble of its own**: an agent preamble as well would send the
//! instructions twice.
//!
//! The run asks the model with the history's last message — the user's
//! newest — and gives the agent the messages before it, so the
//! instructions and the summary lead the request and the question ends
//! it.
//!
//! The summarization runs before the request is made, when the
//! estimated cost of the request plus the reserve for the model's own
//! reply exceeds the context window. The summary is written by the
//! conversation's own model, and the result says which group the cut
//! lands at — the caller owns the turn ids and persists the summary.
//!
//! The run keeps what it produced **as it produces it**: the run's own
//! transcript does not exist until the final response, so a run that
//! fails before it would otherwise keep nothing of what the model had
//! already said. A run that ends with an answer takes its parts from
//! the transcript instead — the transcript is the record.
//!
//! The module holds the window arithmetic ([`context_window`],
//! [`reply_reserve`], [`fits`], [`cut_for`]), the summarization
//! ([`summarize`]), the run itself ([`run`]), and what a run produced
//! ([`RunOutcome`], [`RunResult`], [`RunPart`]).

use std::future::Future;
use std::pin::Pin;

use futures::{FutureExt, Stream, StreamExt};
use rig::agent::{AgentBuilder, MultiTurnStreamItem, PromptResponse};
use rig::completion::{CompletionRequest, PromptError};
use rig::memory::{SUMMARIZATION_SYSTEM_PROMPT, serialize_conversation};
use rig::message::{AssistantContent, Message, ToolCall, ToolResult, UserContent};
use rig::streaming::{Item, Part, StreamEvent};

use crate::events::AgentEvent;
use crate::history::{Cut, ModelHistory};
use crate::model::ModelConfig;
use crate::tools::{ToolError, ToolSpec};

/// The window a credential with no measured context window is assumed
/// to have.
///
/// A window assumed too large means the provider rejects the request
/// outright; a window assumed too small only means the conversation is
/// summarized earlier than it had to be. A lossy conversation is better
/// than a failed one.
pub const DEFAULT_CONTEXT_WINDOW: u32 = 32_000;

/// The tokens kept free for the model's own reply.
///
/// The request may not use more than the window less the room kept for
/// the reply: the estimate is an estimate, and the reply is what the
/// window is for.
///
/// This is the **flat** amount: a window below it would leave the
/// request nothing at all to say, so the room kept for the reply is
/// bounded by the window — see [`reply_reserve`].
pub const REPLY_RESERVE_TOKENS: u64 = 4_096;

/// The divisor that bounds the reply's share of the window: a quarter
/// of it at most.
const REPLY_RESERVE_DIVISOR: u64 = 4;

/// How many times the agent may call the model in one turn.
///
/// The agent runs the tool loop itself: the model answers, calls a tool,
/// and answers again with the result, until it answers without asking for
/// a tool. The bound counts those calls.
///
/// The bound is generous because the work is long: an agent mission
/// annotates a form one piece at a time, and every piece costs the model
/// another call. The bound is still a ceiling — the run ends as soon as the
/// model stops asking for tools.
pub const DEFAULT_MAX_TURNS: usize = 100;

/// What the summary request asks the model for.
///
/// The framework's own summarization prompt is the system message; this
/// is the instruction that says what is to be summarized.
const SUMMARY_INSTRUCTIONS: &str = "\
The conversation above is the older part of a branch, and it is about to
leave the model's context. Write the summary that will stand in for it.

Account for: what was asked, what was decided and why, what was found,
what was changed, and what is still to be done. Keep the exact names,
ids, paths, numbers and error messages the conversation used — a later
reader cannot recover them.

Write the summary only. Do not continue the conversation, do not answer
it, and do not ask a question.";

/// The window a request is measured against.
///
/// The credential's own window when it has one, and the assumed one
/// when it has not.
pub fn context_window(config: &ModelConfig) -> u64 {
    u64::from(config.context_window.unwrap_or(DEFAULT_CONTEXT_WINDOW))
}

/// The room kept for the model's own reply.
///
/// The smaller of the flat [`REPLY_RESERVE_TOKENS`] and a quarter of the
/// window, and never below one token: the reply never claims more than a
/// quarter of what the model holds, and a window below the flat reserve
/// still leaves the request room to be made.
///
/// The reply is capped at this, and the history is measured against the
/// window less this, so the two always fit the window together.
pub fn reply_reserve(window: u64) -> u64 {
    REPLY_RESERVE_TOKENS
        .min(window / REPLY_RESERVE_DIVISOR)
        .max(1)
}

/// The room kept for the summary the model writes.
///
/// The summary stands in for the prefix the cut removes, and it rides
/// with the instructions in the request's `system` array — so it is
/// charged against the window **before** the cut is made, and the room
/// it takes is the room the reply gets: the summary is the model's own
/// answer, written under the same cap.
///
/// Charging it up front is what keeps the request inside the window.
/// A cut measured against the window alone leaves room for the reply
/// but none for the summary that replaces what the cut removes — and a
/// summary written afterwards is measured too late.
pub fn summary_reserve(window: u64) -> u64 {
    reply_reserve(window)
}

/// Whether a request of `estimated_tokens` fits `window`.
///
/// The model's own reply is kept free: the request may use the window,
/// but the reply needs what is left of it — and the room the reply gets
/// is bounded by the window, so a small window still has room for both.
pub fn fits(window: u64, estimated_tokens: u64) -> bool {
    estimated_tokens.saturating_add(reply_reserve(window)) <= window
}

/// The prefix of the history that has to go for the request to fit the
/// window.
///
/// `None` when the history already fits, and when it holds no exchange
/// to drop — the instructions and the summary alone, which no summary
/// can replace.
///
/// The room the window keeps for the reply **and** for the summary are
/// both taken off before the cut is made: the summary is measured
/// against the window it will travel in, and it is written after the
/// cut, so a cut that left room for only the reply would overflow the
/// window the moment the summary rode along with the instructions.
pub fn cut_for(window: u64, history: &ModelHistory) -> Option<Cut> {
    if fits(window, history.estimate_tokens()) {
        return None;
    }
    history.cut(
        window
            .saturating_sub(reply_reserve(window))
            .saturating_sub(summary_reserve(window)),
    )
}

/// The summarization a history needed before the request could be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summarization {
    /// The index of the first exchange that survives the cut.
    ///
    /// The dropped prefix is the exchanges `0..group_index`, so the
    /// exchange before it — `group_index - 1` — is the one the summary
    /// covers through. The caller owns the turn ids: it turns
    /// `group_index - 1` into the id of the turn it holds, and persists
    /// the summary against it.
    pub group_index: usize,
    /// The summary the model wrote.
    pub text: String,
}

/// One part of the model's reply.
#[derive(Debug, Clone, PartialEq)]
pub enum RunPart {
    /// Text the model wrote.
    Text {
        /// The text.
        text: String,
    },
    /// Reasoning the model showed.
    Reasoning {
        /// The reasoning.
        text: String,
    },
    /// A tool the model called.
    ToolCall {
        /// The call's id — the same id the result answers.
        call_id: String,
        /// The tool's name.
        name: String,
        /// The arguments the model passed.
        arguments: serde_json::Value,
    },
    /// The result of a called tool.
    ToolResult {
        /// The call's id.
        call_id: String,
        /// The tool's name.
        name: String,
        /// What the tool returned.
        output: String,
    },
}

/// What a run produced: the model's answer, and the parts of the reply.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunResult {
    /// The model's answer: the text of the turn that finished the run.
    pub text: String,
    /// The parts of the reply, in the order the model produced them.
    pub parts: Vec<RunPart>,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq)]
pub enum RunOutcome {
    /// The turn finished: the model answered.
    Completed(RunResult),
    /// The turn failed part way through.
    ///
    /// The failure has already been reported to the sink as a `failed`
    /// event. What the turn had produced before it failed is kept, so
    /// the caller can persist what the user can already see.
    Failed {
        /// What went wrong.
        message: String,
        /// What the turn had produced before it failed: its parts, and
        /// its text — what the model had said when it failed.
        partial: RunResult,
    },
    /// The turn was stopped.
    ///
    /// A stop is not a failure: something asked the run to stop, and
    /// the run stopped. What it had produced is kept, so the caller
    /// can persist the answer that had arrived.
    Cancelled {
        /// What the turn had produced before it was stopped: its parts,
        /// and its text — what the model had said when it was stopped.
        partial: RunResult,
    },
}

/// The future that resolves when the run is asked to stop.
///
/// The runner does not know what a cancellation is: it is told that
/// something asked the run to stop, and it stops. The caller owns what
/// that something is — a signal, a channel, a flag.
pub type Cancellation = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Why a run could not be made.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RunError {
    /// A tool's specification was refused by the framework, so the tool
    /// was never registered and the run never started.
    #[error("a tool was refused: {0}")]
    Tool(#[from] ToolError),
    /// The history holds no message for the turn to answer.
    #[error("the history holds no user message for the turn to answer")]
    NoPrompt,
    /// The sink refused an event, so the run stopped where it was.
    #[error("the sink refused an event: {0}")]
    Sink(String),
    /// The summary could not be written, so the request could not be
    /// made against the shortened branch.
    #[error("the summary could not be written: {0}")]
    Summary(String),
}

/// Summarize the older part of the branch, when the request does not
/// fit the window.
///
/// `None` when the history already fits the window, and when it holds
/// no exchange to drop.
///
/// The summary is written by the conversation's own model: it is asked
/// to account for the turns that are about to be dropped, and its
/// answer becomes the summary's text. The result says which group the
/// cut lands at, and the caller turns that index into the turn id it
/// owns — it rebuilds the history against the shortened branch and
/// persists the summary, keyed by the turn it covers through.
pub async fn summarize(
    config: &ModelConfig,
    history: &ModelHistory,
) -> Result<Option<Summarization>, RunError> {
    let window = context_window(config);
    let Some(cut) = cut_for(window, history) else {
        return Ok(None);
    };
    let text = write_summary(config, &cut.messages).await?;
    Ok(Some(Summarization {
        group_index: cut.group_index,
        text,
    }))
}

/// The run.
///
/// The agent is built **without a preamble**: the history already
/// carries the conversation's instructions as its first message, and an
/// agent preamble as well would send the instructions twice.
///
/// The events go into `sink` as they happen. The `started` event is
/// **not** one of them: the caller sends it, because it carries the
/// conversation's id and the reply's turn id, which the caller owns.
/// `turn_id` is that same turn id: the completion event carries it.
///
/// The outcome says how the run ended. An error is a failure **before
/// the turn could start** — a refused tool, a history with nothing to
/// answer — and nothing was streamed then. A failure *during* the turn
/// is reported to the sink as a `failed` event and comes back as
/// [`RunOutcome::Failed`].
///
/// The runner does not know what the caller has already sent, so it
/// leaves the error to the caller: a caller that has sent its
/// `started` event decides whether the error becomes a `failed` event
/// of its own or a rejection.
pub async fn run<S>(
    config: &ModelConfig,
    history: &ModelHistory,
    tools: Vec<ToolSpec>,
    turn_id: &str,
    sink: S,
    cancel: Cancellation,
) -> Result<RunOutcome, RunError>
where
    S: FnMut(AgentEvent) -> Result<(), String> + Send,
{
    let (prompt, prior) = split_prompt(history)?;
    let dynamic_tools = crate::tools::into_dynamic_tools(tools)?;
    // The request always carries an output cap: the provider's wire
    // refuses a request without one, and the room the window keeps free
    // for the reply is the cap — the reply never claims more than the
    // window has left for it.
    let agent = AgentBuilder::new(config.model())
        .dynamic_tools(dynamic_tools)
        .default_max_turns(DEFAULT_MAX_TURNS)
        .max_tokens(reply_reserve(context_window(config)))
        .build();

    // The history carries the conversation's instructions as its first
    // message, so the agent is given no preamble of its own: the
    // instructions would travel twice.
    let stream = agent
        .prompt(prompt)
        .history(prior)
        .without_preamble()
        .stream();

    drive(stream, turn_id, sink, cancel).await
}

/// The run's stream, consumed.
///
/// The events go into `sink` as they happen, and the parts the run
/// produced are kept as the stream produces them: the run's own
/// transcript does not exist until the final response, so a run that
/// fails before it would otherwise lose what the model had already
/// said.
///
/// The run stops when the cancellation resolves. What it had produced
/// is kept, and the run says that it was cancelled rather than that it
/// failed: a stop is something that was asked for.
async fn drive<S>(
    stream: impl Stream<Item = Result<MultiTurnStreamItem, PromptError>>,
    turn_id: &str,
    mut sink: S,
    cancel: Cancellation,
) -> Result<RunOutcome, RunError>
where
    S: FnMut(AgentEvent) -> Result<(), String> + Send,
{
    futures::pin_mut!(stream);
    // The cancellation is a future the caller owns. It is fused so
    // that the loop below can poll it beside the model's stream.
    let cancel = cancel.fuse();
    futures::pin_mut!(cancel);

    let mut parts = Parts::default();
    let mut result = RunResult::default();
    let mut answered = false;

    loop {
        let item = futures::select! {
            item = stream.next().fuse() => item,
            _ = &mut cancel => {
                sink(AgentEvent::Cancelled {
                    turn_id: turn_id.to_owned(),
                })
                .map_err(RunError::Sink)?;
                return Ok(RunOutcome::Cancelled {
                    partial: parts.into_result(),
                });
            }
        };
        let Some(item) = item else {
            break;
        };
        let item = match item {
            Ok(item) => item,
            Err(error) => {
                let message = error.to_string();
                sink(AgentEvent::Failed {
                    message: message.clone(),
                })
                .map_err(RunError::Sink)?;
                return Ok(RunOutcome::Failed {
                    message,
                    partial: parts.into_result(),
                });
            }
        };
        parts.push(&item);
        if let MultiTurnStreamItem::FinalResponse(response) = &item {
            result = run_result(response);
            answered = true;
        }
        if let Some(event) = event_for(&item, turn_id) {
            sink(event).map_err(RunError::Sink)?;
        }
    }

    if !answered {
        let message = "the run ended without an answer".to_owned();
        sink(AgentEvent::Failed {
            message: message.clone(),
        })
        .map_err(RunError::Sink)?;
        return Ok(RunOutcome::Failed {
            message,
            partial: parts.into_result(),
        });
    }

    Ok(RunOutcome::Completed(result))
}

/// The parts a run has produced, as the stream produced them.
///
/// The run's own transcript does not exist until the final response, so
/// a run that fails before it keeps what it had produced: the text and
/// the reasoning the model streamed, the tools it called and the
/// results that answered them, in the order the model produced them.
///
/// The shape is the one [`run_result`] reads from the transcript: the
/// text of one block is one part, the reasoning of one block is one
/// part, and a block that ends — or a change of kind — starts a new
/// one. A run that ends with an answer takes its parts from the
/// transcript instead — the transcript is the record — and this is only
/// what a run that failed keeps.
#[derive(Debug, Default)]
struct Parts {
    parts: Vec<RunPart>,
    /// The block the part in progress belongs to, while one is in
    /// progress.
    open: Option<Part>,
}

impl Parts {
    /// Fold one item of the run's stream into the parts.
    fn push(&mut self, item: &MultiTurnStreamItem) {
        match item {
            MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Text {
                part,
                text,
            })) => self.push_text(*part, text),
            MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Reasoning {
                part,
                text,
            })) => self.push_reasoning(*part, text),
            MultiTurnStreamItem::ToolCall { tool_call } => {
                self.parts.push(tool_call_part(tool_call));
                self.open = None;
            }
            MultiTurnStreamItem::ToolResult { tool_result } => {
                self.parts.push(tool_result_part(tool_result));
                self.open = None;
            }
            _ => {}
        }
    }

    /// The text the model streamed, added to the text in progress.
    ///
    /// The text in progress is the block the model is still streaming.
    /// Another block starts a part of its own, and so does text of
    /// another kind.
    fn push_text(&mut self, part: Part, text: &str) {
        if self.open == Some(part)
            && let Some(RunPart::Text { text: open }) = self.parts.last_mut()
        {
            open.push_str(text);
            return;
        }
        self.parts.push(RunPart::Text {
            text: text.to_owned(),
        });
        self.open = Some(part);
    }

    /// The reasoning the model showed, added to the reasoning in progress.
    fn push_reasoning(&mut self, part: Part, text: &str) {
        if self.open == Some(part)
            && let Some(RunPart::Reasoning { text: open }) = self.parts.last_mut()
        {
            open.push_str(text);
            return;
        }
        self.parts.push(RunPart::Reasoning {
            text: text.to_owned(),
        });
        self.open = Some(part);
    }

    /// The parts, and the text among them.
    fn into_result(self) -> RunResult {
        let text = self
            .parts
            .iter()
            .filter_map(|part| match part {
                RunPart::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        RunResult {
            text,
            parts: self.parts,
        }
    }
}

/// The message the run asks with, and the history that precedes it.
///
/// The history ends with the message the turn answers — the user's
/// newest message. The run asks the model with it and gives the agent
/// the messages before it, so the conversation's instructions and the
/// summary lead the request and the question ends it.
fn split_prompt(history: &ModelHistory) -> Result<(Message, Vec<Message>), RunError> {
    let messages = history.messages();
    let Some((last, prior)) = messages.split_last() else {
        return Err(RunError::NoPrompt);
    };
    if !is_user_turn(last) {
        return Err(RunError::NoPrompt);
    }
    Ok((last.clone(), prior.to_vec()))
}

/// Whether the message is the user's own: a user message that carries no
/// tool result.
fn is_user_turn(message: &Message) -> bool {
    let Message::User { content } = message else {
        return false;
    };
    !content
        .iter()
        .any(|item| matches!(item, UserContent::ToolResult(_)))
}

/// The event one item of the framework's turn stream carries.
///
/// The **call** is reported when the model has made it — every call it
/// makes is reported, and always before the result that answers it.
/// `None` for the items that carry no event of their own: the usage
/// reports, the live tool output, the committed calls and the retried
/// turns.
fn event_for(item: &MultiTurnStreamItem, turn_id: &str) -> Option<AgentEvent> {
    match item {
        MultiTurnStreamItem::StreamAssistantItem(Item::Event(event)) => match event {
            StreamEvent::Text { text, .. } => Some(AgentEvent::TextDelta { text: text.clone() }),
            StreamEvent::Reasoning { text, .. } => {
                Some(AgentEvent::ReasoningDelta { text: text.clone() })
            }
            _ => None,
        },
        MultiTurnStreamItem::ToolCall { tool_call } => Some(AgentEvent::ToolCallStarted {
            call_id: tool_call.id.to_string(),
            name: tool_call.function.name.as_str().to_owned(),
            arguments: tool_call.function.arguments_value(),
        }),
        MultiTurnStreamItem::ToolResult { tool_result } => Some(AgentEvent::ToolCallFinished {
            call_id: tool_result.call.to_string(),
            name: tool_result.name.as_str().to_owned(),
            output: result_text(tool_result),
        }),
        MultiTurnStreamItem::FinalResponse(_) => Some(AgentEvent::Completed {
            turn_id: turn_id.to_owned(),
        }),
        _ => None,
    }
}

/// What the run produced: the model's answer and the parts of the reply.
///
/// The run's own transcript is the record: the assistant's text, its
/// reasoning, the tools it called and the results that answered them,
/// in the order the model produced them. The user's own message is not
/// part of the reply and is left out.
fn run_result(response: &PromptResponse) -> RunResult {
    let mut parts = Vec::new();
    for message in response.messages() {
        match message {
            Message::Assistant(turn) => {
                for content in &turn.content {
                    match content {
                        AssistantContent::Text(text) => {
                            parts.push(RunPart::Text {
                                text: text.text.clone(),
                            });
                        }
                        AssistantContent::Reasoning(reasoning) => {
                            parts.push(RunPart::Reasoning {
                                text: reasoning.text.clone(),
                            });
                        }
                        AssistantContent::ToolCall(call) => {
                            parts.push(tool_call_part(call));
                        }
                        _ => {}
                    }
                }
            }
            Message::User { content } => {
                for item in content {
                    let UserContent::ToolResult(result) = item else {
                        continue;
                    };
                    parts.push(tool_result_part(result));
                }
            }
            Message::System { .. } => {}
        }
    }
    RunResult {
        text: response.output(),
        parts,
    }
}

/// The part a tool call is.
///
/// The call and its result are read from two places — the stream, as
/// the model makes them, and the transcript, as the record — and both
/// read them the same way.
fn tool_call_part(call: &ToolCall) -> RunPart {
    RunPart::ToolCall {
        call_id: call.id.to_string(),
        name: call.function.name.as_str().to_owned(),
        arguments: call.function.arguments_value(),
    }
}

/// The part a tool result is.
fn tool_result_part(result: &ToolResult) -> RunPart {
    RunPart::ToolResult {
        call_id: result.call.to_string(),
        name: result.name.as_str().to_owned(),
        output: result_text(result),
    }
}

/// What a tool's result says, as the model reads it.
///
/// A result the tool wrote as JSON reads as its JSON text, and a
/// failure reads as the tool's own message — the framework's default
/// mapping, which would replace it with a kind-level placeholder, is
/// not what the conversion does.
fn result_text(result: &ToolResult) -> String {
    result
        .content
        .iter()
        .map(|content| content.to_text("[an image]"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The request the summary is asked for.
///
/// The request always carries an output cap: the provider's wire refuses
/// a request without one. The summary is the model's own reply, so the
/// cap is the room the window keeps free for a reply.
fn summary_request(config: &ModelConfig, messages: &[Message]) -> CompletionRequest {
    let prompt = format!(
        "<conversation>\n{}\n</conversation>\n\n{}",
        serialize_conversation(messages),
        SUMMARY_INSTRUCTIONS,
    );
    CompletionRequest::new(Message::user(prompt))
        .preamble(SUMMARIZATION_SYSTEM_PROMPT)
        .max_tokens(summary_reserve(context_window(config)))
}

/// The summary the model wrote for the messages that are about to be
/// dropped.
async fn write_summary(config: &ModelConfig, messages: &[Message]) -> Result<String, RunError> {
    let request = summary_request(config, messages);
    let model = config.model();
    let response = model
        .call(request)
        .await
        .map_err(|error| RunError::Summary(error.to_string()))?;
    let text = AssistantContent::concat_text(&response.choice);
    let text = text.trim();
    if text.is_empty() {
        return Err(RunError::Summary("the model wrote no summary".to_owned()));
    }
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests {
    use futures::StreamExt;
    use futures::executor::block_on;
    use futures::stream;
    use rig::agent::{MultiTurnStreamItem, PromptResponse};
    use rig::completion::PromptError;
    use rig::error::ProviderError;
    use rig::memory::HeuristicTokenCounter;
    use rig::message::{
        AssistantContent, AssistantMessage, CallId, Message, ToolCall, ToolFunction, ToolName,
        ToolResult, ToolResultContent, UserContent,
    };
    use rig::streaming::{Item, Part, StreamEvent};
    use serde_json::json;

    use super::{
        DEFAULT_CONTEXT_WINDOW, REPLY_RESERVE_TOKENS, RunOutcome, RunPart, context_window, cut_for,
        event_for, fits, reply_reserve, summary_reserve,
    };
    use crate::events::AgentEvent;
    use crate::history::HistoryBuilder;
    use crate::model::ModelConfig;

    /// A credential the way the server hands one over.
    fn config(context_window: Option<u32>) -> ModelConfig {
        ModelConfig {
            base_url: "http://localhost:11434/v1".to_owned(),
            api_key: "sk-secret".to_owned(),
            model_id: "qwen3-coder".to_owned(),
            context_window,
        }
    }

    /// A branch of two exchanges, with the conversation's instructions.
    fn branch() -> crate::history::ModelHistory {
        HistoryBuilder::new()
            .preamble("instructions")
            .user("one")
            .assistant_text("first")
            .user("two")
            .assistant_text("second")
            .build()
    }

    /// A branch of three exchanges, with the conversation's instructions.
    fn longer_branch() -> crate::history::ModelHistory {
        HistoryBuilder::new()
            .preamble("instructions")
            .user("one")
            .assistant_text("first")
            .user("two")
            .assistant_text("second")
            .user("three")
            .assistant_text("third")
            .build()
    }

    /// What a list of messages costs, as the window measures it.
    fn cost(messages: &[Message]) -> u64 {
        let counter = HeuristicTokenCounter::default();
        messages
            .iter()
            .map(|message| counter.count(message) as u64)
            .sum()
    }

    /// A text delta, as the stream carries it.
    fn text_delta(part: u32, text: &str) -> MultiTurnStreamItem {
        MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Text {
            part: Part::new(part),
            text: text.to_owned(),
        }))
    }

    /// A reasoning delta, as the stream carries it.
    fn reasoning_delta(part: u32, text: &str) -> MultiTurnStreamItem {
        MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Reasoning {
            part: Part::new(part),
            text: text.to_owned(),
        }))
    }

    /// A cancellation that never fires: the run goes on as it would.
    fn never_cancelled() -> super::Cancellation {
        Box::pin(std::future::pending())
    }

    /// The call the model makes, and the result that answers it.
    fn a_call() -> (ToolCall, ToolResult) {
        let call = ToolCall::new(
            CallId::from_wire("call-1"),
            ToolFunction::new(ToolName::new("list_projects").unwrap(), json!({})),
        );
        let result = ToolResult {
            call: call.id.clone(),
            name: call.function.name.clone(),
            content: vec![ToolResultContent::json(json!([]))],
            is_error: false,
        };
        (call, result)
    }

    /// The text the model streamed, in the pieces it streamed it in.
    fn in_pieces(text: &str) -> Vec<String> {
        let mut pieces = Vec::new();
        let mut piece = String::new();
        for character in text.chars() {
            piece.push(character);
            if piece.chars().count() == 3 {
                pieces.push(std::mem::take(&mut piece));
            }
        }
        if !piece.is_empty() {
            pieces.push(piece);
        }
        pieces
    }

    /// The stream the turn that committed the transcript produced.
    ///
    /// The model streams its text and its reasoning in pieces, and the
    /// framework reports the calls it committed and the results that
    /// answered them once the turn is over.
    fn the_stream_of(transcript: &PromptResponse) -> Vec<MultiTurnStreamItem> {
        let mut items = Vec::new();
        for message in transcript.messages() {
            match message {
                Message::Assistant(turn) => {
                    for (index, content) in turn.content.iter().enumerate() {
                        let part = index as u32;
                        match content {
                            AssistantContent::Text(text) => {
                                for piece in in_pieces(&text.text) {
                                    items.push(text_delta(part, &piece));
                                }
                            }
                            AssistantContent::Reasoning(reasoning) => {
                                for piece in in_pieces(&reasoning.text) {
                                    items.push(reasoning_delta(part, &piece));
                                }
                            }
                            AssistantContent::ToolCall(call) => {
                                items.push(MultiTurnStreamItem::ToolCall {
                                    tool_call: call.clone(),
                                });
                            }
                            _ => {}
                        }
                    }
                }
                Message::User { content } => {
                    for item in content {
                        let UserContent::ToolResult(result) = item else {
                            continue;
                        };
                        items.push(MultiTurnStreamItem::ToolResult {
                            tool_result: result.clone(),
                        });
                    }
                }
                Message::System { .. } => {}
            }
        }
        items
    }

    #[test]
    fn an_unmeasured_credential_is_assumed_to_have_a_small_window() {
        assert_eq!(context_window(&config(None)), 32_000);
        assert_eq!(DEFAULT_CONTEXT_WINDOW, 32_000);
    }

    #[test]
    fn a_measured_credential_keeps_its_own_window() {
        assert_eq!(context_window(&config(Some(200_000))), 200_000);
    }

    #[test]
    fn the_models_own_reply_is_kept_free() {
        // A request that uses the whole window does not fit: the reply
        // needs the reserve.
        assert!(!fits(32_000, 32_000));
        // One token short of the window, less the reserve, fits exactly.
        assert!(fits(32_000, 32_000 - REPLY_RESERVE_TOKENS));
        // One token more does not.
        assert!(!fits(32_000, 32_000 - REPLY_RESERVE_TOKENS + 1));
    }

    #[test]
    fn the_reply_is_kept_free_within_the_window() {
        // A window that holds the flat reserve keeps it: a quarter of
        // 32,000 is 8,000, and the flat 4,096 is the smaller of the two.
        assert_eq!(reply_reserve(32_000), 4_096);
        // A window below it keeps a quarter of itself: the reply never
        // claims more than a quarter of what the model holds.
        assert_eq!(reply_reserve(2_048), 512);
        assert_eq!(reply_reserve(4_096), 1_024);
        // The room is never nothing at all.
        assert_eq!(reply_reserve(0), 1);
        assert_eq!(reply_reserve(1), 1);
    }

    #[test]
    fn an_unmeasured_credential_keeps_the_flat_reserve() {
        // The window a credential with no measured one is assumed to
        // have: the reply's room is the flat reserve, as it has always
        // been.
        assert_eq!(reply_reserve(context_window(&config(None))), 4_096);
    }

    #[test]
    fn a_window_below_the_flat_reserve_still_leaves_room_for_a_request() {
        // A 2,048-token window keeps a quarter of itself — 512 tokens —
        // for the reply, so a request of 1,536 tokens still fits. The
        // flat reserve would have left the request nothing to say.
        assert!(fits(2_048, 1_536));
        // One token more does not.
        assert!(!fits(2_048, 1_537));
    }

    #[test]
    fn a_history_that_fits_needs_no_cut() {
        // A 44-token window keeps 11 tokens for the reply and 33 for
        // the history, and the branch costs 29.
        let history = branch();

        assert!(cut_for(44, &history).is_none());
    }

    #[test]
    fn the_run_can_be_driven_from_a_task() {
        fn assert_send<T: Send>(_: T) {}

        // The desktop drives the run from a spawned task, so the future
        // it awaits has to be `Send`.
        let config = config(None);
        let history = branch();
        let future = super::run(
            &config,
            &history,
            Vec::new(),
            "turn-1",
            |_event: AgentEvent| Ok::<(), String>(()),
            never_cancelled(),
        );

        assert_send(future);
    }

    #[test]
    fn the_cut_lands_at_the_first_exchange_that_survives() {
        // A 36-token window keeps 9 tokens for the reply and 27 for the
        // history, and the branch costs 29: the oldest exchange — 11
        // tokens — goes, and the 18 that are left still fit.
        let history = branch();

        let cut = cut_for(36, &history).expect("the history does not fit");

        // The oldest exchange goes first, and the cut lands on the
        // exchange that survives it.
        assert_eq!(cut.group_index, 1);
        assert_eq!(cut.messages.len(), 2);
    }

    #[test]
    fn the_summary_request_carries_the_output_cap() {
        // The provider's wire refuses a request that carries no output
        // cap, and the summary is the model's own reply: it is capped at
        // the room the window keeps free for a reply.
        let request = super::summary_request(&config(None), &[]);

        assert_eq!(request.max_tokens, Some(REPLY_RESERVE_TOKENS));
    }

    #[test]
    fn the_summary_room_is_charged_before_the_cut() {
        // A 52-token window keeps 13 tokens for the reply and 13 for
        // the summary. The branch costs 41, so it does not fit — and the
        // room the summary takes is charged before the cut is made, so
        // the cut drops two exchanges rather than one.
        let history = longer_branch();
        let window = 52;

        let cut = cut_for(window, &history).expect("the history does not fit");

        assert_eq!(cut.group_index, 2);
    }

    #[test]
    fn the_request_after_the_cut_fits_the_window() {
        // What the request carries: the instructions, the summary that
        // stands in for the dropped prefix, and the branch that is
        // left. The reply takes its own room out of the same window, so
        // all three have to fit together.
        let history = longer_branch();
        let window = 52;

        let cut = cut_for(window, &history).expect("the history does not fit");
        let remaining = history.estimate_tokens() - cost(&cut.messages);

        assert!(
            remaining + summary_reserve(window) + reply_reserve(window) <= window,
            "the request does not fit the window: {remaining} + {} + {} > {window}",
            summary_reserve(window),
            reply_reserve(window),
        );
    }

    #[test]
    fn the_newest_question_is_never_cut() {
        // A window far too small for the branch: the cut takes every
        // exchange but the newest, so the run still has a question to
        // answer. A branch that does not fit is lossy, not failed.
        let history = branch();
        let window = 20;

        let cut = cut_for(window, &history).expect("the history does not fit");

        // The oldest exchange goes and the user's own question stays.
        assert_eq!(cut.group_index, 1);
    }

    #[test]
    fn a_branch_of_one_question_is_not_cut() {
        // There is nothing to drop but the question itself, so there is
        // no cut: the request is made against the branch as it is, and
        // the provider refuses it if it does not fit.
        let history = HistoryBuilder::new()
            .preamble("instructions")
            .user("only")
            .build();

        assert!(cut_for(8, &history).is_none());
    }

    #[test]
    fn the_summary_request_is_capped_by_the_window_too() {
        // A small window caps the summary at a quarter of itself, like
        // every other reply.
        let request = super::summary_request(&config(Some(2_048)), &[]);

        assert_eq!(request.max_tokens, Some(512));
    }

    #[test]
    fn a_text_delta_is_a_text_delta() {
        let item = MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Text {
            part: Part::new(0),
            text: "Hello".to_owned(),
        }));

        assert_eq!(
            event_for(&item, ""),
            Some(AgentEvent::TextDelta {
                text: "Hello".to_owned()
            })
        );
    }

    #[test]
    fn a_reasoning_delta_is_a_reasoning_delta() {
        let item = MultiTurnStreamItem::StreamAssistantItem(Item::Event(StreamEvent::Reasoning {
            part: Part::new(0),
            text: "thinking".to_owned(),
        }));

        assert_eq!(
            event_for(&item, ""),
            Some(AgentEvent::ReasoningDelta {
                text: "thinking".to_owned()
            })
        );
    }

    #[test]
    fn a_tool_call_is_announced_and_then_reported_with_its_output() {
        let call = ToolCall::new(
            CallId::from_wire("call-1"),
            ToolFunction::new(ToolName::new("list_projects").unwrap(), json!({})),
        );
        let started = MultiTurnStreamItem::ToolCall {
            tool_call: call.clone(),
        };
        let finished = MultiTurnStreamItem::ToolResult {
            tool_result: ToolResult {
                call: call.id,
                name: call.function.name,
                content: vec![ToolResultContent::json(json!([]))],
                is_error: false,
            },
        };

        assert_eq!(
            event_for(&started, ""),
            Some(AgentEvent::ToolCallStarted {
                call_id: "call-1".to_owned(),
                name: "list_projects".to_owned(),
                arguments: json!({}),
            })
        );
        assert_eq!(
            event_for(&finished, ""),
            Some(AgentEvent::ToolCallFinished {
                call_id: "call-1".to_owned(),
                name: "list_projects".to_owned(),
                output: "[]".to_owned(),
            })
        );
    }

    #[test]
    fn a_failing_tool_reports_its_own_message_to_the_model_and_to_the_caller() {
        // The framework's default mapping would replace the tool's own
        // message with a kind-level placeholder. The conversion does
        // not go through it, so the message the tool wrote is what the
        // model reads — and what the caller is told.
        let result = ToolResult {
            call: CallId::from_wire("call-1"),
            name: ToolName::new("find_project").unwrap(),
            content: vec![ToolResultContent::text("no project has the code AEGIS-1")],
            is_error: true,
        };
        let item = MultiTurnStreamItem::ToolResult {
            tool_result: result,
        };

        assert_eq!(
            event_for(&item, ""),
            Some(AgentEvent::ToolCallFinished {
                call_id: "call-1".to_owned(),
                name: "find_project".to_owned(),
                output: "no project has the code AEGIS-1".to_owned(),
            })
        );
    }

    #[test]
    fn the_terminal_response_completes_the_turn_with_its_turn_id() {
        let item = MultiTurnStreamItem::FinalResponse(rig::agent::PromptResponse::new(
            "done",
            Default::default(),
        ));

        assert_eq!(
            event_for(&item, "turn-1"),
            Some(AgentEvent::Completed {
                turn_id: "turn-1".to_owned()
            })
        );
    }

    #[test]
    fn the_items_that_carry_no_event_carry_none() {
        let call = ToolCall::new(
            CallId::from_wire("call-1"),
            ToolFunction::new(ToolName::new("list_projects").unwrap(), json!({})),
        );

        assert_eq!(
            event_for(
                &MultiTurnStreamItem::ToolExecutionStarted { tool_call: call },
                ""
            ),
            None
        );
    }

    #[test]
    fn a_parts_list_holds_the_reply_in_the_order_the_model_produced_it() {
        // The run's own transcript is the record: the assistant's
        // blocks and the results that answered them, in order. The
        // user's own message is not part of the reply and is left out.
        let mut response = rig::agent::PromptResponse::new("there are none", Default::default());
        response.messages = vec![
            Message::user("list the projects"),
            Message::Assistant(AssistantMessage::new(vec![
                AssistantContent::text("looking"),
                AssistantContent::ToolCall(ToolCall::new(
                    CallId::from_wire("call-1"),
                    ToolFunction::new(ToolName::new("list_projects").unwrap(), json!({})),
                )),
            ])),
            Message::tool_results(vec![ToolResult {
                call: CallId::from_wire("call-1"),
                name: ToolName::new("list_projects").unwrap(),
                content: vec![ToolResultContent::json(json!([]))],
                is_error: false,
            }]),
        ];

        let result = super::run_result(&response);

        assert_eq!(result.text, "there are none");
        assert_eq!(
            result.parts,
            vec![
                RunPart::Text {
                    text: "looking".to_owned(),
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
            ]
        );
    }

    #[test]
    fn a_run_that_fails_mid_turn_keeps_what_it_produced() {
        // The model has thought, answered, called a tool and read its
        // result when the provider gives up. The reply the user has
        // already seen must not be lost with the failure.
        let (call, result) = a_call();
        let items = vec![
            Ok(reasoning_delta(0, "thinking")),
            Ok(text_delta(1, "looking")),
            Ok(MultiTurnStreamItem::ToolCall { tool_call: call }),
            Ok(MultiTurnStreamItem::ToolResult {
                tool_result: result,
            }),
            Err(PromptError::Provider(ProviderError::Provider(
                "the provider gave up".to_owned(),
            ))),
        ];

        let outcome = block_on(super::drive(
            stream::iter(items),
            "turn-1",
            |_event: AgentEvent| Ok::<(), String>(()),
            never_cancelled(),
        ))
        .expect("the run did not fail");

        let RunOutcome::Failed { message, partial } = outcome else {
            panic!("the run did not fail");
        };
        assert_eq!(message, "ProviderError: the provider gave up");
        assert_eq!(partial.text, "looking");
        assert_eq!(
            partial.parts,
            vec![
                RunPart::Reasoning {
                    text: "thinking".to_owned(),
                },
                RunPart::Text {
                    text: "looking".to_owned(),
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
            ]
        );
    }

    #[test]
    fn a_run_that_ends_without_an_answer_keeps_what_it_produced() {
        // The stream ended without the final response: the answer the
        // model had already given is still the reply's own.
        let items = vec![
            Ok(reasoning_delta(0, "thinking")),
            Ok(text_delta(1, "looking")),
        ];

        let outcome = block_on(super::drive(
            stream::iter(items),
            "turn-1",
            |_event: AgentEvent| Ok::<(), String>(()),
            never_cancelled(),
        ))
        .expect("the run did not fail");

        let RunOutcome::Failed { message, partial } = outcome else {
            panic!("the run did not fail");
        };
        assert_eq!(message, "the run ended without an answer");
        assert_eq!(
            partial.parts,
            vec![
                RunPart::Reasoning {
                    text: "thinking".to_owned(),
                },
                RunPart::Text {
                    text: "looking".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn a_run_that_is_stopped_keeps_what_it_had_produced_and_says_it_was_cancelled() {
        // The model is still answering: the stream never ends.
        let items = vec![
            Ok(reasoning_delta(0, "thinking")),
            Ok(text_delta(1, "looking")),
        ];
        let stream = stream::iter(items).chain(stream::pending());

        // The run is stopped as soon as the model has said something.
        let (stop, stopped) = futures::channel::oneshot::channel::<()>();
        let mut stop = Some(stop);
        let cancel: super::Cancellation = Box::pin(async move {
            let _ = stopped.await;
        });

        let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let collected = std::sync::Arc::clone(&events);
        let sink = move |event: AgentEvent| {
            collected.lock().unwrap().push(event.clone());
            if matches!(event, AgentEvent::TextDelta { .. })
                && let Some(stop) = stop.take()
            {
                let _ = stop.send(());
            }
            Ok::<(), String>(())
        };

        let outcome =
            block_on(super::drive(stream, "turn-1", sink, cancel)).expect("the run was stopped");

        // A stop is not a failure: the run says that it was cancelled.
        let RunOutcome::Cancelled { partial } = outcome else {
            panic!("the run was not cancelled");
        };
        assert_eq!(partial.text, "looking");
        assert_eq!(
            partial.parts,
            vec![
                RunPart::Reasoning {
                    text: "thinking".to_owned(),
                },
                RunPart::Text {
                    text: "looking".to_owned(),
                },
            ]
        );

        let events = events.lock().unwrap().clone();
        assert!(
            events.iter().any(
                |event| matches!(event, AgentEvent::Cancelled { turn_id } if turn_id == "turn-1")
            ),
            "the cancellation was not reported: {events:?}"
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, AgentEvent::Failed { .. })),
            "a stop is not a failure: {events:?}"
        );
    }

    #[test]
    fn the_parts_the_stream_carries_are_the_parts_the_transcript_holds() {
        // The run's own transcript is the record: the assistant's
        // blocks and the results that answered them, in order. The parts
        // a run keeps as the stream produces them have to be the same
        // parts, or a run that fails would lose what the record holds.
        let (call, result) = a_call();
        let mut response = PromptResponse::new("there are none", Default::default());
        response.messages = vec![
            Message::user("list the projects"),
            Message::Assistant(AssistantMessage::new(vec![
                AssistantContent::reasoning("thinking"),
                AssistantContent::text("looking"),
                AssistantContent::ToolCall(call),
            ])),
            Message::tool_results(vec![result]),
            Message::Assistant(AssistantMessage::new(vec![AssistantContent::text(
                "there are none",
            )])),
        ];

        let mut parts = super::Parts::default();
        for item in the_stream_of(&response) {
            parts.push(&item);
        }

        assert_eq!(
            parts.into_result().parts,
            super::run_result(&response).parts
        );
    }

    #[test]
    fn two_text_blocks_stay_two_parts() {
        // A reply that says one thing and then another is two blocks in
        // the record, and two parts in what the run keeps: the parts
        // that come from the stream have to be the parts the transcript
        // holds, block for block.
        let mut response = PromptResponse::new("there are none", Default::default());
        response.messages = vec![
            Message::user("list the projects"),
            Message::Assistant(AssistantMessage::new(vec![
                AssistantContent::text("looking"),
                AssistantContent::text("found none"),
            ])),
        ];

        let mut parts = super::Parts::default();
        for item in the_stream_of(&response) {
            parts.push(&item);
        }

        assert_eq!(
            parts.into_result().parts,
            super::run_result(&response).parts
        );
    }
}
