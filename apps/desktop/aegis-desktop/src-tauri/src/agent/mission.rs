//! The agent mission: the mission, the custom agent that runs it, and
//! the prompt that starts it.
//!
//! An agent mission is the desktop's own work item. Nothing stores it:
//! the desktop assembles it when it enqueues the work and lets it go when
//! the mission is done. What survives is the mission row and the mission
//! agent note that names the conversation the agent worked in.
//!
//! The custom agent that runs a mission is the server's record: it is
//! fetched by its code, and it is created when the application does not
//! hold it yet. The prompt that starts the work comes from the mission's
//! kind — the CRF annotator is told which form to annotate.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use uuid::Uuid;

use agent_runner::AgentEvent;
use serde::Serialize;
use tokio::sync::{watch, Notify};

use crate::http::agent::custom_agent::{self, CreateCustomAgentRequest, CustomAgentViewResponse};
use crate::http::client::HttpClient;
use crate::http::crf::form;
use crate::http::crf::version;
use crate::http::dto::ApiError;
use crate::http::mission::{
    create_agent_note, get_agent_note_by_id, get_by_id, list_agent_notes_by_mission,
    list_by_project, AgentNoteSummaryViewResponse, AgentNoteViewResponse, CreateAgentNoteRequest,
    MissionKind, MissionViewResponse,
};
use crate::state::SharedAppState;

use super::turn::{self, TurnRequest};

/// The custom agent that annotates a CRF form.
pub const CRF_ANNOTATOR: &str = "crf-annotator";

/// The instructions the CRF annotator carries.
pub const CRF_ANNOTATOR_PREAMBLE: &str = "You annotate clinical CRF forms. Given the id of a \
     form, read the form and then record what it captures: a domain annotation for each \
     category of annotation the form carries, and an annotation on the items, options and \
     units that need one. Keep every annotation short and specific to the data the item \
     captures. Use the reference forms when the mapping is not obvious. Do not change a \
     form's submitted flag.";

/// The custom agent that runs a mission of a kind, and the prompt that
/// starts the work.
pub struct MissionAgent {
    /// The custom agent's code.
    pub custom_agent_code: &'static str,
    /// The prompt that starts the work. `{id}` is the CRF form's id.
    pub prompt: &'static str,
}

/// What the desktop holds about a custom agent it may have to create.
pub struct CustomAgentSeed {
    /// What the custom agent is for.
    pub description: &'static str,
    /// The instructions the custom agent carries.
    pub preamble: &'static str,
    /// The tools it may call.
    pub tools: &'static [&'static str],
}

/// The agent of each mission kind.
///
/// A kind with no agent is a kind the agent does not work on yet.
pub fn agent_of(kind: MissionKind) -> Option<MissionAgent> {
    match kind {
        MissionKind::Crf => Some(MissionAgent {
            custom_agent_code: CRF_ANNOTATOR,
            prompt: "Please annotate crf form with form id {id}",
        }),
        MissionKind::Sdtm | MissionKind::Adam | MissionKind::Tfl => None,
    }
}

/// The error a kind of mission the agent does not work on is reported
/// with.
///
/// The kind is the desktop's mapping's key, so a kind it has no agent
/// for is a kind the agent does not work on yet. The message says so
/// rather than leaving the user to guess why nothing happened.
pub fn no_agent_for_kind() -> ApiError {
    ApiError::Http {
        status: 0,
        code: "agent_mission_no_agent".into(),
        message: "the agent does not work on this kind of mission yet".into(),
    }
}

/// The seed of a custom agent the desktop may have to create.
///
/// The CRF annotator's tools are the ones that annotate a form and
/// nothing else. The tools that set a form, an item, an option or a
/// unit's submitted flag are not among them — those are submission
/// flags, not annotations — and neither are the tools that list
/// projects or missions, which are not scoped to a form.
pub fn seed_of(code: &str) -> Option<CustomAgentSeed> {
    match code {
        CRF_ANNOTATOR => Some(CustomAgentSeed {
            description: "Annotates a clinical CRF form: what each of its items captures.",
            preamble: CRF_ANNOTATOR_PREAMBLE,
            tools: &[
                "get_crf_form_details",
                "list_crf_domain_annotations_by_form",
                "create_crf_domain_annotation",
                "update_crf_domain_annotation",
                "delete_crf_domain_annotation",
                "create_crf_annotation",
                "update_crf_annotation",
                "delete_crf_annotation",
                "list_crf_reference_forms",
            ],
        }),
        _ => None,
    }
}

/// How a mission's turn ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissionEnding {
    /// The turn finished: the reply is whole.
    Completed,
    /// The turn failed: the failure is the message.
    Failed(String),
    /// The turn was stopped: the mission was dropped.
    Cancelled,
}

/// What a mission's run produced.
#[derive(Debug, Clone)]
pub struct MissionRun {
    /// The conversation the agent worked in.
    pub conversation_id: Uuid,
    /// The note the mission is to be left with.
    ///
    /// `None` when the mission was stopped: a dropped mission leaves
    /// nothing behind.
    pub note: Option<String>,
    /// How the turn ended.
    pub ending: MissionEnding,
}

/// How a mission's work stands, as the controller knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissionPhase {
    /// The mission is in the queue.
    Queued,
    /// The agent is working on the mission.
    Running,
    /// The agent finished the mission.
    Completed,
    /// The agent could not finish the mission.
    Failed,
    /// The mission was stopped and dropped.
    Cancelled,
}

/// What the controller knows about a mission it is working on, or has
/// worked on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissionRecord {
    /// The conversation the agent worked in, once it is known.
    pub conversation_id: Option<Uuid>,
    /// The turn the mission is running in, once it has begun. The turn is
    /// named by the id of the message that began it, and a stop is routed
    /// by that id.
    pub turn_id: Option<Uuid>,
    /// How the work stands.
    pub phase: MissionPhase,
    /// Why the mission could not be worked on, when it could not be run
    /// at all. A mission the agent worked on and failed leaves a note
    /// that says so, and has no failure of its own.
    pub failure: Option<String>,
    /// The note the mission was left with, when it has one.
    pub note: Option<String>,
}

/// How a mission's work stands, as the list shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentMissionState {
    /// The mission has not been started.
    NotStarted,
    /// The mission is in the queue.
    Queued,
    /// The agent is working on the mission.
    Running,
    /// The agent finished the mission.
    Done,
    /// The agent could not finish the mission.
    Failed,
}

/// One mission in the agent mission list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMissionView {
    /// The mission's identifier.
    pub id: i64,
    /// The mission's code.
    pub mission_code: String,
    /// How the mission's work stands.
    pub state: AgentMissionState,
    /// The conversation the agent worked in, when the mission has one.
    pub conversation_id: Option<String>,
    /// Why the mission could not be worked on, when it could not be run
    /// at all.
    pub failure: Option<String>,
    /// The agent's own account of what it did, when the mission was left
    /// with a note.
    pub note: Option<String>,
}

/// The missions of a project and a kind, with the state of each.
///
/// The state is read from what the controller knows and from the notes
/// the missions carry. The controller's own record is the live truth: it
/// knows what it is working on and how the work ended. A note is the
/// durable truth: the agent left one, so it worked on the mission.
///
/// A kind the agent does not work on has no missions to show: the page
/// is told so rather than shown a list it cannot work on.
pub async fn list(
    app_state: &SharedAppState,
    controller: &AgentMissionController,
    project_code: &str,
    kind: MissionKind,
) -> Result<Vec<AgentMissionView>, ApiError> {
    if agent_of(kind).is_none() {
        return Err(no_agent_for_kind());
    }
    let client = app_state.http_client();
    let missions = list_by_project(client, project_code, Some(kind)).await?;
    let mut views = Vec::with_capacity(missions.len());
    for mission in missions {
        let notes = list_agent_notes_by_mission(client, mission.id).await?;
        let (state, note) = state_of(controller, client, mission.id, &notes).await?;
        let record = controller.record_of(mission.id);
        let conversation_id = notes
            .first()
            .map(|note| note.conversation_id.to_string())
            .or_else(|| {
                record
                    .as_ref()
                    .and_then(|record| record.conversation_id)
                    .map(|id| id.to_string())
            });
        views.push(AgentMissionView {
            id: mission.id,
            mission_code: mission.mission_code,
            state,
            conversation_id,
            failure: record.and_then(|record| record.failure),
            note,
        });
    }
    Ok(views)
}

/// Put one mission into the controller's queue.
///
/// The mission is read from the server first: the controller runs the
/// mission, and it needs the whole of it — its project, its kind and its
/// code — not only its identifier.
pub async fn start(
    app_state: &SharedAppState,
    controller: &AgentMissionController,
    mission_id: i64,
) -> Result<(), ApiError> {
    let mission = get_by_id(app_state.http_client(), mission_id).await?;
    if agent_of(mission.mission_kind).is_none() {
        return Err(no_agent_for_kind());
    }
    controller.enqueue(mission);
    Ok(())
}

/// Put every mission of a project and a kind that has not been started
/// into the controller's queue, and say how many there were.
///
/// A mission the agent has not worked on is one it has left no note on:
/// the note is the record that it worked on the mission. A mission that
/// was stopped was dropped — it left nothing behind — so it is started
/// again rather than left for the user to start by hand.
///
/// A mission the controller is already working on is left alone: it has
/// been started, and queueing it again would run it twice.
pub async fn start_unstarted(
    app_state: &SharedAppState,
    controller: &AgentMissionController,
    project_code: &str,
    kind: MissionKind,
) -> Result<usize, ApiError> {
    if agent_of(kind).is_none() {
        return Err(no_agent_for_kind());
    }
    let client = app_state.http_client();
    let missions = list_by_project(client, project_code, Some(kind)).await?;
    let mut started = 0;
    for mission in missions {
        let notes = list_agent_notes_by_mission(client, mission.id).await?;
        if !notes.is_empty() {
            continue;
        }
        if controller.enqueue(mission) {
            started += 1;
        }
    }
    Ok(started)
}

/// How the mission's work stands, and the note it was left with.
///
/// The controller's record is the live truth. A mission it does not know
/// is read from its notes: no note means the agent never worked on it,
/// and a note means it did — and the note's own wording tells a finished
/// mission from a failed one.
///
/// The note's content is the agent's own account of what it did, and it
/// is read here because the state is read from it anyway.
async fn state_of(
    controller: &AgentMissionController,
    client: &HttpClient,
    mission_id: i64,
    notes: &[AgentNoteSummaryViewResponse],
) -> Result<(AgentMissionState, Option<String>), ApiError> {
    if let Some(record) = controller.record_of(mission_id) {
        let state = match record.phase {
            MissionPhase::Queued => AgentMissionState::Queued,
            MissionPhase::Running => AgentMissionState::Running,
            MissionPhase::Completed => AgentMissionState::Done,
            MissionPhase::Failed => AgentMissionState::Failed,
            // A mission that was stopped was dropped: it left nothing
            // behind, so it has not been started.
            MissionPhase::Cancelled => AgentMissionState::NotStarted,
        };
        return Ok((state, record.note));
    }
    let Some(note) = notes.first() else {
        return Ok((AgentMissionState::NotStarted, None));
    };
    let note = get_agent_note_by_id(client, note.id).await?;
    let state = if note_failed(&note.content) {
        AgentMissionState::Failed
    } else {
        AgentMissionState::Done
    };
    Ok((state, Some(note.content)))
}

/// Whether a note's wording says the agent failed.
///
/// The wording is the desktop's own — the desktop writes the note — so
/// the desktop is the one that reads it. A finished mission's note begins
/// with the custom agent's code and a colon; a failed one's says the
/// custom agent failed.
fn note_failed(content: &str) -> bool {
    match content.split_once(':') {
        Some((head, _)) => head.trim_end().ends_with(" failed"),
        None => false,
    }
}

/// Run a mission: hand it to the custom agent that works on it, and
/// leave the mission with the agent's account of what it did.
///
/// The custom agent's preamble becomes the conversation's own prompt, and
/// the model is offered the tools the custom agent names. When the turn
/// ends, the agent's closing words are written onto the mission as a
/// mission agent note, naming the conversation they came from.
///
/// The conversation is told to the caller as soon as the turn opens it,
/// so that the mission's conversation is known while the agent is still
/// working on it.
pub async fn run(
    app_state: &SharedAppState,
    mission: &MissionViewResponse,
    turn_id: Uuid,
    on_conversation: impl Fn(Uuid) + Send + Sync,
) -> Result<MissionRun, ApiError> {
    let agent = agent_of(mission.mission_kind).ok_or_else(no_agent_for_kind)?;

    let custom_agent = resolve_custom_agent(app_state, agent.custom_agent_code).await?;
    let prompt = prompt_of(app_state, mission, agent.prompt).await?;

    // The turn's own events are how the runner learns how the turn
    // ended and what the agent said: the words are the agent's closing
    // account, and a failure or a stop is told by its own event.
    let mut ending = MissionEnding::Completed;
    let mut words = String::new();
    let outcome = turn::run(
        app_state,
        &TurnRequest {
            conversation_id: None,
            turn_id,
            text: prompt,
            custom_agent: Some(custom_agent.clone()),
        },
        |event| {
            match &event {
                AgentEvent::Started {
                    conversation_id, ..
                } => {
                    // The conversation exists from the moment the turn
                    // opens it: the mission's conversation is known
                    // while the agent is still working.
                    if let Ok(id) = Uuid::parse_str(conversation_id) {
                        on_conversation(id);
                    }
                }
                AgentEvent::TextDelta { text } => words.push_str(text),
                AgentEvent::Failed { message } => {
                    ending = MissionEnding::Failed(message.clone());
                }
                AgentEvent::Cancelled { .. } => ending = MissionEnding::Cancelled,
                _ => {}
            }
            Ok(())
        },
    )
    .await?;

    // A mission that was stopped is dropped: it leaves no note.
    if ending == MissionEnding::Cancelled {
        return Ok(MissionRun {
            conversation_id: outcome.conversation_id,
            note: None,
            ending,
        });
    }

    let content = match &ending {
        MissionEnding::Failed(message) => failure_note(&custom_agent.code, message),
        _ => note(&custom_agent.code, &words),
    };

    Ok(MissionRun {
        conversation_id: outcome.conversation_id,
        note: Some(content),
        ending,
    })
}

/// The note a finished mission is left with.
///
/// The agent's own account of what it did, prefixed with the custom
/// agent's code — so that a reader of the mission knows what the agent
/// was configured to do. The prefix is the only record of that: nothing
/// else links the note to the custom agent that wrote it.
fn note(custom_agent_code: &str, words: &str) -> String {
    if words.trim().is_empty() {
        return format!(
            "{custom_agent_code}: the agent finished the mission and left no account of what it did."
        );
    }
    format!("{custom_agent_code}: {}", words.trim())
}

/// The note a failed mission is left with.
///
/// The failure is told from a finished mission by its wording: a
/// finished mission's note begins with the custom agent's code and a
/// colon, and a failed one's says the custom agent failed.
fn failure_note(custom_agent_code: &str, reason: &str) -> String {
    format!("{custom_agent_code} failed: {reason}")
}

/// The note the mission is left with.
///
/// The note may be refused: only a project leader or a mission assignee
/// may write one, and the missions the CRF control creates carry no
/// assignee. A refused note is logged and the work still counts — the
/// conversation holds the record of what was done.
pub async fn write_note(
    app_state: &SharedAppState,
    mission_id: i64,
    conversation_id: Uuid,
    content: String,
) -> Option<AgentNoteViewResponse> {
    match create_agent_note(
        app_state.http_client(),
        mission_id,
        CreateAgentNoteRequest {
            conversation_id,
            content,
        },
    )
    .await
    {
        Ok(note) => Some(note),
        Err(error) => {
            tracing::error!(
                error = %error,
                mission_id,
                "the mission's note could not be written"
            );
            None
        }
    }
}

/// The custom agent that does the work.
///
/// The custom agent is the server's record: it is fetched by its code,
/// and it is created when the application does not hold it yet.
async fn resolve_custom_agent(
    app_state: &SharedAppState,
    code: &str,
) -> Result<CustomAgentViewResponse, ApiError> {
    let client = app_state.http_client();
    match custom_agent::get_by_code(client, code).await {
        Ok(agent) => Ok(agent),
        Err(ApiError::Http { status: 404, .. }) => create_custom_agent(client, code).await,
        Err(error) => Err(error),
    }
}

/// Create the custom agent the desktop holds a seed for.
///
/// Writing a custom agent is reserved to the admin and root roles, so a
/// user who is neither is told what is missing rather than refused.
async fn create_custom_agent(
    client: &HttpClient,
    code: &str,
) -> Result<CustomAgentViewResponse, ApiError> {
    let seed = seed_of(code).ok_or_else(|| missing_custom_agent(code))?;
    let body = CreateCustomAgentRequest {
        code: code.to_owned(),
        description: seed.description.to_owned(),
        preamble: seed.preamble.to_owned(),
        tools: seed.tools.iter().map(|tool| (*tool).to_owned()).collect(),
    };
    match custom_agent::create(client, body).await {
        Ok(agent) => Ok(agent),
        Err(error) => {
            tracing::error!(error = %error, "the custom agent could not be created");
            Err(missing_custom_agent(code))
        }
    }
}

/// The error a missing custom agent is reported with.
fn missing_custom_agent(code: &str) -> ApiError {
    ApiError::Http {
        status: 0,
        code: "agent_mission_custom_agent_missing".into(),
        message: format!(
            "the custom agent {code} is missing, and an administrator has to create it"
        ),
    }
}

/// The message a failure is told to the user with.
///
/// The server's own message is the one the user reads: it says what is
/// missing and who has to make it right. The other kinds of error are
/// told by what they are.
fn failure_message(error: &ApiError) -> String {
    match error {
        ApiError::Http { message, .. } => message.clone(),
        other => other.to_string(),
    }
}

/// The prompt that starts the work.
///
/// The mission names the form by its code, and the prompt the agent
/// works from names it by its id — so the id is looked up among the
/// project's forms.
async fn prompt_of(
    app_state: &SharedAppState,
    mission: &MissionViewResponse,
    template: &str,
) -> Result<String, ApiError> {
    match mission.mission_kind {
        MissionKind::Crf => {
            let id = crf_form_id(app_state, &mission.project_code, &mission.mission_code).await?;
            Ok(template.replace("{id}", &id.to_string()))
        }
        MissionKind::Sdtm | MissionKind::Adam | MissionKind::Tfl => Err(no_agent_for_kind()),
    }
}

/// The id of the CRF form the mission names.
async fn crf_form_id(
    app_state: &SharedAppState,
    project_code: &str,
    form_code: &str,
) -> Result<i64, ApiError> {
    let client = app_state.http_client();
    let versions = version::list_by_project(client, project_code).await?;
    for version in versions.versions {
        let forms = form::list_by_version(client, version.id).await?;
        if let Some(form) = forms.forms.iter().find(|form| form.code == form_code) {
            return Ok(form.id);
        }
    }
    Err(ApiError::Http {
        status: 0,
        code: "agent_mission_form_not_found".into(),
        message: format!("the project has no CRF form with the code {form_code}"),
    })
}

/// The controller's own state, behind one lock.
#[derive(Default)]
struct Queue {
    /// The missions waiting to run, in the order they will run.
    waiting: VecDeque<MissionViewResponse>,
    /// The missions that are running.
    running: Vec<MissionViewResponse>,
    /// How many missions the controller still has to do: the ones waiting
    /// and the ones running.
    outstanding: usize,
    /// What the controller knows about the missions it is working on, and
    /// about the ones it has worked on.
    records: HashMap<i64, MissionRecord>,
}

/// The agent mission controller: the queue of missions waiting to run.
///
/// The controller is the desktop's own: one serves the whole application,
/// so the main shell and a project's workspace window share it, and the
/// queue survives the user navigating away from the page that started the
/// work.
///
/// The queue is first in, first out, and the missions run one at a time by
/// default. The concurrency is a field of the controller, and the ability
/// to run more than one at a time is exercised by its own test.
#[derive(Clone)]
pub struct AgentMissionController {
    inner: Arc<Controller>,
}

/// The controller's parts, behind one handle.
struct Controller {
    /// The state the missions run in.
    state: Arc<SharedAppState>,
    /// The queue, and the missions that are running.
    queue: Mutex<Queue>,
    /// The signal that wakes the runner when there is work.
    wake: Notify,
    /// How many missions the controller still has to do.
    outstanding: watch::Sender<usize>,
    /// How many missions may run at once.
    concurrency: usize,
}

impl AgentMissionController {
    /// The controller, running one mission at a time.
    pub fn new(state: Arc<SharedAppState>) -> Self {
        Self::with_concurrency(state, 1)
    }

    /// The controller, running as many missions at once as it is told to.
    ///
    /// A concurrency of none is one: the controller always runs at least
    /// one mission.
    pub fn with_concurrency(state: Arc<SharedAppState>, concurrency: usize) -> Self {
        let (outstanding, _) = watch::channel(0);
        Self {
            inner: Arc::new(Controller {
                state,
                queue: Mutex::new(Queue::default()),
                wake: Notify::new(),
                outstanding,
                concurrency: concurrency.max(1),
            }),
        }
    }

    /// Stop the run: the mission that is running is stopped, and the
    /// queue is emptied.
    ///
    /// This is not a pause. What was waiting is dropped — it never
    /// began — so nothing else starts behind the user's back.
    pub fn stop(&self) {
        let (turn_ids, outstanding) = {
            let mut queue = self.inner.queue.lock().expect("the queue is not poisoned");
            let running: Vec<i64> = queue.running.iter().map(|mission| mission.id).collect();
            let turn_ids: Vec<Uuid> = running
                .iter()
                .filter_map(|id| queue.records.get(id).and_then(|record| record.turn_id))
                .collect();
            // The mission that is running is dropped too: it leaves no
            // note, whatever its turn goes on to say.
            for mission_id in &running {
                if let Some(record) = queue.records.get_mut(mission_id) {
                    record.phase = MissionPhase::Cancelled;
                }
            }
            // The queue is emptied, and what was waiting is dropped.
            let dropped = queue.waiting.len();
            let waiting: Vec<i64> = queue.waiting.drain(..).map(|mission| mission.id).collect();
            for mission_id in waiting {
                if let Some(record) = queue.records.get_mut(&mission_id) {
                    record.phase = MissionPhase::Cancelled;
                }
            }
            queue.outstanding = queue.outstanding.saturating_sub(dropped);
            (turn_ids, queue.outstanding)
        };
        for turn_id in turn_ids {
            self.inner.state.turns().stop(turn_id);
        }
        self.inner.outstanding.send_replace(outstanding);
    }

    /// Put a mission in the queue.
    ///
    /// The mission runs when the controller reaches it: the queue is first
    /// in, first out.
    ///
    /// A mission the controller is already working on is not queued
    /// again: the running turn would lose its place, and the interrupt
    /// would find nothing to stop. The answer says whether the mission
    /// was queued.
    pub fn enqueue(&self, mission: MissionViewResponse) -> bool {
        let outstanding = {
            let mut queue = self.inner.queue.lock().expect("the queue is not poisoned");
            let in_flight = queue.records.get(&mission.id).is_some_and(|record| {
                matches!(record.phase, MissionPhase::Queued | MissionPhase::Running)
            });
            if in_flight {
                return false;
            }
            queue.waiting.push_back(mission.clone());
            queue.records.insert(
                mission.id,
                MissionRecord {
                    conversation_id: None,
                    turn_id: None,
                    phase: MissionPhase::Queued,
                    failure: None,
                    note: None,
                },
            );
            queue.outstanding += 1;
            queue.outstanding
        };
        self.inner.outstanding.send_replace(outstanding);
        self.inner.wake.notify_one();
        true
    }

    /// What the controller knows about a mission it is working on, or has
    /// worked on.
    pub fn record_of(&self, mission_id: i64) -> Option<MissionRecord> {
        let queue = self.inner.queue.lock().expect("the queue is not poisoned");
        queue.records.get(&mission_id).cloned()
    }

    /// Interrupt the mission that is running.
    ///
    /// The interrupt is the desktop's own stop: it names the turn the
    /// mission is running in, and the turn ends as cancelled rather than
    /// as failed — the user asked for it. The mission is dropped: it
    /// leaves no note, and the next mission in the queue starts.
    ///
    /// The answer says whether there was anything to interrupt.
    pub fn interrupt(&self, mission_id: i64) -> bool {
        let turn_id = {
            let mut queue = self.inner.queue.lock().expect("the queue is not poisoned");
            let Some(record) = queue.records.get_mut(&mission_id) else {
                return false;
            };
            // The mission is dropped whatever the turn does: a mission
            // the user interrupted leaves no note, even if the turn had
            // already finished by the time the interrupt arrived.
            record.phase = MissionPhase::Cancelled;
            record.turn_id
        };
        let Some(turn_id) = turn_id else {
            // The mission has not begun its turn yet: it is dropped, and
            // there is nothing to stop.
            return true;
        };
        self.inner.state.turns().stop(turn_id);
        true
    }

    /// The missions waiting to run, in the order they will run.
    #[cfg(test)]
    pub fn queued(&self) -> Vec<MissionViewResponse> {
        let queue = self.inner.queue.lock().expect("the queue is not poisoned");
        queue.waiting.iter().cloned().collect()
    }

    /// The missions that are running.
    #[cfg(test)]
    pub fn running(&self) -> Vec<MissionViewResponse> {
        let queue = self.inner.queue.lock().expect("the queue is not poisoned");
        queue.running.clone()
    }

    /// Wait until the controller has nothing left to do.
    ///
    /// This is how a test knows the work is over without waiting on a
    /// timer.
    #[cfg(test)]
    pub async fn idle(&self) {
        let mut outstanding = self.inner.outstanding.subscribe();
        outstanding
            .wait_for(|count| *count == 0)
            .await
            .expect("the controller is alive");
    }

    /// Drain the queue. This is the runner's loop, and it never returns:
    /// the controller waits for work, and takes it when it comes.
    pub async fn run(self) {
        loop {
            let mission = loop {
                if let Some(mission) = self.take_next() {
                    break mission;
                }
                self.inner.wake.notified().await;
            };
            let controller = self.clone();
            tokio::spawn(async move {
                controller.run_mission(mission).await;
            });
        }
    }

    /// Take the next mission, if there is one and a slot is free.
    fn take_next(&self) -> Option<MissionViewResponse> {
        let mut queue = self.inner.queue.lock().expect("the queue is not poisoned");
        if queue.running.len() >= self.inner.concurrency {
            return None;
        }
        let mission = queue.waiting.pop_front()?;
        queue.running.push(mission.clone());
        if let Some(record) = queue.records.get_mut(&mission.id) {
            record.phase = MissionPhase::Running;
        }
        Some(mission)
    }

    /// Run one mission, and mark it done.
    async fn run_mission(&self, mission: MissionViewResponse) {
        let mission_id = mission.id;
        // The turn is named by the id of the message that began it, and
        // a stop is routed by that id — so the controller keeps it, and
        // the interrupt names the mission rather than the turn.
        let turn_id = Uuid::new_v4();
        {
            let mut queue = self.inner.queue.lock().expect("the queue is not poisoned");
            if let Some(record) = queue.records.get_mut(&mission_id) {
                record.turn_id = Some(turn_id);
            }
        }
        // The conversation the agent works in is known as soon as the
        // turn opens it, and the mission's record is where the page
        // reads it from — so the record is told while the agent works.
        let inner = self.inner.clone();
        let outcome = run(
            &self.inner.state,
            &mission,
            turn_id,
            move |conversation_id| {
                let mut queue = inner.queue.lock().expect("the queue is not poisoned");
                if let Some(record) = queue.records.get_mut(&mission_id) {
                    record.conversation_id = Some(conversation_id);
                }
            },
        )
        .await;
        let (outstanding, dropped) = {
            let mut queue = self.inner.queue.lock().expect("the queue is not poisoned");
            queue.running.retain(|running| running.id != mission_id);
            queue.outstanding = queue.outstanding.saturating_sub(1);
            let dropped = queue
                .records
                .get(&mission_id)
                .map(|record| record.phase == MissionPhase::Cancelled)
                .unwrap_or(false);
            if let Some(record) = queue.records.get_mut(&mission_id) {
                // A mission the user interrupted is dropped: it keeps the
                // phase the interrupt gave it, whatever the turn said.
                if !dropped {
                    record.phase = match &outcome {
                        Ok(run) => match run.ending {
                            MissionEnding::Completed => MissionPhase::Completed,
                            MissionEnding::Failed(_) => MissionPhase::Failed,
                            MissionEnding::Cancelled => MissionPhase::Cancelled,
                        },
                        // The mission could not be run at all: the agent
                        // never got to it.
                        Err(_) => MissionPhase::Failed,
                    };
                }
                if let Ok(run) = &outcome {
                    record.conversation_id = Some(run.conversation_id);
                    // The note is the agent's own account of what it
                    // did: the page reads it, whether or not the server
                    // took it.
                    record.note = run.note.clone();
                } else {
                    // The mission could not be run at all: the reason
                    // is told to the user, who is told what is missing
                    // and who has to make it right.
                    if let Err(error) = &outcome {
                        record.failure = Some(failure_message(error));
                    }
                }
            }
            (queue.outstanding, dropped)
        };
        // The note is written here rather than in the run: a mission the
        // user interrupted is dropped, and the note is what a mission
        // keeps.
        if let (Ok(run), false) = (&outcome, dropped) {
            if let Some(content) = &run.note {
                write_note(
                    &self.inner.state,
                    mission_id,
                    run.conversation_id,
                    content.clone(),
                )
                .await;
            }
        }
        match outcome {
            Ok(run) => {
                tracing::info!(
                    mission_id,
                    conversation_id = %run.conversation_id,
                    "the mission was worked on"
                );
            }
            Err(error) => {
                tracing::error!(error = %error, mission_id, "the mission could not be run");
            }
        }
        self.inner.outstanding.send_replace(outstanding);
        self.inner.wake.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::{TimeZone, Utc};
    use logging_utils::{
        init_tracing, LogSender, LogSubmitter, LogSubmitterConfig, LoggingConfig, SubmitterError,
        TraceIdGenerator,
    };
    use serde_json::{json, Value};
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, Request, ResponseTemplate};

    use super::*;
    use crate::http::client::{HttpClient, MemoryStore};

    /// The ids the server would hand out.
    const CONVERSATION: &str = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
    const SYSTEM: &str = "11111111-1111-4111-8111-111111111111";
    const USER_1: &str = "22222222-2222-4222-8222-222222222222";
    const PART: &str = "66666666-6666-4666-8666-666666666666";
    const CREDENTIAL: &str = "55555555-5555-4555-8555-555555555555";
    const MODEL: &str = "qwen3-coder";

    /// The answer the agent gives.
    const ANSWER: &str = "I annotated the demographics form.";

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

    /// The request's body, as JSON.
    fn body_of(request: &Request) -> Option<Value> {
        serde_json::from_slice(&request.body).ok()
    }

    /// The mission the agent is to work on.
    fn mission() -> MissionViewResponse {
        MissionViewResponse {
            id: 10,
            project_code: "AEGIS-1".to_owned(),
            mission_kind: MissionKind::Crf,
            mission_code: "DEMOG".to_owned(),
            assignees: Vec::new(),
            created_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
        }
    }

    /// The mission with the given identifier.
    fn mission_with_id(id: i64) -> MissionViewResponse {
        MissionViewResponse { id, ..mission() }
    }

    /// A mission, as the server sends it back.
    fn mission_body(id: i64) -> Value {
        json!({
            "id": id,
            "projectCode": "AEGIS-1",
            "missionKind": "crf",
            "missionCode": "DEMOG",
            "assignees": [],
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        })
    }

    /// The custom agent, as the server sends it back.
    fn custom_agent_body() -> Value {
        json!({
            "code": CRF_ANNOTATOR,
            "description": "Annotates a clinical CRF form: what each of its items captures.",
            "preamble": CRF_ANNOTATOR_PREAMBLE,
            "tools": seed_of(CRF_ANNOTATOR)
                .expect("the annotator has a seed")
                .tools,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        })
    }

    /// The conversation, as the server sends it back: the system turn
    /// carries the custom agent's preamble.
    fn conversation_body() -> Value {
        json!({
            "id": CONVERSATION,
            "ownerCode": "u1",
            "title": "New conversation",
            "currentLeafTurnId": USER_1,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:01:00Z",
            "turns": [
                {
                    "id": SYSTEM, "parentTurnId": null, "role": "system",
                    "createdAt": "2026-01-01T00:00:00Z",
                    "parts": [{
                        "id": PART, "ordinal": 0, "kind": "text",
                        "text": CRF_ANNOTATOR_PREAMBLE, "data": null
                    }]
                },
                {
                    "id": USER_1, "parentTurnId": SYSTEM, "role": "user",
                    "createdAt": "2026-01-01T00:01:00Z",
                    "parts": [{
                        "id": PART, "ordinal": 0, "kind": "text",
                        "text": "Please annotate crf form with form id 7", "data": null
                    }]
                }
            ],
            "activePath": [SYSTEM, USER_1],
            "summaries": []
        })
    }

    /// The user's turn, as the server sends it back.
    fn user_turn_body() -> Value {
        json!({
            "id": USER_1,
            "parentTurnId": SYSTEM,
            "role": "user",
            "createdAt": "2026-01-01T00:01:00Z",
            "parts": [{
                "id": PART, "ordinal": 0, "kind": "text",
                "text": "Please annotate crf form with form id 7", "data": null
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

    /// The note, as the server sends it back.
    fn note_body(mission_id: i64) -> Value {
        json!({
            "id": 3,
            "missionId": mission_id,
            "conversationId": CONVERSATION,
            "content": format!("{CRF_ANNOTATOR}: {ANSWER}"),
            "createdAt": "2026-01-01T00:03:00Z",
            "updatedAt": "2026-01-01T00:03:00Z"
        })
    }

    /// The active credential, pointing at the provider.
    fn credential_body(base_url: &str) -> Value {
        json!({
            "id": CREDENTIAL,
            "name": "local",
            "baseUrl": base_url,
            "apiKey": "sk-secret",
            "modelId": MODEL,
            "contextWindow": 32_000,
            "isActive": true,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        })
    }

    /// The provider's streamed answer.
    fn streamed_answer(text: &str) -> ResponseTemplate {
        let frames = [
            json!({"type": "message_start", "message": {
                "id": "msg_1", "type": "message", "role": "assistant", "model": MODEL,
                "content": [], "stop_reason": null, "stop_sequence": null,
                "usage": {"input_tokens": 3, "output_tokens": 1}
            }}),
            json!({"type": "content_block_start", "index": 0,
                   "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 0,
                   "delta": {"type": "text_delta", "text": text}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "message_delta",
                   "delta": {"stop_reason": "end_turn", "stop_sequence": null},
                   "usage": {"output_tokens": 5}}),
        ];
        let body = frames
            .iter()
            .map(|frame| format!("data: {frame}\n\n"))
            .collect::<String>();
        ResponseTemplate::new(200).set_body_raw(body.into_bytes(), "text/event-stream")
    }

    /// Mount the server the mission runs against.
    async fn mount_server(server: &MockServer, provider: &str) {
        // The custom agent is not there yet, so it is created.
        Mock::given(method("GET"))
            .and(path("/api/agent/custom-agents/crf-annotator"))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "code": "not_found", "message": "no such custom agent"
            })))
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/agent/custom-agents"))
            .respond_with(ResponseTemplate::new(201).set_body_json(custom_agent_body()))
            .mount(server)
            .await;
        // The project's CRF versions, and the forms of the version.
        Mock::given(method("GET"))
            .and(path("/api/crf/projects/AEGIS-1/versions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "versions": [{
                    "id": 3, "projectCode": "AEGIS-1", "name": "Version 1",
                    "createdAt": "2026-01-01T00:00:00Z",
                    "updatedAt": "2026-01-01T00:00:00Z"
                }]
            })))
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/crf/versions/3/forms"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "forms": [{
                    "id": 7, "versionId": 3, "code": "DEMOG", "name": "Demographics",
                    "order": 1, "notSubmitted": false, "approved": false,
                    "reference": false,
                    "createdAt": "2026-01-01T00:00:00Z",
                    "updatedAt": "2026-01-01T00:00:00Z"
                }]
            })))
            .mount(server)
            .await;
        // The conversation, the message, the credential and the reply.
        Mock::given(method("POST"))
            .and(path("/api/agent/conversations"))
            .respond_with(ResponseTemplate::new(201).set_body_json(conversation_body()))
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path(format!(
                "/api/agent/conversations/{CONVERSATION}/messages"
            )))
            .respond_with(ResponseTemplate::new(201).set_body_json(user_turn_body()))
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path(format!("/api/agent/conversations/{CONVERSATION}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(conversation_body()))
            .mount(server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/agent/credentials/active"))
            .respond_with(ResponseTemplate::new(200).set_body_json(credential_body(provider)))
            .mount(server)
            .await;
        Mock::given(method("POST"))
            .and(path(format!(
                "/api/agent/conversations/{CONVERSATION}/replies"
            )))
            .respond_with(ResponseTemplate::new(201).set_body_json(agent_turn_body()))
            .mount(server)
            .await;
        // The mission's note.
        Mock::given(method("POST"))
            .and(path("/api/mission/by-mission/10/agent-notes"))
            .respond_with(ResponseTemplate::new(201).set_body_json(note_body(10)))
            .mount(server)
            .await;
    }

    /// The mission runs under its custom agent, and the mission is left
    /// with the agent's account of what it did.
    #[tokio::test]
    async fn a_mission_runs_under_its_custom_agent_and_leaves_its_note() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(streamed_answer(ANSWER))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(&server, &provider.uri()).await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);

        let run = super::run(&state, &mission(), Uuid::new_v4(), |_| {})
            .await
            .expect("the mission runs");

        assert_eq!(run.ending, MissionEnding::Completed);
        assert_eq!(
            run.conversation_id.to_string(),
            CONVERSATION,
            "the mission ran in another conversation"
        );
        // The note the mission is to be left with: the agent's own
        // closing words, prefixed with the custom agent's code. The
        // controller writes it — a mission the user interrupted is
        // dropped, and only the controller knows that.
        assert_eq!(
            run.note.as_deref(),
            Some(format!("{CRF_ANNOTATOR}: {ANSWER}").as_str()),
            "the mission was left with the wrong note"
        );

        // The custom agent was created with the desktop's seed: the
        // preamble, and the tools that annotate a form and nothing else.
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let created = requests
            .iter()
            .find(|request| {
                request.url.path() == "/api/agent/custom-agents"
                    && request.method == reqwest::Method::POST
            })
            .expect("the custom agent was created");
        let body = body_of(created).expect("the body is json");
        assert_eq!(body["code"], CRF_ANNOTATOR);
        assert_eq!(body["preamble"], CRF_ANNOTATOR_PREAMBLE);
        let tools: Vec<&str> = body["tools"]
            .as_array()
            .expect("the tools are a list")
            .iter()
            .map(|tool| tool.as_str().expect("a name"))
            .collect();
        assert_eq!(
            tools,
            seed_of(CRF_ANNOTATOR)
                .expect("the annotator has a seed")
                .tools
                .to_vec(),
            "the custom agent was created with the wrong tools: {body}"
        );

        // The conversation was created with the preamble as its own
        // prompt, and the prompt named the form to annotate.
        let create = requests
            .iter()
            .find(|request| request.url.path() == "/api/agent/conversations")
            .expect("the conversation was created");
        let body = body_of(create).expect("the body is json");
        assert_eq!(body["systemPrompt"], CRF_ANNOTATOR_PREAMBLE);

        let message = requests
            .iter()
            .find(|request| request.url.path().ends_with("/messages"))
            .expect("the prompt was sent");
        let body = body_of(message).expect("the body is json");
        assert_eq!(body["text"], "Please annotate crf form with form id 7");

        // The model was asked with the preamble and with only the tools
        // the custom agent named.
        let asked = provider
            .received_requests()
            .await
            .expect("the requests are recorded");
        let body = body_of(&asked[0]).expect("the body is json");
        assert_eq!(
            body["system"],
            json!([{ "type": "text", "text": CRF_ANNOTATOR_PREAMBLE }]),
            "the preamble did not reach the provider: {body}"
        );
        let offered: Vec<&str> = body["tools"]
            .as_array()
            .expect("the tools are a list")
            .iter()
            .map(|tool| tool["name"].as_str().expect("a name"))
            .collect();
        assert_eq!(
            offered,
            seed_of(CRF_ANNOTATOR)
                .expect("the annotator has a seed")
                .tools
                .to_vec(),
            "the model was offered the wrong tools: {body}"
        );
    }

    /// A mission whose custom agent the application does not hold and the
    /// desktop may not create is reported as missing, and the message
    /// says an administrator has to create it.
    #[tokio::test]
    async fn a_custom_agent_that_cannot_be_created_is_reported_as_missing() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/custom-agents/crf-annotator"))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "code": "not_found", "message": "no such custom agent"
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/agent/custom-agents"))
            .respond_with(ResponseTemplate::new(403).set_body_json(json!({
                "code": "forbidden", "message": "only an admin may write a custom agent"
            })))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp);

        let error = super::run(&state, &mission(), Uuid::new_v4(), |_| {})
            .await
            .expect_err("the mission does not run");

        let ApiError::Http { code, message, .. } = &error else {
            panic!("the error is an http error: {error:?}");
        };
        assert_eq!(code, "agent_mission_custom_agent_missing");
        assert!(
            message.contains(CRF_ANNOTATOR),
            "the error does not name the custom agent: {message}"
        );
        assert!(
            message.contains("administrator"),
            "the error does not say who has to create it: {message}"
        );
    }

    /// The missions run in the order they were enqueued, and one at a
    /// time.
    #[tokio::test]
    async fn the_missions_run_in_order_one_at_a_time() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(streamed_answer(ANSWER))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(&server, &provider.uri()).await;
        for id in [11, 12] {
            Mock::given(method("POST"))
                .and(path(format!("/api/mission/by-mission/{id}/agent-notes")))
                .respond_with(ResponseTemplate::new(201).set_body_json(note_body(id)))
                .mount(&server)
                .await;
        }

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        for id in [10, 11, 12] {
            controller.enqueue(mission_with_id(id));
        }
        controller.idle().await;

        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let paths: Vec<&str> = requests.iter().map(|request| request.url.path()).collect();

        // The notes were written in the order the missions were enqueued.
        let notes: Vec<&str> = paths
            .iter()
            .filter(|path| path.ends_with("/agent-notes"))
            .copied()
            .collect();
        assert_eq!(
            notes,
            vec![
                "/api/mission/by-mission/10/agent-notes",
                "/api/mission/by-mission/11/agent-notes",
                "/api/mission/by-mission/12/agent-notes",
            ],
            "the missions did not run in order: {paths:?}"
        );

        // And the note carries the agent's own account of what it did.
        let note = requests
            .iter()
            .find(|request| request.url.path().ends_with("/agent-notes"))
            .expect("a note was written");
        let body = body_of(note).expect("the body is json");
        assert_eq!(body["conversationId"], CONVERSATION);
        assert_eq!(body["content"], format!("{CRF_ANNOTATOR}: {ANSWER}"));

        // And only one ran at a time: the next conversation was created
        // only after the mission before it had left its note.
        let first_note = paths
            .iter()
            .position(|path| path.ends_with("/agent-notes"))
            .expect("a note was written");
        let conversations = paths[..first_note]
            .iter()
            .filter(|path| **path == "/api/agent/conversations")
            .count();
        assert_eq!(conversations, 1, "two missions ran at once: {paths:?}");
    }

    /// The controller can run more than one mission at a time.
    #[tokio::test]
    async fn the_controller_can_run_more_than_one_mission_at_a_time() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            // The model takes a moment, so the second mission is taken
            // while the first is still working.
            .respond_with(streamed_answer(ANSWER).set_delay(std::time::Duration::from_millis(150)))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(&server, &provider.uri()).await;
        for id in [11, 12] {
            Mock::given(method("POST"))
                .and(path(format!("/api/mission/by-mission/{id}/agent-notes")))
                .respond_with(ResponseTemplate::new(201).set_body_json(note_body(id)))
                .mount(&server)
                .await;
        }

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::with_concurrency(Arc::clone(&state), 2);
        tokio::spawn(controller.clone().run());

        for id in [10, 11] {
            controller.enqueue(mission_with_id(id));
        }
        controller.idle().await;

        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let paths: Vec<&str> = requests.iter().map(|request| request.url.path()).collect();

        // Two conversations were created before the first note was
        // written: the two missions were in flight together.
        let first_note = paths
            .iter()
            .position(|path| path.ends_with("/agent-notes"))
            .expect("a note was written");
        let conversations = paths[..first_note]
            .iter()
            .filter(|path| **path == "/api/agent/conversations")
            .count();
        assert_eq!(
            conversations, 2,
            "the missions did not run at once: {paths:?}"
        );
    }

    /// The list tells each mission's state apart: the one the
    /// controller is working on, the two the agent left notes on, and the
    /// one nothing has happened to.
    #[tokio::test]
    async fn the_list_tells_each_missions_state_apart() {
        let server = MockServer::start().await;
        // The project's missions.
        Mock::given(method("GET"))
            .and(path("/api/mission/by-project/AEGIS-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "missions": [
                    mission_body(10),
                    mission_body(11),
                    mission_body(12),
                    mission_body(13),
                ]
            })))
            .mount(&server)
            .await;
        // Their notes: the second mission was finished, the third failed,
        // and the fourth has none.
        for (mission_id, notes) in [
            (10, json!({ "agentNotes": [] })),
            (
                11,
                json!({
                    "agentNotes": [{
                        "id": 3, "missionId": 11, "conversationId": CONVERSATION,
                        "createdAt": "2026-01-01T00:00:00Z",
                        "updatedAt": "2026-01-01T00:00:00Z"
                    }]
                }),
            ),
            (
                12,
                json!({
                    "agentNotes": [{
                        "id": 4, "missionId": 12, "conversationId": CONVERSATION,
                        "createdAt": "2026-01-01T00:00:00Z",
                        "updatedAt": "2026-01-01T00:00:00Z"
                    }]
                }),
            ),
            (13, json!({ "agentNotes": [] })),
        ] {
            Mock::given(method("GET"))
                .and(path(format!(
                    "/api/mission/by-mission/{mission_id}/agent-notes"
                )))
                .respond_with(ResponseTemplate::new(200).set_body_json(notes))
                .mount(&server)
                .await;
        }
        // And the notes themselves: the second says the agent finished,
        // the third says it failed.
        Mock::given(method("GET"))
            .and(path("/api/mission/agent-notes/3"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": 3, "missionId": 11, "conversationId": CONVERSATION,
                "content": format!("{CRF_ANNOTATOR}: {ANSWER}"),
                "createdAt": "2026-01-01T00:00:00Z",
                "updatedAt": "2026-01-01T00:00:00Z"
            })))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/mission/agent-notes/4"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": 4, "missionId": 12, "conversationId": CONVERSATION,
                "content": format!("{CRF_ANNOTATOR} failed: the provider gave up"),
                "createdAt": "2026-01-01T00:00:00Z",
                "updatedAt": "2026-01-01T00:00:00Z"
            })))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::new(Arc::clone(&state));
        // The controller has the first mission in its queue.
        controller.enqueue(mission_with_id(10));

        let missions = super::list(&state, &controller, "AEGIS-1", MissionKind::Crf)
            .await
            .expect("the missions are listed");

        let states: Vec<AgentMissionState> = missions.iter().map(|m| m.state).collect();
        assert_eq!(
            states,
            vec![
                AgentMissionState::Queued,
                AgentMissionState::Done,
                AgentMissionState::Failed,
                AgentMissionState::NotStarted,
            ],
        );
        // The mission the agent worked in names the conversation it was
        // worked in.
        let conversation = missions
            .iter()
            .find(|m| m.id == 11)
            .expect("the mission is listed")
            .conversation_id
            .clone();
        assert_eq!(conversation.as_deref(), Some(CONVERSATION));

        // And the note the agent left is the mission's own account of
        // what it did: the user reads it without opening the
        // conversation.
        let note = missions
            .iter()
            .find(|m| m.id == 11)
            .expect("the mission is listed")
            .note
            .clone();
        assert_eq!(
            note.as_deref(),
            Some(format!("{CRF_ANNOTATOR}: {ANSWER}").as_str())
        );
    }

    /// One mission is put in the controller's queue, read from the server
    /// first: the controller runs the whole mission, not only its id.
    #[tokio::test]
    async fn one_mission_is_put_in_the_queue() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/mission/10"))
            .respond_with(ResponseTemplate::new(200).set_body_json(mission_body(10)))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::new(Arc::clone(&state));

        super::start(&state, &controller, 10)
            .await
            .expect("the mission is started");

        let queued = controller.queued();
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0].id, 10);
        assert_eq!(queued[0].project_code, "AEGIS-1");
    }

    /// The bulk start puts every mission the agent has not worked on into
    /// the queue, and leaves the ones it has worked on alone.
    #[tokio::test]
    async fn the_bulk_start_leaves_the_worked_on_missions_alone() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/mission/by-project/AEGIS-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "missions": [mission_body(10), mission_body(11), mission_body(12)]
            })))
            .mount(&server)
            .await;
        for (mission_id, notes) in [
            (10, json!({ "agentNotes": [] })),
            (
                11,
                json!({
                    "agentNotes": [{
                        "id": 3, "missionId": 11, "conversationId": CONVERSATION,
                        "createdAt": "2026-01-01T00:00:00Z",
                        "updatedAt": "2026-01-01T00:00:00Z"
                    }]
                }),
            ),
            (12, json!({ "agentNotes": [] })),
        ] {
            Mock::given(method("GET"))
                .and(path(format!(
                    "/api/mission/by-mission/{mission_id}/agent-notes"
                )))
                .respond_with(ResponseTemplate::new(200).set_body_json(notes))
                .mount(&server)
                .await;
        }

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::new(Arc::clone(&state));

        let started = super::start_unstarted(&state, &controller, "AEGIS-1", MissionKind::Crf)
            .await
            .expect("the missions are started");

        assert_eq!(started, 2, "the worked-on mission was started again");
        let queued: Vec<i64> = controller.queued().iter().map(|m| m.id).collect();
        assert_eq!(queued, vec![10, 12]);
    }

    /// Wait until the mission's turn has begun.
    async fn wait_for_turn(controller: &AgentMissionController, mission_id: i64) -> Uuid {
        for _ in 0..2000 {
            if let Some(record) = controller.record_of(mission_id) {
                if let Some(turn_id) = record.turn_id {
                    return turn_id;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        }
        panic!("the mission's turn never began");
    }

    /// A mission the agent is already working on is not queued again.
    ///
    /// Queueing it a second time would run it twice, and the record
    /// would lose the turn the interrupt needs to stop.
    #[tokio::test]
    async fn a_mission_that_is_already_running_is_not_queued_again() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            // The model takes a moment, so the mission is still working
            // when it is queued a second time.
            .respond_with(streamed_answer(ANSWER).set_delay(std::time::Duration::from_millis(300)))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(&server, &provider.uri()).await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission_with_id(10));
        let turn_id = wait_for_turn(&controller, 10).await;

        // The mission is working, so it is not queued again, and the
        // record keeps the turn the interrupt needs to stop.
        assert!(
            !controller.enqueue(mission_with_id(10)),
            "the running mission was queued again"
        );
        let record = controller.record_of(10).expect("the mission is known");
        assert_eq!(record.turn_id, Some(turn_id), "the turn was lost");
        assert_eq!(record.phase, MissionPhase::Running);

        controller.stop();
        controller.idle().await;
    }

    /// An interrupted mission is dropped: it leaves no note, and the next
    /// mission in the queue starts.
    #[tokio::test]
    async fn an_interrupted_mission_is_dropped_and_the_next_one_starts() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            // The model takes a moment, so the interrupt lands while the
            // mission is still working.
            .respond_with(streamed_answer(ANSWER).set_delay(std::time::Duration::from_millis(300)))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(&server, &provider.uri()).await;
        Mock::given(method("POST"))
            .and(path("/api/mission/by-mission/11/agent-notes"))
            .respond_with(ResponseTemplate::new(201).set_body_json(note_body(11)))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission_with_id(10));
        controller.enqueue(mission_with_id(11));

        // Wait until the first mission's turn has begun, and interrupt it.
        wait_for_turn(&controller, 10).await;
        assert!(
            controller.interrupt(10),
            "the running mission was not interrupted"
        );
        controller.idle().await;

        // The interrupted mission left no note; the next one ran.
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let notes: Vec<&str> = requests
            .iter()
            .map(|request| request.url.path())
            .filter(|path| path.ends_with("/agent-notes"))
            .collect();
        assert_eq!(
            notes,
            vec!["/api/mission/by-mission/11/agent-notes"],
            "the interrupted mission left a note: {notes:?}"
        );

        // And the interrupted mission reads as dropped.
        let record = controller.record_of(10).expect("the mission is known");
        assert_eq!(record.phase, MissionPhase::Cancelled);
    }

    /// Stopping the run stops the mission that is working and empties
    /// the queue: nothing else starts.
    #[tokio::test]
    async fn stopping_the_run_stops_the_work_and_empties_the_queue() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(streamed_answer(ANSWER).set_delay(std::time::Duration::from_millis(300)))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(&server, &provider.uri()).await;
        Mock::given(method("POST"))
            .and(path("/api/mission/by-mission/11/agent-notes"))
            .respond_with(ResponseTemplate::new(201).set_body_json(note_body(11)))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/mission/by-mission/12/agent-notes"))
            .respond_with(ResponseTemplate::new(201).set_body_json(note_body(12)))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission_with_id(10));
        controller.enqueue(mission_with_id(11));
        controller.enqueue(mission_with_id(12));

        // Wait until the first mission's turn has begun, and stop the
        // run.
        wait_for_turn(&controller, 10).await;
        controller.stop();
        controller.idle().await;

        // The queue was emptied, so the second and the third mission
        // never began: they left no note.
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let notes: Vec<&str> = requests
            .iter()
            .map(|request| request.url.path())
            .filter(|path| path.ends_with("/agent-notes"))
            .collect();
        assert!(
            notes.is_empty(),
            "a mission ran after the run was stopped: {notes:?}"
        );
        assert!(controller.queued().is_empty());
        assert!(controller.running().is_empty());
    }

    /// A turn that produced no words still leaves a note.
    #[test]
    fn a_mission_with_no_words_still_leaves_a_note() {
        let content = note(CRF_ANNOTATOR, "   ");

        assert!(content.starts_with(CRF_ANNOTATOR));
        assert!(!content.trim().is_empty());
    }

    /// A failed mission's note says the custom agent failed, and it is
    /// told from a finished mission's note by its wording.
    #[test]
    fn a_failed_missions_note_says_the_custom_agent_failed() {
        let content = failure_note(CRF_ANNOTATOR, "the provider gave up");

        assert!(content.starts_with(&format!("{CRF_ANNOTATOR} failed: ")));
        assert_ne!(
            content.split(':').next(),
            note(CRF_ANNOTATOR, "I annotated the form.")
                .split(':')
                .next(),
            "a failed mission's note is told from a finished one's"
        );
    }

    /// A mission's conversation is known while the agent is still working
    /// on it: the conversation exists from the moment the turn opens it.
    #[tokio::test]
    async fn the_missions_conversation_is_known_while_the_agent_works() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            // The model takes a moment, so the mission is still working
            // when the conversation is read.
            .respond_with(streamed_answer(ANSWER).set_delay(std::time::Duration::from_millis(400)))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(&server, &provider.uri()).await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission_with_id(10));

        let mut conversation = None;
        for _ in 0..2000 {
            if let Some(record) = controller.record_of(10) {
                if record.conversation_id.is_some() {
                    conversation = record.conversation_id;
                    break;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(2)).await;
        }
        let conversation = conversation.expect("the conversation was never known");
        assert_eq!(
            conversation.to_string(),
            CONVERSATION,
            "the mission's conversation was not the one the agent works in"
        );
        let record = controller.record_of(10).expect("the mission is known");
        assert_eq!(
            record.phase,
            MissionPhase::Running,
            "the mission was not working any more"
        );

        controller.stop();
        controller.idle().await;
    }

    /// A kind of mission the agent does not work on is refused: the page
    /// is told so rather than shown a list it cannot work on.
    #[tokio::test]
    async fn a_kind_the_agent_does_not_work_on_is_refused() {
        let server = MockServer::start().await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::new(Arc::clone(&state));

        let error = super::list(&state, &controller, "AEGIS-1", MissionKind::Sdtm)
            .await
            .expect_err("the kind was not refused");

        let ApiError::Http { code, message, .. } = &error else {
            panic!("the error is an http error: {error:?}");
        };
        assert_eq!(code, "agent_mission_no_agent");
        assert!(
            message.contains("does not work on this kind of mission"),
            "the error does not say the kind is not worked on: {message}"
        );
    }

    /// A mission that could not be run at all is told why: the custom
    /// agent is missing, and an administrator has to create it.
    #[tokio::test]
    async fn a_mission_that_could_not_be_run_is_told_why() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/custom-agents/crf-annotator"))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "code": "not_found", "message": "no such custom agent"
            })))
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/agent/custom-agents"))
            .respond_with(ResponseTemplate::new(403).set_body_json(json!({
                "code": "forbidden", "message": "only an admin may write a custom agent"
            })))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission_with_id(10));
        controller.idle().await;

        let record = controller.record_of(10).expect("the mission is known");
        assert_eq!(record.phase, MissionPhase::Failed);
        let failure = record.failure.expect("the failure was not told");
        assert!(
            failure.contains(CRF_ANNOTATOR),
            "the failure does not name the custom agent: {failure}"
        );
        assert!(
            failure.contains("administrator"),
            "the failure does not say who has to create it: {failure}"
        );
    }

    /// A note the server refused is survived: the mission still counts as
    /// run, and the conversation holds the record of what was done.
    #[tokio::test]
    async fn a_note_the_server_refused_is_survived() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(streamed_answer(ANSWER))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(&server, &provider.uri()).await;
        // The note is refused: only a project leader or a mission
        // assignee may write one.
        Mock::given(method("POST"))
            .and(path("/api/mission/by-mission/10/agent-notes"))
            .respond_with(ResponseTemplate::new(403).set_body_json(json!({
                "code": "forbidden", "message": "only a leader or an assignee may write a note"
            })))
            .with_priority(1)
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission_with_id(10));
        controller.idle().await;

        // The work was done, and the mission counts as run even though
        // the note was refused.
        let record = controller.record_of(10).expect("the mission is known");
        assert_eq!(
            record.phase,
            MissionPhase::Completed,
            "the refused note cost the mission its work"
        );
        assert!(
            record.conversation_id.is_some(),
            "the conversation was lost with the note"
        );
    }
}
