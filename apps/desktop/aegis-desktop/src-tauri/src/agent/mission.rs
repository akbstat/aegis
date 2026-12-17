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

use uuid::Uuid;

use agent_runner::AgentEvent;

use crate::http::agent::custom_agent::{self, CreateCustomAgentRequest, CustomAgentViewResponse};
use crate::http::client::HttpClient;
use crate::http::crf::form;
use crate::http::crf::version;
use crate::http::dto::ApiError;
use crate::http::mission::{
    self, AgentNoteViewResponse, CreateAgentNoteRequest, MissionKind, MissionViewResponse,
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
    /// The note the mission was left with, when one was written.
    pub note: Option<AgentNoteViewResponse>,
    /// How the turn ended.
    pub ending: MissionEnding,
}

/// Run a mission: hand it to the custom agent that works on it, and
/// leave the mission with the agent's account of what it did.
///
/// The custom agent's preamble becomes the conversation's own prompt, and
/// the model is offered the tools the custom agent names. When the turn
/// ends, the agent's closing words are written onto the mission as a
/// mission agent note, naming the conversation they came from.
pub async fn run(
    app_state: &SharedAppState,
    mission: &MissionViewResponse,
) -> Result<MissionRun, ApiError> {
    let agent = agent_of(mission.mission_kind).ok_or_else(|| ApiError::Http {
        status: 0,
        code: "agent_mission_no_agent".into(),
        message: "the agent does not work on this kind of mission yet".into(),
    })?;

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
            turn_id: Uuid::new_v4(),
            text: prompt,
            custom_agent: Some(custom_agent.clone()),
        },
        |event| {
            match &event {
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
    let note = write_note(app_state, mission.id, outcome.conversation_id, content).await;

    Ok(MissionRun {
        conversation_id: outcome.conversation_id,
        note,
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
async fn write_note(
    app_state: &SharedAppState,
    mission_id: i64,
    conversation_id: Uuid,
    content: String,
) -> Option<AgentNoteViewResponse> {
    match mission::create_agent_note(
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
        MissionKind::Sdtm | MissionKind::Adam | MissionKind::Tfl => Err(ApiError::Http {
            status: 0,
            code: "agent_mission_no_agent".into(),
            message: "the agent does not work on this kind of mission yet".into(),
        }),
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
    fn note_body() -> Value {
        json!({
            "id": 3,
            "missionId": 10,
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
        let frames = vec![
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
            .respond_with(ResponseTemplate::new(201).set_body_json(note_body()))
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

        let run = super::run(&state, &mission())
            .await
            .expect("the mission runs");

        assert_eq!(run.ending, MissionEnding::Completed);
        assert_eq!(
            run.conversation_id.to_string(),
            CONVERSATION,
            "the mission ran in another conversation"
        );
        assert!(run.note.is_some(), "the mission was left with no note");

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

        // The mission was left with the agent's own account of what it
        // did, naming the conversation it came from.
        let note = requests
            .iter()
            .find(|request| request.url.path().ends_with("/agent-notes"))
            .expect("the note was written");
        let body = body_of(note).expect("the body is json");
        assert_eq!(body["conversationId"], CONVERSATION);
        assert_eq!(body["content"], format!("{CRF_ANNOTATOR}: {ANSWER}"));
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

        let error = super::run(&state, &mission())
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
}
