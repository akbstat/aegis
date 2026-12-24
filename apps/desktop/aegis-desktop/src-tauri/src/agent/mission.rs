//! The agent mission: the mission, the custom agent that runs it, and
//! the prompt that starts it.
//!
//! An agent mission is the work the agent is set to do inside a project.
//! It is stored, in the agent crate, beside the conversation the work
//! happens in: it is named by its project, its kind and its code, and it
//! carries the summary the agent wrote about it.
//!
//! What the desktop owns is the *run* of that work. The controller
//! assembles the run when it enqueues the work and lets it go when the
//! mission is done. A run records an attempt — the record of work
//! actually done — as soon as the conversation exists, and writes the
//! mission's summary when the turn ends. An interrupted run leaves
//! nothing behind: the attempt is removed and no summary is written.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use uuid::Uuid;

use agent_runner::AgentEvent;
use serde::Serialize;
use tokio::sync::{watch, Notify};
use tokio::task::JoinHandle;

use crate::http::agent::agent_mission::{
    self, AgentMissionKind, AgentMissionViewResponse, CreateAgentMissionAttemptRequest,
    UpdateAgentMissionSummaryRequest,
};
use crate::http::agent::custom_agent::{self, CustomAgentViewResponse};
use crate::http::crf::form;
use crate::http::crf::version;
use crate::http::dto::{ApiError, Role};
use crate::http::project;
use crate::state::SharedAppState;
use crate::system::jwt_claims;

use super::turn::{self, TurnRequest};

/// The attempt a run records, and the task that records it.
///
/// The turn's sink cannot wait, so the attempt is recorded in the
/// background and awaited once the turn has ended.
type RecordedAttempt = Arc<Mutex<Option<JoinHandle<Result<Uuid, ApiError>>>>>;

/// The custom agent that annotates a CRF form.
pub const CRF_ANNOTATOR: &str = "crf-annotator";

/// The owner an attempt carries when the work is the application's.
///
/// The person who pressed start asked for the work; the desktop's
/// controller did it, on the application's own behalf, and the record
/// says so. See ADR 0026.
pub const SYSTEM_OWNER: &str = "system";

/// The custom agent that runs a mission of a kind, and the prompt that
/// starts the work.
pub struct MissionAgent {
    /// The custom agent's code.
    pub custom_agent_code: &'static str,
    /// The prompt that starts the work. `{id}` is the CRF form's id.
    pub prompt: &'static str,
}

/// The agent of each agent mission kind.
///
/// A kind with no agent is a kind the agent does not work on yet.
pub fn agent_of(kind: AgentMissionKind) -> Option<MissionAgent> {
    match kind {
        AgentMissionKind::Crf => Some(MissionAgent {
            custom_agent_code: CRF_ANNOTATOR,
            prompt: "Please annotate crf form with form id {id}",
        }),
        AgentMissionKind::SdtmSpec
        | AgentMissionKind::SdtmProgramming
        | AgentMissionKind::AdamSpec
        | AgentMissionKind::AdamProgramming
        | AgentMissionKind::Tfl
        | AgentMissionKind::Assignment => None,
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
    /// The attempt the run recorded, when it recorded one.
    ///
    /// `None` when the turn was stopped before the conversation was
    /// opened, or when the server refused the attempt.
    pub attempt_id: Option<Uuid>,
    /// The account the mission is to be left with.
    ///
    /// `None` when the mission was stopped: a dropped mission leaves
    /// nothing behind.
    pub summary: Option<String>,
    /// How the turn ended.
    pub ending: MissionEnding,
}

/// How a mission's work stands, as the controller knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// at all. A mission the agent worked on and failed leaves a summary
    /// that says so, and has no failure of its own.
    pub failure: Option<String>,
    /// The account the mission was left with, when it has one.
    pub summary: Option<String>,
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
pub struct AgentMissionRow {
    /// The mission's identifier.
    pub id: Uuid,
    /// The mission's code.
    pub mission_code: String,
    /// How the mission's work stands.
    pub state: AgentMissionState,
    /// Why the mission could not be worked on, when it could not be run
    /// at all.
    pub failure: Option<String>,
    /// The account the mission was left with, when it has one.
    pub summary: Option<String>,
}

/// The missions of a project and a kind, with the state of each.
///
/// The state is read from what the controller knows and from the summary
/// the missions carry. The controller's own record is the live truth: it
/// knows what it is working on and how the work ended. A summary is the
/// durable truth: the agent left one, so it worked on the mission.
///
/// A kind the agent does not work on has no missions to show: the page
/// is told so rather than shown a list it cannot work on.
pub async fn list(
    app_state: &SharedAppState,
    controller: &AgentMissionController,
    project_code: &str,
    kind: AgentMissionKind,
) -> Result<Vec<AgentMissionRow>, ApiError> {
    if agent_of(kind).is_none() {
        return Err(no_agent_for_kind());
    }
    let missions =
        agent_mission::list_by_project(app_state.http_client(), project_code, Some(kind)).await?;
    let mut rows = Vec::with_capacity(missions.len());
    for mission in &missions {
        // The controller's record is read once: it holds the state, the
        // failure and the account, and the queue's lock is taken once for
        // all three.
        let record = controller.record_of(mission.id);
        let (state, summary) = state_of(record.as_ref(), mission);
        rows.push(AgentMissionRow {
            id: mission.id,
            mission_code: mission.mission_code.clone(),
            state,
            failure: record.and_then(|record| record.failure),
            summary,
        });
    }
    Ok(rows)
}

/// Put one mission into the controller's queue.
///
/// The mission is read from the server first: the controller runs the
/// mission, and it needs the whole of it — its project, its kind and its
/// code — not only its identifier.
pub async fn start(
    app_state: &SharedAppState,
    controller: &AgentMissionController,
    agent_mission_id: Uuid,
) -> Result<(), ApiError> {
    let mission = agent_mission::get_by_id(app_state.http_client(), agent_mission_id).await?;
    let agent = agent_of(mission.mission_kind).ok_or_else(no_agent_for_kind)?;
    // The work is the application's, and the server's rules say who may
    // record it. The run is refused at the press, before anything is
    // queued, so that the work is never done and then forgotten.
    ensure_may_run(app_state, &mission.project_code).await?;
    // The custom agent is checked before the mission is queued: the
    // user is told at once that it is not there, rather than the
    // mission failing in the background.
    resolve_custom_agent(app_state, agent.custom_agent_code).await?;
    controller.enqueue(mission);
    Ok(())
}

/// Put every mission of a project and a kind that has not been started
/// into the controller's queue, and say how many there were.
///
/// A mission the agent has worked on is one it has left a summary on: the
/// summary is the record that it worked on the mission. A mission that
/// was stopped was dropped — it left nothing behind — so it is started
/// again rather than left for the user to start by hand.
///
/// A mission the controller is already working on is left alone: it has
/// been started, and queueing it again would run it twice.
///
/// The run is refused whole, rather than every mission failing the same
/// way: a run that could not work at all is never queued.
pub async fn start_unstarted(
    app_state: &SharedAppState,
    controller: &AgentMissionController,
    project_code: &str,
    kind: AgentMissionKind,
) -> Result<usize, ApiError> {
    let agent = agent_of(kind).ok_or_else(no_agent_for_kind)?;
    // The work is the application's, and the server's rules say who may
    // record it. The run is refused whole, rather than every mission
    // failing the same way.
    ensure_may_run(app_state, project_code).await?;
    resolve_custom_agent(app_state, agent.custom_agent_code).await?;
    let missions =
        agent_mission::list_by_project(app_state.http_client(), project_code, Some(kind)).await?;
    let mut started = 0;
    for mission in missions {
        if mission.mission_summary.is_some() {
            continue;
        }
        if controller.enqueue(mission) {
            started += 1;
        }
    }
    Ok(started)
}

/// How the mission's work stands, and the account it carries.
///
/// The controller's record is the live truth. A mission it does not know
/// is read from the server: a summary means the work is done or failed,
/// told by the wording, and no summary means it has not been started.
///
/// That last collapse is the one the mission agent note made too: a
/// mission that was begun but never finished reads as not started,
/// because there is no sixth state for it and because the next run
/// clears the attempt it replaces anyway.
fn state_of(
    record: Option<&MissionRecord>,
    mission: &AgentMissionViewResponse,
) -> (AgentMissionState, Option<String>) {
    if let Some(record) = record {
        let state = match record.phase {
            MissionPhase::Queued => AgentMissionState::Queued,
            MissionPhase::Running => AgentMissionState::Running,
            MissionPhase::Completed => AgentMissionState::Done,
            MissionPhase::Failed => AgentMissionState::Failed,
            // A mission that was stopped was dropped: it left nothing
            // behind, so it has not been started.
            MissionPhase::Cancelled => AgentMissionState::NotStarted,
        };
        return (state, record.summary.clone());
    }
    match &mission.mission_summary {
        Some(summary) if summary_failed(summary) => {
            (AgentMissionState::Failed, Some(summary.clone()))
        }
        Some(summary) => (AgentMissionState::Done, Some(summary.clone())),
        None => (AgentMissionState::NotStarted, None),
    }
}

/// Whether the summary's wording says the agent failed.
///
/// The wording is the desktop's own — the desktop writes the summary —
/// so the desktop is the one that reads it. A finished mission's summary
/// begins with the custom agent's code and a colon; a failed one's says
/// the custom agent failed.
fn summary_failed(summary: &str) -> bool {
    match summary.split_once(':') {
        Some((head, _)) => head.trim_end().ends_with(" failed"),
        None => false,
    }
}

/// Run a mission: hand it to the custom agent that works on it, and
/// leave the mission with the agent's account of what it did.
///
/// The custom agent's preamble becomes the conversation's own prompt, and
/// the model is offered the tools the custom agent names. The attempt is
/// recorded as soon as the conversation exists, so that the mission says
/// the work was begun while it is being done. When the turn ends, the
/// agent's closing words are written onto the mission as its summary.
///
/// The conversation is told to the caller as soon as the turn opens it,
/// so that the mission's conversation is known while the agent is still
/// working on it.
pub async fn run(
    app_state: &SharedAppState,
    mission: &AgentMissionViewResponse,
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
    // The attempt is recorded in the background: the turn's sink cannot
    // wait, and the attempt is awaited once the turn has ended.
    let attempt: RecordedAttempt = Arc::new(Mutex::new(None));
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
                    // while the agent is still working, and the attempt
                    // that names it is recorded there and then.
                    if let Ok(id) = Uuid::parse_str(conversation_id) {
                        on_conversation(id);
                        let state = app_state.clone();
                        let mission_id = mission.id;
                        let custom_agent_code = custom_agent.code.clone();
                        let handle = tokio::spawn(async move {
                            record_attempt(&state, mission_id, &custom_agent_code, id).await
                        });
                        *attempt.lock().expect("the attempt is not poisoned") = Some(handle);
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

    // The attempt is awaited: the run's record of what it did is not
    // whole until the attempt is written.
    let recorded = attempt.lock().expect("the attempt is not poisoned").take();
    let attempt_id = match recorded {
        Some(handle) => match handle.await {
            Ok(Ok(id)) => Some(id),
            Ok(Err(error)) => {
                tracing::error!(
                    error = %error,
                    mission_id = %mission.id,
                    "the attempt could not be recorded"
                );
                None
            }
            Err(error) => {
                tracing::error!(
                    error = %error,
                    mission_id = %mission.id,
                    "the attempt could not be recorded"
                );
                None
            }
        },
        None => None,
    };

    // A mission that was stopped is dropped: it leaves no summary.
    if ending == MissionEnding::Cancelled {
        return Ok(MissionRun {
            conversation_id: outcome.conversation_id,
            attempt_id,
            summary: None,
            ending,
        });
    }

    let account = match &ending {
        MissionEnding::Failed(message) => failure_summary(&custom_agent.code, message),
        _ => summary(&custom_agent.code, &words),
    };

    Ok(MissionRun {
        conversation_id: outcome.conversation_id,
        attempt_id,
        summary: Some(account),
        ending,
    })
}

/// The summary a finished mission is left with.
///
/// The agent's own account of what it did, prefixed with the custom
/// agent's code — so that a reader of the mission knows what the agent
/// was configured to do.
fn summary(custom_agent_code: &str, words: &str) -> String {
    if words.trim().is_empty() {
        return format!(
            "{custom_agent_code}: the agent finished the mission and left no account of what it did."
        );
    }
    format!("{custom_agent_code}: {}", words.trim())
}

/// The summary a failed mission is left with.
///
/// The failure is told from a finished mission by its wording: a
/// finished mission's summary begins with the custom agent's code and a
/// colon, and a failed one's says the custom agent failed.
fn failure_summary(custom_agent_code: &str, reason: &str) -> String {
    format!("{custom_agent_code} failed: {reason}")
}

/// Record the attempt: the work that has been started.
///
/// The attempt is the application's own, and it names the custom agent
/// the work ran under and the conversation it happened in.
async fn record_attempt(
    app_state: &SharedAppState,
    agent_mission_id: Uuid,
    custom_agent_code: &str,
    conversation_id: Uuid,
) -> Result<Uuid, ApiError> {
    let attempt = agent_mission::create_attempt(
        app_state.http_client(),
        agent_mission_id,
        CreateAgentMissionAttemptRequest {
            owner: SYSTEM_OWNER.to_owned(),
            custom_agent_code: custom_agent_code.to_owned(),
            conversation_id,
        },
    )
    .await?;
    Ok(attempt.id)
}

/// Write the mission's summary: the agent's own account of what it did.
///
/// The summary may be refused: only a project leader or the owner of an
/// attempt may write one. A refused summary is logged and the work still
/// counts — the conversation holds the record of what was done.
pub async fn write_summary(
    app_state: &SharedAppState,
    agent_mission_id: Uuid,
    summary: String,
) -> Option<AgentMissionViewResponse> {
    match agent_mission::update_summary(
        app_state.http_client(),
        agent_mission_id,
        UpdateAgentMissionSummaryRequest {
            mission_summary: summary,
        },
    )
    .await
    {
        Ok(mission) => Some(mission),
        Err(error) => {
            tracing::error!(
                error = %error,
                mission_id = %agent_mission_id,
                "the mission's summary could not be written"
            );
            None
        }
    }
}

/// Remove the attempt the application made on a mission.
///
/// A run that is started again replaces the run before it, and a run the
/// user interrupted leaves nothing behind. Only the application's own
/// attempt is touched: another owner's attempt is not the desktop's to
/// remove.
async fn clear_attempt(app_state: &SharedAppState, agent_mission_id: Uuid) -> Result<(), ApiError> {
    let client = app_state.http_client();
    let attempts = agent_mission::list_attempts_by_mission(client, agent_mission_id).await?;
    for attempt in attempts {
        if attempt.owner == SYSTEM_OWNER {
            agent_mission::delete_attempt(client, attempt.id).await?;
        }
    }
    Ok(())
}

/// Remove one attempt by its identifier.
async fn remove_attempt(app_state: &SharedAppState, attempt_id: Uuid) {
    if let Err(error) = agent_mission::delete_attempt(app_state.http_client(), attempt_id).await {
        tracing::error!(
            error = %error,
            attempt_id = %attempt_id,
            "the attempt could not be removed"
        );
    }
}

/// Whether the signed-in user may record the application's work.
///
/// The server's rules decide this: only an admin or a root may record an
/// attempt the application owns, and only a project leader may write the
/// mission's summary. The role is in the access token, and the project's
/// leaders are in the project.
async fn ensure_may_run(app_state: &SharedAppState, project_code: &str) -> Result<(), ApiError> {
    let token = app_state
        .http_client()
        .tokens()
        .access_token()
        .await?
        .ok_or_else(|| ApiError::Store {
            message: "no access token".into(),
        })?;
    let role = jwt_claims::decode_role(&token)?;
    if !matches!(role, Role::Root | Role::Admin) {
        return Err(may_not_run());
    }
    let user_code = jwt_claims::decode_sub(&token)?;
    let project = project::get_by_code(app_state.http_client(), project_code).await?;
    if !project
        .members
        .leaders
        .iter()
        .any(|leader| leader.code == user_code)
    {
        return Err(may_not_lead());
    }
    Ok(())
}

/// The error a run that may not be made is reported with.
///
/// Only an admin or a root may record an attempt the application owns.
/// The code is one the page knows, so that it says the refusal in the
/// reader's own words.
fn may_not_run() -> ApiError {
    ApiError::Http {
        status: 0,
        code: "agent_mission_may_not_run".into(),
        message:
            "the agent mission's work is the application's, and a root or admin user has to run it"
                .into(),
    }
}

/// The error a run that may not be made is reported with.
///
/// Only a project leader may write the mission's summary. The code is
/// one the page knows, so that it says the refusal in the reader's own
/// words.
fn may_not_lead() -> ApiError {
    ApiError::Http {
        status: 0,
        code: "agent_mission_may_not_lead".into(),
        message: "the agent mission's work is the application's, and a leader of this project has to run it"
            .into(),
    }
}

/// The custom agent that does the work.
///
/// The custom agent is the server's record: it is fetched by its code.
/// The desktop never creates one — a custom agent is the admin's to
/// configure — so a mission that needs one that is not there is told
/// so, and told who has to configure it.
async fn resolve_custom_agent(
    app_state: &SharedAppState,
    code: &str,
) -> Result<CustomAgentViewResponse, ApiError> {
    match custom_agent::get_by_code(app_state.http_client(), code).await {
        Ok(agent) => Ok(agent),
        Err(ApiError::Http { status: 404, .. }) => Err(missing_custom_agent(code)),
        Err(error) => Err(error),
    }
}

/// The error a custom agent that is not there is reported with.
///
/// The custom agent is the admin's to configure, and the root's: the
/// desktop does not write one, so the user is told who has to.
fn missing_custom_agent(code: &str) -> ApiError {
    ApiError::Http {
        status: 0,
        code: "agent_mission_custom_agent_missing".into(),
        message: format!(
            "the custom agent {code} is not found, and a root or admin user has to configure it"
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
    mission: &AgentMissionViewResponse,
    template: &str,
) -> Result<String, ApiError> {
    match mission.mission_kind {
        AgentMissionKind::Crf => {
            let id = crf_form_id(app_state, &mission.project_code, &mission.mission_code).await?;
            Ok(template.replace("{id}", &id.to_string()))
        }
        AgentMissionKind::SdtmSpec
        | AgentMissionKind::SdtmProgramming
        | AgentMissionKind::AdamSpec
        | AgentMissionKind::AdamProgramming
        | AgentMissionKind::Tfl
        | AgentMissionKind::Assignment => Err(no_agent_for_kind()),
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
    waiting: VecDeque<AgentMissionViewResponse>,
    /// The missions that are running.
    running: Vec<AgentMissionViewResponse>,
    /// How many missions the controller still has to do: the ones waiting
    /// and the ones running.
    outstanding: usize,
    /// What the controller knows about the missions it is working on, and
    /// about the ones it has worked on.
    records: HashMap<Uuid, MissionRecord>,
}

/// The agent mission controller: the queue of missions waiting to run.
///
/// The controller is the desktop's own: one serves the whole application,
/// so the main shell and a project's workspace window share it, and the
/// queue survives the user navigating away from the page that started
/// the work.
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
            let running: Vec<Uuid> = queue.running.iter().map(|mission| mission.id).collect();
            let turn_ids: Vec<Uuid> = running
                .iter()
                .filter_map(|id| queue.records.get(id).and_then(|record| record.turn_id))
                .collect();
            // The mission that is running is dropped too: it leaves
            // nothing behind, whatever its turn goes on to say.
            for mission_id in &running {
                if let Some(record) = queue.records.get_mut(mission_id) {
                    record.phase = MissionPhase::Cancelled;
                }
            }
            // The queue is emptied, and what was waiting is dropped.
            let dropped = queue.waiting.len();
            let waiting: Vec<Uuid> = queue.waiting.drain(..).map(|mission| mission.id).collect();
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
    pub fn enqueue(&self, mission: AgentMissionViewResponse) -> bool {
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
                    summary: None,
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
    pub fn record_of(&self, mission_id: Uuid) -> Option<MissionRecord> {
        let queue = self.inner.queue.lock().expect("the queue is not poisoned");
        queue.records.get(&mission_id).cloned()
    }

    /// Interrupt the mission that is running.
    ///
    /// The interrupt is the desktop's own stop: it names the turn the
    /// mission is running in, and the turn ends as cancelled rather than
    /// as failed — the user asked for it. The mission is dropped: it
    /// leaves nothing behind, and the next mission in the queue starts.
    ///
    /// The answer says whether there was anything to interrupt.
    pub fn interrupt(&self, mission_id: Uuid) -> bool {
        let turn_id = {
            let mut queue = self.inner.queue.lock().expect("the queue is not poisoned");
            let Some(record) = queue.records.get_mut(&mission_id) else {
                return false;
            };
            // The mission is dropped whatever the turn does: a mission
            // the user interrupted leaves nothing behind, even if the
            // turn had already finished by the time the interrupt
            // arrived.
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
    pub fn queued(&self) -> Vec<AgentMissionViewResponse> {
        let queue = self.inner.queue.lock().expect("the queue is not poisoned");
        queue.waiting.iter().cloned().collect()
    }

    /// The missions that are running.
    #[cfg(test)]
    pub fn running(&self) -> Vec<AgentMissionViewResponse> {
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
    fn take_next(&self) -> Option<AgentMissionViewResponse> {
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
    async fn run_mission(&self, mission: AgentMissionViewResponse) {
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
        // A run that is started again replaces the run before it: the
        // attempt the application made is removed, so that the new one
        // can be recorded. One owner holds one attempt on one agent
        // mission, and the owner here is the application.
        if let Err(error) = clear_attempt(&self.inner.state, mission_id).await {
            tracing::error!(
                error = %error,
                mission_id = %mission_id,
                "the attempt of the earlier run could not be removed"
            );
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
                    // The summary is the agent's own account of what it
                    // did: the page reads it, whether or not the server
                    // took it.
                    record.summary = run.summary.clone();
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
        // The summary is written here rather than in the run: a mission
        // the user interrupted is dropped, and the summary is what a
        // mission keeps.
        if let Ok(run) = &outcome {
            if dropped {
                // The mission was interrupted: it leaves nothing behind,
                // and the attempt that was recorded is removed.
                if let Some(attempt_id) = run.attempt_id {
                    remove_attempt(&self.inner.state, attempt_id).await;
                }
            } else if let Some(summary) = &run.summary {
                write_summary(&self.inner.state, mission_id, summary.clone()).await;
            }
        }
        match outcome {
            Ok(run) => {
                tracing::info!(
                    mission_id = %mission_id,
                    conversation_id = %run.conversation_id,
                    "the mission was worked on"
                );
            }
            Err(error) => {
                tracing::error!(error = %error, mission_id = %mission_id, "the mission could not be run");
            }
        }
        self.inner.outstanding.send_replace(outstanding);
        self.inner.wake.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    use chrono::{TimeZone, Utc};
    use logging_utils::{
        init_tracing, LogSender, LogSubmitter, LogSubmitterConfig, LoggingConfig, SubmitterError,
        TraceIdGenerator,
    };
    use serde_json::{json, Value};
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, Request, ResponseTemplate};

    use super::*;
    use crate::http::client::{HttpClient, MemoryStore, TokenStore};

    /// The answer the agent gives.
    const ANSWER: &str = "I annotated the demographics form.";

    /// The preamble the custom agent carries.
    ///
    /// The custom agent is the admin's own record: the desktop reads it
    /// and never writes it, so the wording here is the test's, not the
    /// application's.
    const PREAMBLE: &str = "You annotate clinical CRF forms.";

    /// The tools the custom agent may call.
    const TOOLS: &[&str] = &["get_crf_form_details", "create_crf_annotation"];

    /// The ids the conversation holds.
    const CONVERSATION: &str = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
    const SYSTEM: &str = "11111111-1111-4111-8111-111111111111";
    const USER_1: &str = "22222222-2222-4222-8222-222222222222";
    const PART: &str = "66666666-6666-4666-8666-666666666666";
    const CREDENTIAL: &str = "55555555-5555-4555-8555-555555555555";
    const MODEL: &str = "qwen3-coder";

    /// The id the server hands out for a mission.
    fn mission_id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    /// The id the server hands out for the attempt of a mission.
    fn attempt_id(n: u128) -> Uuid {
        Uuid::from_u128(1000 + n)
    }

    /// The access token the signed-in user carries.
    ///
    /// The claims are read without verification, so a token like this one
    /// is enough to say who the user is and what they may do.
    fn token(user: &str, role: &str) -> String {
        let b64 = |s: &str| URL_SAFE_NO_PAD.encode(s.as_bytes());
        let header = b64(r#"{"alg":"HS256","typ":"JWT"}"#);
        let payload = b64(&format!(r#"{{"sub":"{user}","role":"{role}","ver":1}}"#));
        format!("{header}.{payload}.sig")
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

    /// The application state, wired to a base url and to a signed-in
    /// user who may record the application's work.
    async fn app_state(base_url: &str, temp: &tempfile::TempDir) -> SharedAppState {
        app_state_as(base_url, temp, "alice", "admin").await
    }

    /// The application state, wired to a base url and to a signed-in
    /// user.
    async fn app_state_as(
        base_url: &str,
        temp: &tempfile::TempDir,
        user: &str,
        role: &str,
    ) -> SharedAppState {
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
        let store = Arc::new(MemoryStore::default());
        let _ = store.set_access_token(&token(user, role)).await;
        let _ = store.set_refresh_token("RT").await;
        SharedAppState::new(
            HttpClient::new(base_url.to_owned(), store),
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
    fn mission(n: u128) -> AgentMissionViewResponse {
        agent_mission(n, None)
    }

    /// The mission the agent is to work on, with the account it carries.
    fn agent_mission(n: u128, summary: Option<&str>) -> AgentMissionViewResponse {
        AgentMissionViewResponse {
            id: mission_id(n),
            project_code: "AEGIS-1".to_owned(),
            mission_kind: AgentMissionKind::Crf,
            mission_code: "DEMOG".to_owned(),
            mission_summary: summary.map(str::to_owned),
            created_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
        }
    }

    /// An agent mission, as the server sends it back.
    fn agent_mission_body(n: u128, summary: Option<&str>) -> Value {
        json!({
            "id": mission_id(n).to_string(),
            "projectCode": "AEGIS-1",
            "missionKind": "crf",
            "missionCode": "DEMOG",
            "missionSummary": summary,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        })
    }

    /// The attempt, as the server sends it back.
    fn attempt_body(n: u128) -> Value {
        json!({
            "id": attempt_id(n).to_string(),
            "agentMissionId": mission_id(n).to_string(),
            "owner": SYSTEM_OWNER,
            "customAgentCode": CRF_ANNOTATOR,
            "conversationId": CONVERSATION,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        })
    }

    /// The project, with its leaders.
    fn project_body(leaders: &[&str]) -> Value {
        let leaders: Vec<Value> = leaders
            .iter()
            .map(|code| json!({ "code": code, "name": code }))
            .collect();
        json!({
            "id": 1, "code": "AEGIS-1", "description": "A study",
            "configurations": { "tags": [] },
            "members": { "leaders": leaders, "workers": [] },
            "unblindMembers": { "leaders": [], "workers": [] },
            "active": true,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        })
    }

    /// The custom agent the admin configured.
    fn custom_agent_body() -> Value {
        json!({
            "code": CRF_ANNOTATOR,
            "description": "Annotates a clinical CRF form.",
            "preamble": PREAMBLE,
            "tools": TOOLS,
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
                        "text": PREAMBLE, "data": null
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
            json!({"type": "message_stop"}),
        ];
        let body = frames
            .iter()
            .map(|frame| format!("data: {frame}\n\n"))
            .collect::<String>();
        ResponseTemplate::new(200).set_body_raw(body.into_bytes(), "text/event-stream")
    }

    /// Mount the custom agent the admin configured.
    async fn mount_custom_agent(server: &MockServer) {
        Mock::given(method("GET"))
            .and(path(format!("/api/agent/custom-agents/{CRF_ANNOTATOR}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(custom_agent_body()))
            .mount(server)
            .await;
    }

    /// Mount the project, with the signed-in user among its leaders.
    async fn mount_project(server: &MockServer) {
        Mock::given(method("GET"))
            .and(path("/api/project/AEGIS-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(project_body(&["alice"])))
            .mount(server)
            .await;
    }

    /// Mount the project's agent missions.
    async fn mount_missions(server: &MockServer, missions: Vec<Value>) {
        Mock::given(method("GET"))
            .and(path("/api/agent/agent-missions/by-project/AEGIS-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "agentMissions": missions
            })))
            .mount(server)
            .await;
    }

    /// Mount one agent mission, and the attempts and the summary that
    /// belong to it.
    async fn mount_agent_mission(server: &MockServer, n: u128) {
        Mock::given(method("GET"))
            .and(path(format!("/api/agent/agent-missions/{}", mission_id(n))))
            .respond_with(ResponseTemplate::new(200).set_body_json(agent_mission_body(n, None)))
            .mount(server)
            .await;
        // The attempts of the mission: there are none to begin with.
        Mock::given(method("GET"))
            .and(path(format!(
                "/api/agent/agent-missions/by-mission/{}/attempts",
                mission_id(n)
            )))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "attempts": [] })))
            .mount(server)
            .await;
        // The attempt the run records.
        Mock::given(method("POST"))
            .and(path(format!(
                "/api/agent/agent-missions/by-mission/{}/attempts",
                mission_id(n)
            )))
            .respond_with(ResponseTemplate::new(201).set_body_json(attempt_body(n)))
            .mount(server)
            .await;
        // The summary the run writes.
        Mock::given(method("PATCH"))
            .and(path(format!(
                "/api/agent/agent-missions/{}/summary",
                mission_id(n)
            )))
            .respond_with(ResponseTemplate::new(200).set_body_json(agent_mission_body(n, None)))
            .mount(server)
            .await;
        // The attempt that is removed.
        Mock::given(method("DELETE"))
            .and(path(format!(
                "/api/agent/agent-missions/attempts/{}",
                attempt_id(n)
            )))
            .respond_with(ResponseTemplate::new(204))
            .mount(server)
            .await;
    }

    /// Mount the server the mission runs against.
    async fn mount_server(server: &MockServer, provider: &str) {
        // The custom agent is there: the admin configured it. The
        // desktop only ever reads it.
        mount_custom_agent(server).await;
        mount_project(server).await;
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
        // The agent mission, its attempts and its summary.
        mount_agent_mission(server, 10).await;
    }

    /// The mission runs under its custom agent, and it is left with the
    /// agent's account of what it did.
    #[tokio::test]
    async fn a_mission_runs_under_its_custom_agent_and_records_its_attempt() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(streamed_answer(ANSWER))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(&server, &provider.uri()).await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp).await;

        let run = super::run(&state, &mission(10), Uuid::new_v4(), |_| {})
            .await
            .expect("the mission runs");

        assert_eq!(run.ending, MissionEnding::Completed);
        assert_eq!(
            run.conversation_id.to_string(),
            CONVERSATION,
            "the mission ran in another conversation"
        );
        // The summary the mission is to be left with: the agent's own
        // closing words, prefixed with the custom agent's code. The
        // controller writes it — a mission the user interrupted is
        // dropped, and only the controller knows that.
        assert_eq!(
            run.summary.as_deref(),
            Some(format!("{CRF_ANNOTATOR}: {ANSWER}").as_str()),
            "the mission was left with the wrong account"
        );

        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");

        // The attempt was recorded when the conversation existed, and it
        // is the application's own: the work is the controller's.
        let attempt = requests
            .iter()
            .find(|request| {
                request.method == reqwest::Method::POST && request.url.path().ends_with("/attempts")
            })
            .expect("the attempt was recorded");
        let body = body_of(attempt).expect("the body is json");
        assert_eq!(body["owner"], SYSTEM_OWNER);
        assert_eq!(body["customAgentCode"], CRF_ANNOTATOR);
        assert_eq!(body["conversationId"], CONVERSATION);

        // The custom agent was read, not written: the desktop does not
        // create one, so nothing was posted to the server.
        assert!(
            !requests.iter().any(|request| {
                request.url.path() == "/api/agent/custom-agents"
                    && request.method == reqwest::Method::POST
            }),
            "the desktop wrote a custom agent"
        );

        // The conversation was created with the preamble as its own
        // prompt, and the prompt named the form to annotate.
        let create = requests
            .iter()
            .find(|request| request.url.path() == "/api/agent/conversations")
            .expect("the conversation was created");
        let body = body_of(create).expect("the body is json");
        assert_eq!(body["systemPrompt"], PREAMBLE);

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
            json!([{ "type": "text", "text": PREAMBLE }]),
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
            TOOLS.to_vec(),
            "the model was offered the wrong tools: {body}"
        );
    }

    /// A mission whose custom agent is not there is refused: the desktop
    /// does not create one, and the message says who has to configure it.
    #[tokio::test]
    async fn a_custom_agent_that_is_not_there_is_refused() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(format!("/api/agent/custom-agents/{CRF_ANNOTATOR}")))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "code": "not_found", "message": "no such custom agent"
            })))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = app_state(&server.uri(), &temp).await;

        let error = super::run(&state, &mission(10), Uuid::new_v4(), |_| {})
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
            message.contains("root or admin"),
            "the error does not say who has to configure it: {message}"
        );

        // And nothing was created: the custom agent is the admin's to
        // write.
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        assert!(
            !requests.iter().any(|request| {
                request.url.path() == "/api/agent/custom-agents"
                    && request.method == reqwest::Method::POST
            }),
            "the desktop created a custom agent"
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
        for n in [11, 12] {
            mount_agent_mission(&server, n).await;
        }

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        for n in [10, 11, 12] {
            controller.enqueue(mission(n));
        }
        controller.idle().await;

        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let paths: Vec<&str> = requests.iter().map(|request| request.url.path()).collect();

        // The attempts were recorded in the order the missions were
        // enqueued.
        let attempts: Vec<&str> = requests
            .iter()
            .filter(|request| {
                request.method == reqwest::Method::POST && request.url.path().ends_with("/attempts")
            })
            .map(|request| request.url.path())
            .collect();
        assert_eq!(
            attempts,
            vec![
                "/api/agent/agent-missions/by-mission/00000000-0000-0000-0000-00000000000a/attempts",
                "/api/agent/agent-missions/by-mission/00000000-0000-0000-0000-00000000000b/attempts",
                "/api/agent/agent-missions/by-mission/00000000-0000-0000-0000-00000000000c/attempts",
            ],
            "the missions did not run in order: {paths:?}"
        );

        // And each attempt carries the application's own owner, and the
        // conversation the work happened in.
        let attempt = requests
            .iter()
            .find(|request| {
                request.method == reqwest::Method::POST && request.url.path().ends_with("/attempts")
            })
            .expect("an attempt was recorded");
        let body = body_of(attempt).expect("the body is json");
        assert_eq!(body["owner"], SYSTEM_OWNER);
        assert_eq!(body["conversationId"], CONVERSATION);

        // And each mission was left with the agent's own account of what
        // it did.
        let written = requests
            .iter()
            .find(|request| {
                request.method == reqwest::Method::PATCH && request.url.path().ends_with("/summary")
            })
            .expect("a summary was written");
        let body = body_of(written).expect("the body is json");
        assert_eq!(body["missionSummary"], format!("{CRF_ANNOTATOR}: {ANSWER}"));

        // And only one ran at a time: the next conversation was created
        // only after the mission before it had left its summary.
        let first_summary = paths
            .iter()
            .position(|path| path.ends_with("/summary"))
            .expect("a summary was written");
        let conversations = paths[..first_summary]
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
        mount_agent_mission(&server, 11).await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::with_concurrency(Arc::clone(&state), 2);
        tokio::spawn(controller.clone().run());

        for n in [10, 11] {
            controller.enqueue(mission(n));
        }
        controller.idle().await;

        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let paths: Vec<&str> = requests.iter().map(|request| request.url.path()).collect();

        // Two conversations were created before the first summary was
        // written: the two missions were in flight together.
        let first_summary = paths
            .iter()
            .position(|path| path.ends_with("/summary"))
            .expect("a summary was written");
        let conversations = paths[..first_summary]
            .iter()
            .filter(|path| **path == "/api/agent/conversations")
            .count();
        assert_eq!(
            conversations, 2,
            "the missions did not run at once: {paths:?}"
        );
    }

    /// The list tells each mission's state apart: the one the controller
    /// is working on, the two the agent left an account on, and the one
    /// nothing has happened to.
    #[tokio::test]
    async fn the_list_tells_each_missions_state_apart() {
        let server = MockServer::start().await;
        // The project's agent missions: the second was finished, the
        // third failed, and the fourth has none.
        mount_missions(
            &server,
            vec![
                agent_mission_body(10, None),
                agent_mission_body(11, Some(&format!("{CRF_ANNOTATOR}: {ANSWER}"))),
                agent_mission_body(
                    12,
                    Some(&format!("{CRF_ANNOTATOR} failed: the provider gave up")),
                ),
                agent_mission_body(13, None),
            ],
        )
        .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));
        // The controller has the first mission in its queue.
        controller.enqueue(mission(10));

        let missions = super::list(&state, &controller, "AEGIS-1", AgentMissionKind::Crf)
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

        // And the account the agent left is the mission's own account of
        // what it did: the user reads it without opening the
        // conversation.
        let account = missions
            .iter()
            .find(|m| m.id == mission_id(11))
            .expect("the mission is listed")
            .summary
            .clone();
        assert_eq!(
            account.as_deref(),
            Some(format!("{CRF_ANNOTATOR}: {ANSWER}").as_str())
        );
    }

    /// One mission is put in the controller's queue, read from the server
    /// first: the controller runs the whole mission, not only its id.
    #[tokio::test]
    async fn one_mission_is_put_in_the_queue() {
        let server = MockServer::start().await;
        mount_agent_mission(&server, 10).await;
        mount_custom_agent(&server).await;
        mount_project(&server).await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));

        super::start(&state, &controller, mission_id(10))
            .await
            .expect("the mission is started");

        let queued = controller.queued();
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0].id, mission_id(10));
        assert_eq!(queued[0].project_code, "AEGIS-1");
    }

    /// A mission is not queued when the custom agent it needs is not
    /// there: the user is told at once, and the mission waits.
    #[tokio::test]
    async fn starting_a_mission_refuses_it_when_the_custom_agent_is_not_there() {
        let server = MockServer::start().await;
        mount_agent_mission(&server, 10).await;
        mount_project(&server).await;
        Mock::given(method("GET"))
            .and(path(format!("/api/agent/custom-agents/{CRF_ANNOTATOR}")))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "code": "not_found", "message": "no such custom agent"
            })))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));

        let error = super::start(&state, &controller, mission_id(10))
            .await
            .expect_err("the mission was not started");

        let ApiError::Http { code, .. } = &error else {
            panic!("the error is an http error: {error:?}");
        };
        assert_eq!(code, "agent_mission_custom_agent_missing");
        assert!(
            controller.queued().is_empty(),
            "the mission was queued without a custom agent to run it"
        );
    }

    /// The bulk start puts every mission the agent has not worked on into
    /// the queue, and leaves the ones it has worked on alone.
    #[tokio::test]
    async fn the_bulk_start_leaves_the_worked_on_missions_alone() {
        let server = MockServer::start().await;
        mount_custom_agent(&server).await;
        mount_project(&server).await;
        mount_missions(
            &server,
            vec![
                agent_mission_body(10, None),
                agent_mission_body(11, Some(&format!("{CRF_ANNOTATOR}: {ANSWER}"))),
                agent_mission_body(12, None),
            ],
        )
        .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));

        let started = super::start_unstarted(&state, &controller, "AEGIS-1", AgentMissionKind::Crf)
            .await
            .expect("the missions are started");

        assert_eq!(started, 2, "the worked-on mission was started again");
        let queued: Vec<Uuid> = controller.queued().iter().map(|m| m.id).collect();
        assert_eq!(queued, vec![mission_id(10), mission_id(12)]);
    }

    /// The bulk start refuses the whole run when the custom agent is not
    /// there: twenty missions that cannot work are not queued to fail one
    /// after another.
    #[tokio::test]
    async fn the_bulk_start_refuses_the_run_when_the_custom_agent_is_not_there() {
        let server = MockServer::start().await;
        mount_project(&server).await;
        Mock::given(method("GET"))
            .and(path(format!("/api/agent/custom-agents/{CRF_ANNOTATOR}")))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "code": "not_found", "message": "no such custom agent"
            })))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));

        let error = super::start_unstarted(&state, &controller, "AEGIS-1", AgentMissionKind::Crf)
            .await
            .expect_err("the run was not started");

        let ApiError::Http { code, .. } = &error else {
            panic!("the error is an http error: {error:?}");
        };
        assert_eq!(code, "agent_mission_custom_agent_missing");
        assert!(
            controller.queued().is_empty(),
            "the run was started without a custom agent to run it"
        );
    }

    /// A run that may not be made is refused at the press: a general
    /// user cannot record the application's work.
    #[tokio::test]
    async fn a_run_that_may_not_be_made_is_refused_before_anything_is_queued() {
        let server = MockServer::start().await;
        mount_agent_mission(&server, 10).await;
        mount_custom_agent(&server).await;
        mount_project(&server).await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state_as(&server.uri(), &temp, "bob", "general").await);
        let controller = AgentMissionController::new(Arc::clone(&state));

        let error = super::start(&state, &controller, mission_id(10))
            .await
            .expect_err("the mission was not started");

        let ApiError::Http { code, message, .. } = &error else {
            panic!("the error is an http error: {error:?}");
        };
        assert_eq!(code, "agent_mission_may_not_run");
        assert!(
            message.contains("root or admin"),
            "the error does not say who has to run it: {message}"
        );
        assert!(
            controller.queued().is_empty(),
            "the mission was queued for a user who may not run it"
        );
    }

    /// A run that may not be made is refused at the press: an admin who
    /// does not lead the project cannot write the mission's summary.
    #[tokio::test]
    async fn a_run_that_may_not_be_made_is_refused_when_the_user_does_not_lead() {
        let server = MockServer::start().await;
        mount_agent_mission(&server, 10).await;
        mount_custom_agent(&server).await;
        mount_project(&server).await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state_as(&server.uri(), &temp, "bob", "admin").await);
        let controller = AgentMissionController::new(Arc::clone(&state));

        let error = super::start(&state, &controller, mission_id(10))
            .await
            .expect_err("the mission was not started");

        let ApiError::Http { code, message, .. } = &error else {
            panic!("the error is an http error: {error:?}");
        };
        assert_eq!(code, "agent_mission_may_not_lead");
        assert!(
            message.contains("leader of this project"),
            "the error does not say who has to run it: {message}"
        );
        assert!(
            controller.queued().is_empty(),
            "the mission was queued for a user who may not run it"
        );
    }

    /// Wait until the mission's turn has begun.
    async fn wait_for_turn(controller: &AgentMissionController, id: Uuid) -> Uuid {
        for _ in 0..2000 {
            if let Some(record) = controller.record_of(id) {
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
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission(10));
        let turn_id = wait_for_turn(&controller, mission_id(10)).await;

        // The mission is working, so it is not queued again, and the
        // record keeps the turn the interrupt needs to stop.
        assert!(
            !controller.enqueue(mission(10)),
            "the running mission was queued again"
        );
        let record = controller
            .record_of(mission_id(10))
            .expect("the mission is known");
        assert_eq!(record.turn_id, Some(turn_id), "the turn was lost");
        assert_eq!(record.phase, MissionPhase::Running);

        controller.stop();
        controller.idle().await;
    }

    /// An interrupted mission is dropped: it leaves nothing behind, and
    /// the next mission in the queue starts.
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
        mount_agent_mission(&server, 11).await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission(10));
        controller.enqueue(mission(11));

        // Wait until the first mission's turn has begun, and interrupt it.
        wait_for_turn(&controller, mission_id(10)).await;
        assert!(
            controller.interrupt(mission_id(10)),
            "the running mission was not interrupted"
        );
        controller.idle().await;

        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");

        // The interrupted mission left no summary; the next one ran.
        let summaries: Vec<&str> = requests
            .iter()
            .map(|request| request.url.path())
            .filter(|path| path.ends_with("/summary"))
            .collect();
        assert_eq!(
            summaries,
            vec![format!(
                "/api/agent/agent-missions/{}/summary",
                mission_id(11)
            )],
            "the interrupted mission left an account: {summaries:?}"
        );

        // And its attempt was removed: a dropped mission leaves nothing
        // behind.
        let removed: Vec<&str> = requests
            .iter()
            .map(|request| request.url.path())
            .filter(|path| path.ends_with(&format!("/attempts/{}", attempt_id(10))))
            .collect();
        assert_eq!(
            removed.len(),
            1,
            "the interrupted mission left its attempt: {removed:?}"
        );
        let removed = requests
            .iter()
            .find(|request| {
                request
                    .url
                    .path()
                    .ends_with(&format!("/attempts/{}", attempt_id(10)))
            })
            .expect("the attempt was removed");
        assert_eq!(removed.method, reqwest::Method::DELETE);

        // And the interrupted mission reads as dropped.
        let record = controller
            .record_of(mission_id(10))
            .expect("the mission is known");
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
        mount_agent_mission(&server, 11).await;
        mount_agent_mission(&server, 12).await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        for n in [10, 11, 12] {
            controller.enqueue(mission(n));
        }

        // Wait until the first mission's turn has begun, and stop the
        // run.
        wait_for_turn(&controller, mission_id(10)).await;
        controller.stop();
        controller.idle().await;

        // The queue was emptied, so the second and the third mission
        // never began: they left no summary.
        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let summaries: Vec<&str> = requests
            .iter()
            .map(|request| request.url.path())
            .filter(|path| path.ends_with("/summary"))
            .collect();
        assert!(
            summaries.is_empty(),
            "a mission ran after the run was stopped: {summaries:?}"
        );
        assert!(controller.queued().is_empty());
        assert!(controller.running().is_empty());
    }

    /// A run that is started again removes the attempt the earlier run
    /// left behind: one owner holds one attempt on one agent mission.
    #[tokio::test]
    async fn a_run_that_is_started_again_removes_the_attempt_of_the_earlier_run() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(streamed_answer(ANSWER))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(&server, &provider.uri()).await;
        // The earlier run left an attempt behind.
        Mock::given(method("GET"))
            .and(path(format!(
                "/api/agent/agent-missions/by-mission/{}/attempts",
                mission_id(10)
            )))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "attempts": [attempt_body(10)]
            })))
            .with_priority(1)
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission(10));
        controller.idle().await;

        let requests = server
            .received_requests()
            .await
            .expect("the requests are recorded");
        let removed = requests
            .iter()
            .find(|request| {
                request.method == reqwest::Method::DELETE
                    && request
                        .url
                        .path()
                        .ends_with(&format!("/attempts/{}", attempt_id(10)))
            })
            .expect("the earlier attempt was removed");
        assert_eq!(removed.method, reqwest::Method::DELETE);
    }

    /// A turn that produced no words still leaves an account.
    #[test]
    fn a_mission_with_no_words_still_leaves_an_account() {
        let content = summary(CRF_ANNOTATOR, "   ");

        assert!(content.starts_with(CRF_ANNOTATOR));
        assert!(!content.trim().is_empty());
    }

    /// A failed mission's account says the custom agent failed, and it is
    /// told from a finished mission's account by its wording.
    #[test]
    fn a_failed_missions_account_says_the_custom_agent_failed() {
        let content = failure_summary(CRF_ANNOTATOR, "the provider gave up");

        assert!(content.starts_with(&format!("{CRF_ANNOTATOR} failed: ")));
        assert_ne!(
            content.split(':').next(),
            summary(CRF_ANNOTATOR, "I annotated the form.")
                .split(':')
                .next(),
            "a failed mission's account is told from a finished one's"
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
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission(10));

        let mut conversation = None;
        for _ in 0..2000 {
            if let Some(record) = controller.record_of(mission_id(10)) {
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
        let record = controller
            .record_of(mission_id(10))
            .expect("the mission is known");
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
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));

        let error = super::list(
            &state,
            &controller,
            "AEGIS-1",
            AgentMissionKind::SdtmProgramming,
        )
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

    /// The assignment is refused by the controller, like any other kind
    /// it has no agent for.
    ///
    /// The assignment is a conversation a leader is having, not work in
    /// the controller's queue. The controller is not where it runs, and
    /// the refusal is what keeps it out.
    #[tokio::test]
    async fn the_assignment_is_refused_by_the_controller() {
        let server = MockServer::start().await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));

        let error = super::list(&state, &controller, "AEGIS-1", AgentMissionKind::Assignment)
            .await
            .expect_err("the assignment was not refused");

        let ApiError::Http { code, .. } = &error else {
            panic!("the error is an http error: {error:?}");
        };
        assert_eq!(code, "agent_mission_no_agent");
    }

    /// A mission that could not be run at all is told why: the custom
    /// agent is not there, and a root or admin user has to configure it.
    #[tokio::test]
    async fn a_mission_that_could_not_be_run_is_told_why() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(format!("/api/agent/custom-agents/{CRF_ANNOTATOR}")))
            .respond_with(ResponseTemplate::new(404).set_body_json(json!({
                "code": "not_found", "message": "no such custom agent"
            })))
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission(10));
        controller.idle().await;

        let record = controller
            .record_of(mission_id(10))
            .expect("the mission is known");
        assert_eq!(record.phase, MissionPhase::Failed);
        let failure = record.failure.expect("the failure was not told");
        assert!(
            failure.contains(CRF_ANNOTATOR),
            "the failure does not name the custom agent: {failure}"
        );
        assert!(
            failure.contains("root or admin"),
            "the failure does not say who has to configure it: {failure}"
        );
    }

    /// An account the server refused is survived: the mission still counts
    /// as run, and the conversation holds the record of what was done.
    #[tokio::test]
    async fn an_account_the_server_refused_is_survived() {
        let provider = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/messages"))
            .respond_with(streamed_answer(ANSWER))
            .mount(&provider)
            .await;

        let server = MockServer::start().await;
        mount_server(&server, &provider.uri()).await;
        // The account is refused: only a project leader or the owner of
        // an attempt may write one.
        Mock::given(method("PATCH"))
            .and(path(format!(
                "/api/agent/agent-missions/{}/summary",
                mission_id(10)
            )))
            .respond_with(ResponseTemplate::new(403).set_body_json(json!({
                "code": "forbidden", "message": "only a leader may write a summary"
            })))
            .with_priority(1)
            .mount(&server)
            .await;

        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp).await);
        let controller = AgentMissionController::new(Arc::clone(&state));
        tokio::spawn(controller.clone().run());

        controller.enqueue(mission(10));
        controller.idle().await;

        // The work was done, and the mission counts as run even though
        // the account was refused.
        let record = controller
            .record_of(mission_id(10))
            .expect("the mission is known");
        assert_eq!(
            record.phase,
            MissionPhase::Completed,
            "the refused account cost the mission its work"
        );
        assert!(
            record.conversation_id.is_some(),
            "the conversation was lost with the account"
        );
    }
}
