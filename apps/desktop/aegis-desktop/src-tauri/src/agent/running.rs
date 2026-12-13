//! The running turns: the turns that are running, what they have said,
//! and who is watching.
//!
//! A turn that is running belongs to the desktop, not to the view that
//! happens to be showing it. The user may look away — at another
//! conversation, at another page, at nothing at all — and the model
//! keeps working. What the model has produced so far is held here, so
//! that a view arriving late is handed it and the reply is not lost.
//!
//! The registry holds the turns. It hands out their **stops**, and it
//! knows nothing about turns otherwise: a subscriber is told what
//! happened, and a stop is a signal the turn watches.
//!
//! The channel between the desktop and the webview runs **one way**: the
//! webview cannot stop work in the desktop by closing it. The desktop
//! would notice on the *next* event — which may be a long way off — and
//! would report what happened as a failure rather than as a stop. So
//! stopping is a command of its own, and the registry is what makes it
//! routable.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use agent_runner::AgentEvent;
use serde::Serialize;
use serde_json::Value;
use tokio::sync::watch;
use uuid::Uuid;

use crate::http::agent::conversation::{PartDataRequest, PartKind};

use super::history::{ToolCallData, ToolResultData};

/// Somewhere the running turns' events are delivered to.
///
/// The subscriber answers whether it is still there. One that is not —
/// a window that closed — is dropped, and the turn carries on without
/// it: losing a viewer never costs the user the reply.
pub type Subscriber = Arc<dyn Fn(&AgentSubscriptionEvent) -> bool + Send + Sync>;

/// What the webview is told about the running turns.
///
/// The events are **the runner's own**: the desktop does not invent a
/// second vocabulary for the same things. What the desktop adds is the
/// turn an event belongs to, so that one subscription can carry the
/// events of every turn that is running.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AgentSubscriptionEvent {
    /// The turns that are running, and what each has said.
    ///
    /// A subscriber is handed this when it arrives, so that it is never
    /// behind: the snapshot carries what the turns had produced by the
    /// moment the subscriber came.
    Snapshot {
        /// The turns that were running when the subscriber arrived.
        turns: Vec<RunningTurnView>,
    },

    /// One event of one running turn.
    ///
    /// The event carries the whole of what the turn has produced, so
    /// that there is one account of the reply rather than two: the
    /// desktop's, and the view's.
    Update {
        /// The turn, as it stands.
        #[serde(flatten)]
        turn: RunningTurnView,
    },
}

/// A running turn, as a subscriber is handed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningTurnView {
    /// The id the turn is named by: the id of the message that began
    /// it, and the id a stop is routed by.
    pub turn_id: String,

    /// The reply's own turn id — the id the reply is recorded under,
    /// and the id the chat renders it under.
    pub reply_turn_id: Option<String>,

    /// The conversation the turn belongs to, once it is known.
    pub conversation_id: Option<String>,

    /// How the turn stands.
    ///
    /// A turn that is running is `streaming`. A turn that has ended
    /// says how it ended, so that a view knows to stop showing it as
    /// arriving.
    pub status: TurnStatus,

    /// What the model has produced so far.
    ///
    /// The parts are the ones the server would store, so that a reply
    /// that is picked up is the same shape as one that has already been
    /// recorded — and so that the desktop reads it back the way it
    /// reads a transcript.
    pub parts: Vec<PartDataRequest>,
}

/// How a turn stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TurnStatus {
    /// The turn is running: the model is still writing.
    Streaming,
    /// The turn finished: the reply is whole.
    Completed,
    /// The turn was stopped: what the model had said stays.
    Cancelled,
    /// The turn failed: what the model had said stays, and the failure
    /// is beside it.
    Failed,
}

/// A turn that is running.
struct RunningTurn {
    /// The reply's own turn id, once it is known.
    reply_turn_id: Option<Uuid>,

    /// The conversation the turn belongs to, once it is known.
    conversation_id: Option<Uuid>,

    /// How the turn stands.
    status: TurnStatus,

    /// What the model has produced so far.
    reply: AccumulatedReply,

    /// The turn's stop. The turn watches it, and the registry is what
    /// asks.
    cancel: watch::Sender<bool>,
}

impl RunningTurn {
    /// The turn, as a subscriber is handed it.
    fn view(&self, turn_id: Uuid) -> RunningTurnView {
        RunningTurnView {
            turn_id: turn_id.to_string(),
            reply_turn_id: self.reply_turn_id.map(|id| id.to_string()),
            conversation_id: self.conversation_id.map(|id| id.to_string()),
            status: self.status,
            parts: self.reply.parts.clone(),
        }
    }
}

/// What a running turn has produced so far.
///
/// The order is the order the model produced it in, and the shape is
/// the shape the transcript holds: the text of one block is one part,
/// the reasoning of one block is one part, and a tool call and the
/// result that answered it are parts of their own.
///
/// This is a **preview** of the reply. The reply that is persisted is
/// the runner's own transcript of what the model said, and that is the
/// record.
#[derive(Debug, Default)]
struct AccumulatedReply {
    parts: Vec<PartDataRequest>,
}

impl AccumulatedReply {
    /// The text the model has just written.
    ///
    /// The text in progress is the block the model is still streaming,
    /// so it grows rather than starting a part of its own. Text of
    /// another kind starts a part of its own.
    fn push_text(&mut self, text: &str) {
        match self.parts.last_mut() {
            Some(PartDataRequest {
                kind: PartKind::Text,
                text: Some(open),
                ..
            }) => open.push_str(text),
            _ => self.parts.push(PartDataRequest {
                kind: PartKind::Text,
                text: Some(text.to_owned()),
                data: None,
            }),
        }
    }

    /// The reasoning the model has just shown.
    fn push_reasoning(&mut self, text: &str) {
        match self.parts.last_mut() {
            Some(PartDataRequest {
                kind: PartKind::Reasoning,
                text: Some(open),
                ..
            }) => open.push_str(text),
            _ => self.parts.push(PartDataRequest {
                kind: PartKind::Reasoning,
                text: Some(text.to_owned()),
                data: None,
            }),
        }
    }

    /// The tool the model called.
    fn push_tool_call(&mut self, call_id: &str, name: &str, arguments: Value) {
        self.parts.push(PartDataRequest {
            kind: PartKind::ToolCall,
            text: None,
            data: payload(ToolCallData {
                call_id: call_id.to_owned(),
                name: name.to_owned(),
                arguments: Some(arguments),
            }),
        });
    }

    /// The result that answered a tool call.
    fn push_tool_result(&mut self, call_id: &str, name: &str, output: &str) {
        self.parts.push(PartDataRequest {
            kind: PartKind::ToolResult,
            text: None,
            data: payload(ToolResultData {
                call_id: call_id.to_owned(),
                name: name.to_owned(),
                output: output.to_owned(),
            }),
        });
    }
}

/// A payload the transcript holds, as JSON.
///
/// The payload is one of the desktop's own types, so the preview and
/// the record are the same shape by construction.
fn payload<T: Serialize>(value: T) -> Option<Value> {
    serde_json::to_value(value).ok()
}

/// The turns that are running, and who is watching them.
#[derive(Default)]
struct Registry {
    /// The turns that are running, by the id of the message that began
    /// them.
    turns: HashMap<Uuid, RunningTurn>,

    /// Who is watching.
    ///
    /// The watchers belong to the **registry**, not to a turn: one
    /// subscription carries the events of every turn that is running,
    /// including the turns that start after the subscription was
    /// opened — which is the ordinary order, because the webview opens
    /// its subscription when the chat is shown and the turn starts
    /// later, when the user writes.
    subscribers: Vec<Subscriber>,
}

impl Registry {
    /// The turns that are running, and what each has said.
    fn running(&self) -> Vec<RunningTurnView> {
        self.turns
            .iter()
            .map(|(turn_id, turn)| turn.view(*turn_id))
            .collect()
    }
}

/// The turns that are running.
#[derive(Clone, Default)]
pub struct RunningTurns {
    inner: Arc<Mutex<Registry>>,
}

impl RunningTurns {
    /// Register a turn, and hand back the half of its stop that the
    /// turn holds.
    ///
    /// The stop starts out unasked-for: the turn watches it, and the
    /// registry is what asks.
    pub fn register(&self, turn_id: Uuid) -> watch::Receiver<bool> {
        let (sender, receiver) = watch::channel(false);
        self.inner
            .lock()
            .expect("the registry is not poisoned")
            .turns
            .insert(
                turn_id,
                RunningTurn {
                    reply_turn_id: None,
                    conversation_id: None,
                    status: TurnStatus::Streaming,
                    reply: AccumulatedReply::default(),
                    cancel: sender,
                },
            );
        receiver
    }

    /// Record what a turn produced, and tell whoever is watching.
    ///
    /// The turn is named by the id of the message that began it, and
    /// that is the id the turn was registered under.
    pub fn record(&self, turn_id: Uuid, event: &AgentEvent) {
        let mut inner = self.inner.lock().expect("the registry is not poisoned");
        let Some(turn) = inner.turns.get_mut(&turn_id) else {
            // The turn has ended, or it was never registered. Either
            // way there is nobody to tell.
            return;
        };

        // The turn's first event names the conversation it belongs to
        // and the turn its reply is recorded under. They are the only
        // things that say either.
        if let AgentEvent::Started {
            conversation_id,
            turn_id: reply_turn_id,
        } = event
        {
            turn.conversation_id = Uuid::parse_str(conversation_id).ok();
            turn.reply_turn_id = Uuid::parse_str(reply_turn_id).ok();
        }

        // How the turn ended is said by the event that ends it.
        match event {
            AgentEvent::Completed { .. } => turn.status = TurnStatus::Completed,
            AgentEvent::Cancelled { .. } => turn.status = TurnStatus::Cancelled,
            AgentEvent::Failed { .. } => turn.status = TurnStatus::Failed,
            _ => {}
        }

        match event {
            AgentEvent::TextDelta { text } => turn.reply.push_text(text),
            AgentEvent::ReasoningDelta { text } => turn.reply.push_reasoning(text),
            AgentEvent::ToolCallStarted {
                call_id,
                name,
                arguments,
            } => turn.reply.push_tool_call(call_id, name, arguments.clone()),
            AgentEvent::ToolCallFinished {
                call_id,
                name,
                output,
                ..
            } => turn.reply.push_tool_result(call_id, name, output),
            _ => {}
        }

        let update = AgentSubscriptionEvent::Update {
            turn: turn.view(turn_id),
        };
        Self::tell(&mut inner.subscribers, &update);
    }

    /// Subscribe to every turn that is running.
    ///
    /// The subscriber is told the turns that are running as they stand
    /// when it arrives, so that it is never behind — and it is then
    /// told what happens next, including about the turns that start
    /// after it arrived.
    ///
    /// The snapshot is handed over while the registry is held, so that
    /// no update can slip in front of it: a subscriber that is handed a
    /// stale snapshot after a newer update would lose the update.
    pub fn subscribe(&self, subscriber: Subscriber) {
        let mut inner = self.inner.lock().expect("the registry is not poisoned");
        let snapshot = AgentSubscriptionEvent::Snapshot {
            turns: inner.running(),
        };
        if !subscriber(&snapshot) {
            // The subscriber is already gone: there is nothing to tell.
            return;
        }
        inner.subscribers.push(subscriber);
    }

    /// Forget a turn: it has ended, however it ended.
    pub fn forget(&self, turn_id: Uuid) {
        self.inner
            .lock()
            .expect("the registry is not poisoned")
            .turns
            .remove(&turn_id);
    }

    /// Stop the turn with this id, if it is running.
    ///
    /// It answers whether there was a turn to stop: a stop that arrives
    /// after the turn has ended has nothing to do, and that is not a
    /// failure.
    ///
    /// The turn stays in the registry until it ends: it is still
    /// running until it says how it ended, and what it says is what the
    /// watchers are told. A turn that was forgotten the moment it was
    /// asked to stop would never say so, and the reply would go on
    /// looking as though it were still arriving.
    pub fn stop(&self, turn_id: Uuid) -> bool {
        let inner = self.inner.lock().expect("the registry is not poisoned");
        let Some(turn) = inner.turns.get(&turn_id) else {
            // The turn has ended: there is nothing to stop.
            return false;
        };
        let _ = turn.cancel.send(true);
        true
    }

    /// Tell the subscribers, and drop the ones that are no longer there.
    ///
    /// A subscriber that has gone away is dropped: it cannot receive
    /// the event, and the turn carries on without it.
    fn tell(subscribers: &mut Vec<Subscriber>, event: &AgentSubscriptionEvent) {
        subscribers.retain(|subscriber| subscriber(event));
    }
}

/// The future that resolves when the turn is asked to stop.
///
/// The signal is a watch channel: the turn watches it, and it can also
/// read it — so a turn that was stopped before it began knows it at
/// once.
pub async fn watch_cancel(mut receiver: watch::Receiver<bool>) {
    while !*receiver.borrow() {
        if receiver.changed().await.is_err() {
            // The turn's stop is gone: there is nothing left to watch.
            return;
        }
    }
}

/// Forgets the turn when it ends, however it ends.
///
/// The guard is the turn's own: it drops when the turn does.
pub struct TurnGuard {
    registry: RunningTurns,
    turn_id: Uuid,
}

impl TurnGuard {
    pub fn new(registry: RunningTurns, turn_id: Uuid) -> Self {
        Self { registry, turn_id }
    }
}

impl Drop for TurnGuard {
    fn drop(&mut self) {
        self.registry.forget(self.turn_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A subscriber that remembers what it was told.
    fn subscriber() -> (Subscriber, Arc<Mutex<Vec<AgentSubscriptionEvent>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let collected = Arc::clone(&seen);
        let subscriber: Subscriber = Arc::new(move |event| {
            collected.lock().unwrap().push(event.clone());
            true
        });
        (subscriber, seen)
    }

    /// The text of the running turn's reply, as it stands.
    fn text_of(turn: &RunningTurnView) -> String {
        turn.parts
            .iter()
            .filter_map(|part| part.text.as_deref())
            .collect::<Vec<_>>()
            .join("")
    }

    /// The turns the subscriber was told about, from the updates alone.
    ///
    /// A subscriber is handed a snapshot when it arrives, so the events
    /// it collects hold that snapshot too.
    fn updates(seen: &[AgentSubscriptionEvent]) -> Vec<RunningTurnView> {
        seen.iter()
            .filter_map(|event| match event {
                AgentSubscriptionEvent::Update { turn } => Some(turn.clone()),
                AgentSubscriptionEvent::Snapshot { .. } => None,
            })
            .collect()
    }

    /// The turns the registry is holding, as a subscriber sees them.
    ///
    /// This is how the world reads the registry: the snapshot it is
    /// handed when it arrives, and the updates that follow.
    fn held(registry: &RunningTurns) -> Vec<RunningTurnView> {
        let (subscriber, seen) = subscriber();
        registry.subscribe(subscriber);
        let mut turns: Vec<RunningTurnView> = Vec::new();
        for event in seen.lock().unwrap().iter() {
            match event {
                AgentSubscriptionEvent::Snapshot { turns: snapshot } => {
                    turns.extend(snapshot.iter().cloned());
                }
                AgentSubscriptionEvent::Update { turn } => {
                    match turns.iter_mut().find(|held| held.turn_id == turn.turn_id) {
                        Some(held) => *held = turn.clone(),
                        None => turns.push(turn.clone()),
                    }
                }
            }
        }
        turns
    }

    #[tokio::test]
    async fn a_stop_ends_the_turn_that_is_running() {
        let registry = RunningTurns::default();
        let turn_id = Uuid::new_v4();
        let receiver = registry.register(turn_id);

        assert!(!*receiver.borrow());
        assert!(registry.stop(turn_id));

        // The turn's stop resolves.
        watch_cancel(receiver.clone()).await;
        assert!(*receiver.borrow());
    }

    #[tokio::test]
    async fn a_stop_for_a_turn_that_is_not_running_has_nothing_to_do() {
        let registry = RunningTurns::default();

        assert!(!registry.stop(Uuid::new_v4()));
    }

    #[tokio::test]
    async fn a_turn_that_ended_is_forgotten() {
        let registry = RunningTurns::default();
        let turn_id = Uuid::new_v4();
        registry.register(turn_id);

        registry.forget(turn_id);

        assert!(!registry.stop(turn_id));
    }

    /// The reply a running turn has produced is held by the desktop.
    #[test]
    fn a_running_turn_holds_what_the_model_has_produced() {
        let registry = RunningTurns::default();
        let turn_id = Uuid::new_v4();
        registry.register(turn_id);

        registry.record(
            turn_id,
            &AgentEvent::Started {
                conversation_id: "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11".to_owned(),
                turn_id: "7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11".to_owned(),
            },
        );
        registry.record(
            turn_id,
            &AgentEvent::TextDelta {
                text: "two studies".to_owned(),
            },
        );
        registry.record(
            turn_id,
            &AgentEvent::TextDelta {
                text: ", and no missions.".to_owned(),
            },
        );

        let running = held(&registry);
        assert_eq!(running.len(), 1);
        assert_eq!(text_of(&running[0]), "two studies, and no missions.");
        assert_eq!(
            running[0].conversation_id.as_deref(),
            Some("6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11")
        );
    }

    /// The text of one block is one part: it grows rather than
    /// starting a part of its own.
    #[test]
    fn the_text_of_a_block_is_one_part() {
        let registry = RunningTurns::default();
        let turn_id = Uuid::new_v4();
        registry.register(turn_id);

        registry.record(
            turn_id,
            &AgentEvent::TextDelta {
                text: "one".to_owned(),
            },
        );
        registry.record(
            turn_id,
            &AgentEvent::TextDelta {
                text: "two".to_owned(),
            },
        );

        let running = held(&registry);
        assert_eq!(running[0].parts.len(), 1);
        assert_eq!(running[0].parts[0].kind, PartKind::Text);
    }

    /// A subscriber is handed the turns that are running as they stand.
    #[test]
    fn a_subscriber_is_handed_the_turns_that_are_running() {
        let registry = RunningTurns::default();
        let turn_id = Uuid::new_v4();
        registry.register(turn_id);
        registry.record(
            turn_id,
            &AgentEvent::TextDelta {
                text: "half an answer".to_owned(),
            },
        );

        let running = held(&registry);
        assert_eq!(running.len(), 1);
        assert_eq!(text_of(&running[0]), "half an answer");
    }

    /// A subscriber is told what happens next.
    #[test]
    fn a_subscriber_is_told_what_happens_next() {
        let registry = RunningTurns::default();
        let turn_id = Uuid::new_v4();
        registry.register(turn_id);
        let (subscriber, seen) = subscriber();
        registry.subscribe(subscriber);

        registry.record(
            turn_id,
            &AgentEvent::TextDelta {
                text: "more of it".to_owned(),
            },
        );

        let seen = seen.lock().unwrap().clone();
        let updates = updates(&seen);
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].turn_id, turn_id.to_string());
        assert_eq!(text_of(&updates[0]), "more of it");
    }

    /// A subscriber is handed the turns that are running when it
    /// arrives, and that snapshot comes first.
    #[test]
    fn a_subscriber_is_handed_a_snapshot_before_anything_else() {
        let registry = RunningTurns::default();
        let turn_id = Uuid::new_v4();
        registry.register(turn_id);
        registry.record(
            turn_id,
            &AgentEvent::TextDelta {
                text: "half an answer".to_owned(),
            },
        );

        let (subscriber, seen) = subscriber();
        registry.subscribe(subscriber);

        let seen = seen.lock().unwrap().clone();
        let AgentSubscriptionEvent::Snapshot { turns } = &seen[0] else {
            panic!("the subscriber is handed a snapshot first");
        };
        assert_eq!(turns.len(), 1);
        assert_eq!(text_of(&turns[0]), "half an answer");
    }

    /// A subscriber is told about a turn that starts *after* it arrived.
    ///
    /// This is the ordinary order: the webview opens its subscription
    /// when the chat is shown, and the turn starts later, when the user
    /// writes. A subscriber that is only told about the turns that
    /// happen to be running when it arrives would never hear about that
    /// turn at all, and the reply would never be shown.
    #[test]
    fn a_subscriber_is_told_about_a_turn_that_starts_after_it_arrived() {
        let registry = RunningTurns::default();
        let (subscriber, seen) = subscriber();

        // The subscription is opened first, as it is when the chat is
        // shown.
        registry.subscribe(subscriber);

        // The turn starts later, as it does when the user writes.
        let turn_id = Uuid::new_v4();
        registry.register(turn_id);
        registry.record(
            turn_id,
            &AgentEvent::TextDelta {
                text: "an answer that arrives".to_owned(),
            },
        );

        let seen = seen.lock().unwrap().clone();
        let updates = updates(&seen);
        assert_eq!(updates.len(), 1, "the subscriber is told about the turn");
        assert_eq!(updates[0].turn_id, turn_id.to_string());
        assert_eq!(text_of(&updates[0]), "an answer that arrives");
    }

    /// A turn that is stopped says so.
    ///
    /// The turn is still running until it says how it ended, and what it
    /// says is what the watchers are told: a reply that was stopped is
    /// not a reply that is still arriving.
    #[tokio::test]
    async fn a_stopped_turn_says_that_it_was_stopped() {
        let registry = RunningTurns::default();
        let turn_id = Uuid::new_v4();
        let receiver = registry.register(turn_id);
        let (subscriber, seen) = subscriber();
        registry.subscribe(subscriber);

        assert!(registry.stop(turn_id));
        watch_cancel(receiver.clone()).await;

        registry.record(
            turn_id,
            &AgentEvent::Cancelled {
                turn_id: "the reply".to_owned(),
            },
        );

        let held = held(&registry);
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].status, TurnStatus::Cancelled);
    }

    /// A turn that has ended says how it ended.
    #[test]
    fn a_turn_that_has_ended_says_how_it_ended() {
        let registry = RunningTurns::default();
        let turn_id = Uuid::new_v4();
        registry.register(turn_id);

        assert_eq!(held(&registry)[0].status, TurnStatus::Streaming);

        registry.record(
            turn_id,
            &AgentEvent::Completed {
                turn_id: "the reply".to_owned(),
            },
        );

        assert_eq!(held(&registry)[0].status, TurnStatus::Completed);
    }

    /// A subscriber that has gone away is dropped, and the turn carries
    /// on: losing a viewer never costs the user the reply.
    #[test]
    fn a_subscriber_that_has_gone_away_is_dropped() {
        let registry = RunningTurns::default();
        let turn_id = Uuid::new_v4();
        registry.register(turn_id);

        let gone: Subscriber = Arc::new(|_event| false);
        registry.subscribe(gone);

        registry.record(
            turn_id,
            &AgentEvent::TextDelta {
                text: "still here".to_owned(),
            },
        );

        // The turn carries on, and what it produced is still held.
        let running = held(&registry);
        assert_eq!(text_of(&running[0]), "still here");
    }

    /// The wire is what the frontend reads, so it is pinned here.
    ///
    /// The frontend is not in Rust and cannot be asked what it expects;
    /// the only way to know the two agree is to write the shape down.
    #[test]
    fn the_subscription_event_is_readable_by_the_frontend() {
        let snapshot = AgentSubscriptionEvent::Snapshot {
            turns: vec![RunningTurnView {
                turn_id: "the-turn".to_owned(),
                reply_turn_id: Some("the-reply".to_owned()),
                conversation_id: Some("the-conversation".to_owned()),
                status: TurnStatus::Streaming,
                parts: vec![PartDataRequest {
                    kind: PartKind::Text,
                    text: Some("hello".to_owned()),
                    data: None,
                }],
            }],
        };
        let json = serde_json::to_value(&snapshot).expect("the snapshot serialises");
        println!("SNAPSHOT {json}");
        assert_eq!(json["type"], "snapshot");
        assert_eq!(json["turns"][0]["turnId"], "the-turn");
        assert_eq!(json["turns"][0]["replyTurnId"], "the-reply");
        assert_eq!(json["turns"][0]["conversationId"], "the-conversation");
        assert_eq!(json["turns"][0]["status"], "streaming");
        assert_eq!(json["turns"][0]["parts"][0]["kind"], "text");
        assert_eq!(json["turns"][0]["parts"][0]["text"], "hello");

        let update = AgentSubscriptionEvent::Update {
            turn: RunningTurnView {
                turn_id: "the-turn".to_owned(),
                reply_turn_id: Some("the-reply".to_owned()),
                conversation_id: Some("the-conversation".to_owned()),
                status: TurnStatus::Streaming,
                parts: vec![PartDataRequest {
                    kind: PartKind::Text,
                    text: Some("hello there".to_owned()),
                    data: None,
                }],
            },
        };
        let json = serde_json::to_value(&update).expect("the update serialises");
        println!("UPDATE {json}");
        assert_eq!(json["type"], "update");
        assert_eq!(json["turnId"], "the-turn");
        assert_eq!(json["replyTurnId"], "the-reply");
        assert_eq!(json["status"], "streaming");
        assert_eq!(json["parts"][0]["text"], "hello there");
    }
}
