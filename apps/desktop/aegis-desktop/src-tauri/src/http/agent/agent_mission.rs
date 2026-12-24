//! HTTP functions under `/api/agent/agent-missions`.
//!
//! An agent mission is the work the agent is set to do inside a project:
//! it is named by its project, its kind and its code, and it carries the
//! summary the agent wrote about it.
//!
//! Beside it sits the attempt — the record of work actually done. It
//! names the owner who did the work, the custom agent it ran under, and
//! the conversation it happened in. It comes into existence when the work
//! starts, so an agent mission with no attempt is one nobody has begun.
//!
//! The kind travels two ways, and deliberately so. The desktop's own
//! reads carry it typed: the controller maps a kind to the custom agent
//! that runs it, and the desktop holds only the kinds it can run, so a
//! kind it does not hold is refused before it is sent. The create and
//! batch bodies carry it as the server's plain string, because the
//! desktop needs no type there — the server's own validation is what
//! refuses a malformed one.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::http::client::HttpClient;
use crate::http::dto::ApiError;
use crate::http::path::percent_encode_segment;

/// The kind of work an agent mission covers.
///
/// The kinds are finer than the mission crate's kinds: writing a
/// specification and writing the programs that follow it are different
/// work, and the agent is set to one of them at a time. There is no
/// plain "sdtm" and no plain "adam".
///
/// The assignment is the one kind that is not a family of work: it is the
/// work of changing who is on a mission, and its mission code names the
/// missions whose assignees are to be changed — free text, naming a group
/// rather than one piece of work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentMissionKind {
    Crf,
    SdtmSpec,
    SdtmProgramming,
    AdamSpec,
    AdamProgramming,
    Tfl,
    Assignment,
}

impl AgentMissionKind {
    /// The kind as it is written on the wire.
    ///
    /// The kind travels in a path segment and in a query parameter, so it
    /// needs a spelling of its own. The server's spelling is the one here.
    pub const fn as_str(self) -> &'static str {
        match self {
            AgentMissionKind::Crf => "crf",
            AgentMissionKind::SdtmSpec => "sdtm_spec",
            AgentMissionKind::SdtmProgramming => "sdtm_programming",
            AgentMissionKind::AdamSpec => "adam_spec",
            AgentMissionKind::AdamProgramming => "adam_programming",
            AgentMissionKind::Tfl => "tfl",
            AgentMissionKind::Assignment => "assignment",
        }
    }
}

/// One agent mission, as the server holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMissionViewResponse {
    pub id: Uuid,
    pub project_code: String,
    pub mission_kind: AgentMissionKind,
    pub mission_code: String,
    /// The agent's own account of what it did on the work. Absent while
    /// the work is still to be done.
    pub mission_summary: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Every agent mission of a project.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMissionListResponse {
    pub agent_missions: Vec<AgentMissionViewResponse>,
}

/// One attempt at an agent mission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMissionAttemptViewResponse {
    pub id: Uuid,
    /// The work being attempted.
    pub agent_mission_id: Uuid,
    /// Who owns the attempt: a user's code, or the reserved `system`
    /// word for the work the application does on its own.
    pub owner: String,
    /// The custom agent the work ran under.
    pub custom_agent_code: String,
    /// The conversation the work happened in.
    pub conversation_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Every attempt made on one agent mission.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMissionAttemptListResponse {
    pub attempts: Vec<AgentMissionAttemptViewResponse>,
}

/// Record an attempt: the work that has been started on an agent mission.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAgentMissionAttemptRequest {
    /// Who owns the attempt: a user's code, or the reserved `system`
    /// word for the work the application does on its own.
    pub owner: String,
    /// The custom agent the work runs under.
    pub custom_agent_code: String,
    /// The conversation the work happens in.
    pub conversation_id: Uuid,
}

/// Write the agent's account of what it did onto the agent mission.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAgentMissionSummaryRequest {
    pub mission_summary: String,
}

/// Add an agent mission: the work the agent is set to do.
///
/// The kind is captured as a string at the wire, as the server captures
/// it, so that a malformed value is the server's validation failure
/// rather than a deserializer error.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAgentMissionRequest {
    pub project_code: String,
    pub mission_kind: String,
    pub mission_code: String,
}

/// A batch of agent missions.
///
/// Every agent mission in the batch shares one project and one kind, and
/// differs only in its mission code. The batch lands whole or not at
/// all: it is either all there or none of it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchCreateAgentMissionsRequest {
    pub project_code: String,
    pub mission_kind: String,
    pub mission_codes: Vec<String>,
}

/// The agent missions of a project, optionally of one kind.
pub async fn list_by_project(
    c: &HttpClient,
    project_code: &str,
    kind: Option<AgentMissionKind>,
) -> Result<Vec<AgentMissionViewResponse>, ApiError> {
    let mut url = format!(
        "/api/agent/agent-missions/by-project/{}",
        percent_encode_segment(project_code)
    );
    if let Some(k) = kind {
        url.push_str("?kind=");
        url.push_str(k.as_str());
    }
    let resp: AgentMissionListResponse = c.request(reqwest::Method::GET, &url, None::<&()>).await?;
    Ok(resp.agent_missions)
}

/// One agent mission, by its identifier.
pub async fn get_by_id(c: &HttpClient, id: Uuid) -> Result<AgentMissionViewResponse, ApiError> {
    c.request(
        reqwest::Method::GET,
        &format!("/api/agent/agent-missions/{id}"),
        None::<&()>,
    )
    .await
}

/// One agent mission, by the three that name it: its project, its kind
/// and its code.
pub async fn get_by_natural_key(
    c: &HttpClient,
    project_code: &str,
    kind: AgentMissionKind,
    mission_code: &str,
) -> Result<AgentMissionViewResponse, ApiError> {
    c.request(
        reqwest::Method::GET,
        &format!(
            "/api/agent/agent-missions/by-natural-key/{}/{}/{}",
            percent_encode_segment(project_code),
            percent_encode_segment(kind.as_str()),
            percent_encode_segment(mission_code)
        ),
        None::<&()>,
    )
    .await
}

/// Record a new agent mission.
pub async fn create(
    c: &HttpClient,
    body: CreateAgentMissionRequest,
) -> Result<AgentMissionViewResponse, ApiError> {
    c.request(
        reqwest::Method::POST,
        "/api/agent/agent-missions",
        Some(&body),
    )
    .await
}

/// Create a batch of agent missions: one project, one kind, and the
/// codes that differ.
pub async fn batch_create(
    c: &HttpClient,
    body: BatchCreateAgentMissionsRequest,
) -> Result<Vec<AgentMissionViewResponse>, ApiError> {
    let resp: AgentMissionListResponse = c
        .request(
            reqwest::Method::POST,
            "/api/agent/agent-missions/batch",
            Some(&body),
        )
        .await?;
    Ok(resp.agent_missions)
}

/// Write the agent's account of what it did onto the agent mission.
pub async fn update_summary(
    c: &HttpClient,
    id: Uuid,
    body: UpdateAgentMissionSummaryRequest,
) -> Result<AgentMissionViewResponse, ApiError> {
    c.request(
        reqwest::Method::PATCH,
        &format!("/api/agent/agent-missions/{id}/summary"),
        Some(&body),
    )
    .await
}

/// Withdraw the work: remove the agent mission and its attempts.
pub async fn delete(c: &HttpClient, id: Uuid) -> Result<(), ApiError> {
    // Use `request_bytes` so we don't try to deserialize an empty 204 body
    // into a typed TResp.
    let _ = c
        .request_bytes(
            reqwest::Method::DELETE,
            &format!("/api/agent/agent-missions/{id}"),
            None::<&()>,
        )
        .await?;
    Ok(())
}

/// Record an attempt: the work that has been started.
pub async fn create_attempt(
    c: &HttpClient,
    agent_mission_id: Uuid,
    body: CreateAgentMissionAttemptRequest,
) -> Result<AgentMissionAttemptViewResponse, ApiError> {
    c.request(
        reqwest::Method::POST,
        &format!("/api/agent/agent-missions/by-mission/{agent_mission_id}/attempts"),
        Some(&body),
    )
    .await
}

/// The attempts made on one agent mission.
pub async fn list_attempts_by_mission(
    c: &HttpClient,
    agent_mission_id: Uuid,
) -> Result<Vec<AgentMissionAttemptViewResponse>, ApiError> {
    let resp: AgentMissionAttemptListResponse = c
        .request(
            reqwest::Method::GET,
            &format!("/api/agent/agent-missions/by-mission/{agent_mission_id}/attempts"),
            None::<&()>,
        )
        .await?;
    Ok(resp.attempts)
}

/// One attempt, by its identifier.
pub async fn get_attempt_by_id(
    c: &HttpClient,
    attempt_id: Uuid,
) -> Result<AgentMissionAttemptViewResponse, ApiError> {
    c.request(
        reqwest::Method::GET,
        &format!("/api/agent/agent-missions/attempts/{attempt_id}"),
        None::<&()>,
    )
    .await
}

/// Remove an attempt: a work that was started and abandoned leaves
/// nothing behind.
pub async fn delete_attempt(c: &HttpClient, attempt_id: Uuid) -> Result<(), ApiError> {
    // Use `request_bytes` so we don't try to deserialize an empty 204 body
    // into a typed TResp.
    let _ = c
        .request_bytes(
            reqwest::Method::DELETE,
            &format!("/api/agent/agent-missions/attempts/{attempt_id}"),
            None::<&()>,
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use std::sync::Arc;
    use wiremock::matchers::{body_json, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::http::client::{HttpClient, MemoryStore, TokenStore};

    /// The ids the server would hand out.
    const MISSION: &str = "11111111-1111-4111-8111-111111111111";
    const ATTEMPT: &str = "22222222-2222-4222-8222-222222222222";
    const CONVERSATION: &str = "33333333-3333-4333-8333-333333333333";

    async fn client(server: &MockServer) -> HttpClient {
        let store = Arc::new(MemoryStore::default());
        let _ = store.set_access_token("AT").await;
        let _ = store.set_refresh_token("RT").await;
        HttpClient::new(server.uri(), store)
    }

    fn mission_id() -> Uuid {
        Uuid::parse_str(MISSION).expect("the mission id is a uuid")
    }

    fn attempt_id() -> Uuid {
        Uuid::parse_str(ATTEMPT).expect("the attempt id is a uuid")
    }

    fn conversation_id() -> Uuid {
        Uuid::parse_str(CONVERSATION).expect("the conversation id is a uuid")
    }

    /// The agent mission, as the server sends it back.
    fn mission_body() -> serde_json::Value {
        serde_json::json!({
            "id": MISSION,
            "projectCode": "AK001-002",
            "missionKind": "crf",
            "missionCode": "DEMOG",
            "missionSummary": null,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-02T00:00:00Z"
        })
    }

    /// The attempt, as the server sends it back.
    fn attempt_body() -> serde_json::Value {
        serde_json::json!({
            "id": ATTEMPT,
            "agentMissionId": MISSION,
            "owner": "system",
            "customAgentCode": "crf-annotator",
            "conversationId": CONVERSATION,
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-02T00:00:00Z"
        })
    }

    #[test]
    fn the_kinds_spell_themselves_the_way_the_server_spells_them() {
        for kind in [
            AgentMissionKind::Crf,
            AgentMissionKind::SdtmSpec,
            AgentMissionKind::SdtmProgramming,
            AgentMissionKind::AdamSpec,
            AgentMissionKind::AdamProgramming,
            AgentMissionKind::Tfl,
            AgentMissionKind::Assignment,
        ] {
            let wire = serde_json::to_string(&kind).expect("the kind is json");
            assert_eq!(
                wire,
                format!("\"{}\"", kind.as_str()),
                "the spelling and the wire agree"
            );
        }
    }

    /// A project may hold an assignment, and the desktop reads it.
    ///
    /// The desktop keeps its own copy of the kind, and a copy that does
    /// not know the assignment refuses the whole project's list — not
    /// only the assignment itself.
    #[tokio::test]
    async fn a_mission_of_the_assignment_kind_is_read_rather_than_refused() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/agent-missions/by-project/AK001-002"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "agentMissions": [{
                    "id": MISSION,
                    "projectCode": "AK001-002",
                    "missionKind": "assignment",
                    "missionCode": "crf",
                    "missionSummary": null,
                    "createdAt": "2026-01-01T00:00:00Z",
                    "updatedAt": "2026-01-02T00:00:00Z"
                }]
            })))
            .mount(&server)
            .await;

        let missions = list_by_project(&client(&server).await, "AK001-002", None)
            .await
            .expect("the assignment is read");

        assert_eq!(missions.len(), 1);
        assert_eq!(missions[0].mission_kind, AgentMissionKind::Assignment);
        assert_eq!(missions[0].mission_code, "crf");
    }

    #[tokio::test]
    async fn list_by_project_reads_the_missions_of_a_project() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/agent-missions/by-project/AK001-002"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "agentMissions": [mission_body()]
            })))
            .mount(&server)
            .await;

        let missions = list_by_project(&client(&server).await, "AK001-002", None)
            .await
            .unwrap();

        assert_eq!(missions.len(), 1);
        let mission = &missions[0];
        assert_eq!(mission.id, mission_id());
        assert_eq!(mission.project_code, "AK001-002");
        assert_eq!(mission.mission_kind, AgentMissionKind::Crf);
        assert_eq!(mission.mission_code, "DEMOG");
        assert_eq!(mission.mission_summary, None);
        assert_eq!(
            mission.created_at,
            Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
        );
    }

    #[tokio::test]
    async fn list_by_project_narrows_the_list_to_one_kind() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/agent-missions/by-project/AK001-002"))
            .and(query_param("kind", "sdtm_spec"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "agentMissions": []
            })))
            .mount(&server)
            .await;

        let missions = list_by_project(
            &client(&server).await,
            "AK001-002",
            Some(AgentMissionKind::SdtmSpec),
        )
        .await
        .unwrap();

        assert!(missions.is_empty());
    }

    #[tokio::test]
    async fn a_project_code_travels_as_one_path_segment() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/agent-missions/by-project/AK001%2F002"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "agentMissions": []
            })))
            .mount(&server)
            .await;

        list_by_project(&client(&server).await, "AK001/002", None)
            .await
            .expect("the code travels as one path segment");
    }

    #[tokio::test]
    async fn get_by_id_reads_the_mission_named_by_its_identifier() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(format!("/api/agent/agent-missions/{MISSION}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(mission_body()))
            .mount(&server)
            .await;

        let mission = get_by_id(&client(&server).await, mission_id())
            .await
            .unwrap();

        assert_eq!(mission.mission_code, "DEMOG");
    }

    #[tokio::test]
    async fn get_by_natural_key_reads_the_mission_named_by_its_three_names() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(
                "/api/agent/agent-missions/by-natural-key/AK001-002/crf/DEMOG",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(mission_body()))
            .mount(&server)
            .await;

        let mission = get_by_natural_key(
            &client(&server).await,
            "AK001-002",
            AgentMissionKind::Crf,
            "DEMOG",
        )
        .await
        .unwrap();

        assert_eq!(mission.mission_code, "DEMOG");
    }

    #[tokio::test]
    async fn create_sends_the_project_the_kind_and_the_code() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/agent/agent-missions"))
            .and(body_json(serde_json::json!({
                "projectCode": "AK001-002",
                "missionKind": "crf",
                "missionCode": "DEMOG"
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(mission_body()))
            .mount(&server)
            .await;

        let mission = create(
            &client(&server).await,
            CreateAgentMissionRequest {
                project_code: "AK001-002".to_owned(),
                mission_kind: "crf".to_owned(),
                mission_code: "DEMOG".to_owned(),
            },
        )
        .await
        .unwrap();

        assert_eq!(mission.mission_code, "DEMOG");
    }

    #[tokio::test]
    async fn batch_create_sends_the_codes_and_answers_with_the_missions() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/agent/agent-missions/batch"))
            .and(body_json(serde_json::json!({
                "projectCode": "AK001-002",
                "missionKind": "crf",
                "missionCodes": ["DEMOG", "AE"]
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(serde_json::json!({
                "agentMissions": [mission_body()]
            })))
            .mount(&server)
            .await;

        let missions = batch_create(
            &client(&server).await,
            BatchCreateAgentMissionsRequest {
                project_code: "AK001-002".to_owned(),
                mission_kind: "crf".to_owned(),
                mission_codes: vec!["DEMOG".to_owned(), "AE".to_owned()],
            },
        )
        .await
        .unwrap();

        assert_eq!(missions.len(), 1);
        assert_eq!(missions[0].mission_code, "DEMOG");
    }

    #[tokio::test]
    async fn update_summary_sends_the_account_of_what_the_agent_did() {
        let server = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path(format!("/api/agent/agent-missions/{MISSION}/summary")))
            .and(body_json(serde_json::json!({
                "missionSummary": "crf-annotator: I annotated the form."
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(mission_body()))
            .mount(&server)
            .await;

        update_summary(
            &client(&server).await,
            mission_id(),
            UpdateAgentMissionSummaryRequest {
                mission_summary: "crf-annotator: I annotated the form.".to_owned(),
            },
        )
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn delete_removes_the_mission_named_by_its_identifier() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path(format!("/api/agent/agent-missions/{MISSION}")))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;

        delete(&client(&server).await, mission_id())
            .await
            .expect("the mission is removed");
    }

    #[tokio::test]
    async fn create_attempt_sends_the_owner_the_custom_agent_and_the_conversation() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path(format!(
                "/api/agent/agent-missions/by-mission/{MISSION}/attempts"
            )))
            .and(body_json(serde_json::json!({
                "owner": "system",
                "customAgentCode": "crf-annotator",
                "conversationId": CONVERSATION
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(attempt_body()))
            .mount(&server)
            .await;

        let attempt = create_attempt(
            &client(&server).await,
            mission_id(),
            CreateAgentMissionAttemptRequest {
                owner: "system".to_owned(),
                custom_agent_code: "crf-annotator".to_owned(),
                conversation_id: conversation_id(),
            },
        )
        .await
        .unwrap();

        assert_eq!(attempt.id, attempt_id());
        assert_eq!(attempt.agent_mission_id, mission_id());
        assert_eq!(attempt.owner, "system");
        assert_eq!(attempt.custom_agent_code, "crf-annotator");
        assert_eq!(attempt.conversation_id, conversation_id());
    }

    #[tokio::test]
    async fn list_attempts_by_mission_answers_with_the_attempts() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(format!(
                "/api/agent/agent-missions/by-mission/{MISSION}/attempts"
            )))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "attempts": [attempt_body()]
            })))
            .mount(&server)
            .await;

        let attempts = list_attempts_by_mission(&client(&server).await, mission_id())
            .await
            .unwrap();

        assert_eq!(attempts.len(), 1);
        assert_eq!(attempts[0].conversation_id, conversation_id());
    }

    #[tokio::test]
    async fn get_attempt_by_id_reads_the_attempt_named_by_its_identifier() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path(format!(
                "/api/agent/agent-missions/attempts/{ATTEMPT}"
            )))
            .respond_with(ResponseTemplate::new(200).set_body_json(attempt_body()))
            .mount(&server)
            .await;

        let attempt = get_attempt_by_id(&client(&server).await, attempt_id())
            .await
            .unwrap();

        assert_eq!(attempt.owner, "system");
    }

    #[tokio::test]
    async fn delete_attempt_removes_the_attempt_named_by_its_identifier() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path(format!(
                "/api/agent/agent-missions/attempts/{ATTEMPT}"
            )))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;

        delete_attempt(&client(&server).await, attempt_id())
            .await
            .expect("the attempt is removed");
    }
}
