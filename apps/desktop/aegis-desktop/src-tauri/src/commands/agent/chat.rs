//! Tauri command shim for the agent's turn.
//!
//! This is the one command whose shim reaches the agent module rather
//! than the `http` layer: the turn calls the model, and the model call
//! happens in the desktop's own process (see ADR 0010). The shim is
//! still a shim — it builds the request context, adapts the Tauri
//! channel into the sink the agent module streams into, and delegates.
//!
//! The api key is fetched in Rust and never leaves the Rust process:
//! no command here returns it to the webview.

use agent_runner::AgentEvent;
use std::sync::Arc;
use tauri::ipc::Channel;
use tracing::Instrument;
use uuid::Uuid;

use crate::agent::custom_agent;
use crate::agent::running::{AgentSubscriptionEvent, Subscriber};
use crate::agent::turn::{self, TurnRequest};
use crate::http::client::TRACE_ID;
use crate::http::dto::ApiError;
use crate::state::{Caller, RequestContext, SharedAppState};

/// What the turn's command resolves with.
///
/// The conversation's id and the reply's turn id: the two ids the
/// frontend needs to open the reply against the right conversation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentChatResult {
    /// The conversation the reply belongs to.
    pub conversation_id: Uuid,
    /// The reply's own turn id.
    pub turn_id: Uuid,
}

/// One turn of the agent's conversation.
///
/// The conversation's id is **optional**: absent means "create one",
/// and the conversation is created before anything else happens. The
/// turn id is the caller's own id for the message it rendered, so the
/// rendered message and the persisted turn are one row.
///
/// The custom agent's code is **optional** too: absent means the turn
/// runs under no custom agent, which is the ordinary chat — it applies
/// no preamble and is offered every tool the desktop implements. A code
/// names the custom agent the turn runs under.
///
/// The turn's events arrive on the channel. The first of them is always
/// the `started` event, which carries the conversation's id and the
/// reply's turn id.
#[tauri::command]
pub async fn agent_send_message(
    app_state: tauri::State<'_, SharedAppState>,
    conversation_id: Option<Uuid>,
    turn_id: Uuid,
    text: String,
    custom_agent_code: Option<String>,
    channel: Channel<AgentEvent>,
) -> Result<AgentChatResult, ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    agent_send_message_impl(
        app_state.inner(),
        &req_ctx,
        conversation_id,
        turn_id,
        text,
        custom_agent_code,
        move |event| channel.send(event).map_err(|error| error.to_string()),
    )
    .await
}

/// The turn itself, without the Tauri runtime.
///
/// The sink is the channel's shape and not the channel itself, so the
/// turn is drivable without a Tauri runtime: the command adapts the
/// channel into the sink, and a test hands the sink its own.
pub async fn agent_send_message_impl<S>(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    conversation_id: Option<Uuid>,
    turn_id: Uuid,
    text: String,
    custom_agent_code: Option<String>,
    sink: S,
) -> Result<AgentChatResult, ApiError>
where
    S: FnMut(AgentEvent) -> Result<(), String> + Send,
{
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "agent_send_message"
    );
    async move {
        tracing::info!("enter");
        let result = TRACE_ID
            .scope(req_ctx.trace_id.clone(), async {
                // The custom agent is the server's record, fetched by its
                // code. A code that names an agent that is not there is
                // refused before the turn starts.
                let custom_agent = match custom_agent_code {
                    Some(code) => Some(custom_agent::resolve(app_state, &code).await?),
                    None => None,
                };
                turn::run(
                    app_state,
                    &TurnRequest {
                        conversation_id,
                        turn_id,
                        text,
                        // The ordinary chat runs under no custom agent: it
                        // applies no preamble and is offered every tool.
                        custom_agent,
                    },
                    sink,
                )
                .await
            })
            .await;
        match &result {
            Ok(_) => tracing::info!("success"),
            Err(e) => tracing::error!(error = %e, "failed"),
        }
        result.map(|outcome| AgentChatResult {
            conversation_id: outcome.conversation_id,
            turn_id: outcome.turn_id,
        })
    }
    .instrument(span)
    .await
}

/// Subscribe to the turns that are running.
///
/// One subscription carries the events of every turn that is running,
/// and it is handed the turns that are running as they stand when it
/// arrives — so a subscriber is never behind, and a reply that was
/// already on its way is picked up rather than missed.
///
/// The subscription outlives the view that opened it: a turn that is
/// running belongs to the desktop, not to the view showing it, so the
/// user may look away without the reply being lost.
#[tauri::command]
pub async fn agent_subscribe_turns(
    app_state: tauri::State<'_, SharedAppState>,
    channel: Channel<AgentSubscriptionEvent>,
) -> Result<(), ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    agent_subscribe_turns_impl(app_state.inner(), &req_ctx, channel).await
}

/// The subscription itself, without the Tauri runtime.
///
/// The subscriber is the channel, and it answers whether the webview is
/// still there: one that is not is dropped, and the turn carries on
/// without it.
pub async fn agent_subscribe_turns_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    channel: Channel<AgentSubscriptionEvent>,
) -> Result<(), ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "agent_subscribe_turns"
    );
    async move {
        tracing::info!("enter");
        let sender = channel.clone();
        let subscriber: Subscriber = Arc::new(move |event| sender.send(event.clone()).is_ok());
        // The subscriber is handed the turns that are running as they
        // stand — and then told what happens next, including about the
        // turns that start after it arrived.
        app_state.turns().subscribe(subscriber);
        tracing::info!("success");
        Ok(())
    }
    .instrument(span)
    .await
}

/// Stop the turn that is running.
///
/// The turn is named by the id of the message that began it — the id
/// the frontend minted and sent — so that a stop can be routed even
/// before the model has produced anything.
///
/// A stop that arrives after the turn has ended has nothing to do, and
/// that is not a failure: the command answers.
#[tauri::command]
pub async fn agent_cancel_turn(
    app_state: tauri::State<'_, SharedAppState>,
    turn_id: Uuid,
) -> Result<(), ApiError> {
    let req_ctx = RequestContext {
        trace_id: app_state.trace_id_generator().client_side(),
        caller: Caller::User,
    };
    agent_cancel_turn_impl(app_state.inner(), &req_ctx, turn_id).await
}

/// The stop itself, without the Tauri runtime.
pub async fn agent_cancel_turn_impl(
    app_state: &SharedAppState,
    req_ctx: &RequestContext,
    turn_id: Uuid,
) -> Result<(), ApiError> {
    let span = tracing::info_span!(
        "command",
        trace_id = %req_ctx.trace_id,
        caller = %req_ctx.caller,
        command = "agent_cancel_turn"
    );
    async move {
        tracing::info!("enter");
        let stopped = app_state.turns().stop(turn_id);
        tracing::info!(stopped, "the turn was stopped");
        Ok(())
    }
    .instrument(span)
    .await
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::commands::test_support::assert_invoke_keys;

    /// The invoke payload keys each command expects.
    ///
    /// Tauri v2 derives them from the command's Rust parameter names:
    /// `tauri-macros` lower-camel-cases each parameter, and `tauri`'s
    /// resolver looks that key up in the payload with no whole-payload
    /// fallback. So a wrapper that sends the wrong key is rejected at
    /// runtime with "missing required key turnId", not at compile time.
    const EXPECTED_INVOKE_KEYS: &[(&str, &[&str])] = &[
        (
            "agent_send_message",
            &[
                "conversationId",
                "turnId",
                "text",
                "customAgentCode",
                "channel",
            ],
        ),
        ("agent_cancel_turn", &["turnId"]),
        ("agent_subscribe_turns", &["channel"]),
    ];

    /// This test extracts the parameter names from the command signatures
    /// in this very file and checks them against
    /// [`EXPECTED_INVOKE_KEYS`], so renaming a Rust parameter breaks here
    /// instead of at runtime.
    #[test]
    fn invoke_keys_match_the_documented_shape() {
        assert_invoke_keys(include_str!("chat.rs"), EXPECTED_INVOKE_KEYS);
    }

    #[test]
    fn the_result_carries_the_two_ids_the_frontend_needs() {
        let result = AgentChatResult {
            conversation_id: Uuid::parse_str("6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11").unwrap(),
            turn_id: Uuid::parse_str("7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11").unwrap(),
        };

        let json = serde_json::to_value(&result).expect("the result serialises");

        assert_eq!(
            json["conversationId"],
            "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11"
        );
        assert_eq!(json["turnId"], "7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11");
    }
}
