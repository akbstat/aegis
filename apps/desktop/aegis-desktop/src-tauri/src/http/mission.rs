//! Mission + assignee CRUD. Wire DTOs mirror the server's
//! `apps/server/aegis-server/src/transport/http/dto.rs` lines 1872–2028.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::client::HttpClient;
use super::dto::ApiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissionKind {
    Crf,
    Sdtm,
    Adam,
    Tfl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissionRole {
    Dev,
    Qc,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssigneeDataArg {
    pub user_code: String,
    pub role: MissionRole,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssigneeViewResponse {
    pub id: i64,
    pub user_code: String,
    pub role: MissionRole,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionViewResponse {
    pub id: i64,
    pub project_code: String,
    pub mission_kind: MissionKind,
    pub mission_code: String,
    pub assignees: Vec<AssigneeViewResponse>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionListResponse {
    pub missions: Vec<MissionViewResponse>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMissionRequest {
    pub project_code: String,
    pub mission_kind: MissionKind,
    pub mission_code: String,
    pub assignees: Vec<AssigneeDataArg>,
}

/// The body of a batch mission create.
///
/// Every mission in the batch shares one project and one kind, and
/// differs only in its mission code. A batch-created mission carries no
/// assignee.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchCreateMissionsRequest {
    pub project_code: String,
    pub mission_kind: MissionKind,
    pub mission_codes: Vec<String>,
}

// ===========================================================================
// Mission-issue wire DTOs — mirror `apps/server/aegis-server/src/transport/
// http/dto.rs` lines 2112-2249. State is snake_case so the TS client can
// `switch` directly; the rest is camelCase per CLAUDE.md §"Wire DTOs are
// duplicated by hand".
// ===========================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueState {
    Opened,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueCommentViewResponse {
    pub user: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueViewResponse {
    pub id: i64,
    pub mission_id: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_item: Option<String>,
    pub issuer: String,
    pub description: String,
    pub state: IssueState,
    pub comments: Vec<IssueCommentViewResponse>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueListResponse {
    pub issues: Vec<IssueViewResponse>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateIssueRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_item: Option<String>,
    pub description: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchIssueStateRequest {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateIssueDescriptionRequest {
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppendCommentRequest {
    pub content: String,
}

// ===========================================================================
// Mission agent-note wire DTOs — mirror `apps/server/aegis-server/src/
// transport/http/dto.rs` lines 2760-2846. A note's content can be large,
// so the list projection deliberately omits it; the content is fetched on
// its own, one note at a time.
// ===========================================================================

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentNoteSummaryViewResponse {
    pub id: i64,
    pub mission_id: i64,
    /// The id of the conversation the agent worked in.
    pub conversation_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentNoteViewResponse {
    pub id: i64,
    pub mission_id: i64,
    /// The id of the conversation the agent worked in.
    pub conversation_id: Uuid,
    pub content: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentNoteListResponse {
    pub agent_notes: Vec<AgentNoteSummaryViewResponse>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAgentNoteRequest {
    /// The id of the conversation the agent worked in.
    pub conversation_id: Uuid,
    pub content: String,
}

pub async fn list_by_project(
    c: &HttpClient,
    project_code: &str,
    kind: Option<MissionKind>,
) -> Result<Vec<MissionViewResponse>, ApiError> {
    // The server accepts `?kind=crf` etc.; we serialize the typed enum
    // via `serde_json` and pass it as a single query string value.
    let mut url = format!("/api/mission/by-project/{project_code}");
    if let Some(k) = kind {
        let kind_str = serde_json::to_string(&k)
            .map_err(|e| ApiError::Parse {
                message: e.to_string(),
            })?
            .trim_matches('"')
            .to_string();
        url.push_str("?kind=");
        url.push_str(&kind_str);
    }
    let resp: MissionListResponse = c.request(reqwest::Method::GET, &url, None::<&()>).await?;
    Ok(resp.missions)
}

pub async fn add_assignee(
    c: &HttpClient,
    mission_id: i64,
    body: AssigneeDataArg,
) -> Result<AssigneeViewResponse, ApiError> {
    c.request(
        reqwest::Method::POST,
        &format!("/api/mission/{mission_id}/assignee"),
        Some(&body),
    )
    .await
}

pub async fn remove_assignee(
    c: &HttpClient,
    mission_id: i64,
    assignee_id: i64,
) -> Result<(), ApiError> {
    // Use `request_bytes` + `let _ = ...` so an empty 204 body does
    // not get JSON-decoded. Every other DELETE endpoint in this
    // crate follows the same pattern (see `crf::annotation::delete`,
    // `crf::form::delete`, `domain_model::version::delete`, …).
    // Routing through `request::<Value>` would call
    // `serde_json::from_slice::<Value>(b"")` on the empty body and
    // return `decode_failed: EOF while parsing a value at line 1
    // column 0`, even though the server-side delete succeeded.
    let _ = c
        .request_bytes(
            reqwest::Method::DELETE,
            &format!("/api/mission/{mission_id}/assignee/{assignee_id}"),
            None::<&()>,
        )
        .await?;
    Ok(())
}

pub async fn create_mission(
    c: &HttpClient,
    body: CreateMissionRequest,
) -> Result<MissionViewResponse, ApiError> {
    c.request(reqwest::Method::POST, "/api/mission", Some(&body))
        .await
}

/// `GET /api/mission/{id}` — one mission.
pub async fn get_by_id(c: &HttpClient, id: i64) -> Result<MissionViewResponse, ApiError> {
    c.request(
        reqwest::Method::GET,
        &format!("/api/mission/{id}"),
        None::<&()>,
    )
    .await
}

/// `POST /api/mission/batch` — create several missions that share one
/// project and one kind.
///
/// The batch is atomic: either every code lands or none of them does, and
/// a code that is already taken is refused.
pub async fn batch_create_missions(
    c: &HttpClient,
    body: BatchCreateMissionsRequest,
) -> Result<Vec<MissionViewResponse>, ApiError> {
    let resp: MissionListResponse = c
        .request(reqwest::Method::POST, "/api/mission/batch", Some(&body))
        .await?;
    Ok(resp.missions)
}

// ===========================================================================
// Mission-issue HTTP adapters. Server endpoints (mounted at /api/mission):
//   GET    /by-mission/{mission_id}/issues?state=opened|closed
//   POST   /by-mission/{mission_id}/issues
//   PATCH  /issues/{issue_id}/state?state=closed|opened  (empty body)
//   PATCH  /issues/{issue_id}/description
//   POST   /issues/{issue_id}/comments
//
// State-flip uses the `?state=` QUERY parameter (not body) — matches the
// as-built server, which deviates from the 2026-09-20 spec's "body
// {state:closed}" plan. See spec §"URL → Tauri command → server route".
// ===========================================================================

pub async fn list_issues_by_mission(
    c: &HttpClient,
    mission_id: i64,
    state: Option<IssueState>,
) -> Result<Vec<IssueViewResponse>, ApiError> {
    let mut url = format!("/api/mission/by-mission/{mission_id}/issues");
    if let Some(s) = state {
        let state_str = serde_json::to_string(&s)
            .map_err(|e| ApiError::Parse {
                message: e.to_string(),
            })?
            .trim_matches('"')
            .to_string();
        url.push_str("?state=");
        url.push_str(&state_str);
    }
    let resp: IssueListResponse = c.request(reqwest::Method::GET, &url, None::<&()>).await?;
    Ok(resp.issues)
}

pub async fn create_issue(
    c: &HttpClient,
    mission_id: i64,
    body: CreateIssueRequest,
) -> Result<IssueViewResponse, ApiError> {
    c.request(
        reqwest::Method::POST,
        &format!("/api/mission/by-mission/{mission_id}/issues"),
        Some(&body),
    )
    .await
}

pub async fn patch_issue_state(
    c: &HttpClient,
    issue_id: i64,
    target: IssueState,
) -> Result<IssueViewResponse, ApiError> {
    let state_str = serde_json::to_string(&target)
        .map_err(|e| ApiError::Parse {
            message: e.to_string(),
        })?
        .trim_matches('"')
        .to_string();
    let url = format!("/api/mission/issues/{issue_id}/state?state={state_str}");
    // Empty body — matches the server's `PatchIssueStateRequest {}`.
    let body = PatchIssueStateRequest {};
    c.request(reqwest::Method::PATCH, &url, Some(&body)).await
}

pub async fn update_issue_description(
    c: &HttpClient,
    issue_id: i64,
    body: UpdateIssueDescriptionRequest,
) -> Result<IssueViewResponse, ApiError> {
    c.request(
        reqwest::Method::PATCH,
        &format!("/api/mission/issues/{issue_id}/description"),
        Some(&body),
    )
    .await
}

pub async fn append_comment(
    c: &HttpClient,
    issue_id: i64,
    body: AppendCommentRequest,
) -> Result<IssueViewResponse, ApiError> {
    c.request(
        reqwest::Method::POST,
        &format!("/api/mission/issues/{issue_id}/comments"),
        Some(&body),
    )
    .await
}

/// `GET /api/mission/by-mission/{mission_id}/agent-notes` — the notes an
/// agent has left on a mission.
///
/// The list carries the conversation each note names, so a mission's
/// conversation is found by asking once rather than once per note.
pub async fn list_agent_notes_by_mission(
    c: &HttpClient,
    mission_id: i64,
) -> Result<Vec<AgentNoteSummaryViewResponse>, ApiError> {
    let resp: AgentNoteListResponse = c
        .request(
            reqwest::Method::GET,
            &format!("/api/mission/by-mission/{mission_id}/agent-notes"),
            None::<&()>,
        )
        .await?;
    Ok(resp.agent_notes)
}

/// `POST /api/mission/by-mission/{mission_id}/agent-notes` — record an
/// agent's working note on a mission.
pub async fn create_agent_note(
    c: &HttpClient,
    mission_id: i64,
    body: CreateAgentNoteRequest,
) -> Result<AgentNoteViewResponse, ApiError> {
    c.request(
        reqwest::Method::POST,
        &format!("/api/mission/by-mission/{mission_id}/agent-notes"),
        Some(&body),
    )
    .await
}

/// `GET /api/mission/agent-notes/{note_id}` — one note, with its
/// content.
///
/// The list of a mission's notes leaves the content out: a note's text
/// can be large. The content is read on its own, one note at a time.
pub async fn get_agent_note_by_id(
    c: &HttpClient,
    note_id: i64,
) -> Result<AgentNoteViewResponse, ApiError> {
    c.request(
        reqwest::Method::GET,
        &format!("/api/mission/agent-notes/{note_id}"),
        None::<&()>,
    )
    .await
}

#[cfg(test)]
mod tests {
    //! Unit tests for serde shape only. The HTTP adapter round-trips
    //! are covered by the command tests in `commands/mission.rs`.
    //!
    //! The `remove_assignee_204_no_body` test below is the one
    //! exception: it round-trips the HTTP adapter against a wiremock
    //! server returning 204 No Content, because that exact failure
    //! mode (`decode_failed: EOF while parsing a value`) only
    //! manifests in the HTTP layer, not in serde.

    use super::*;
    use crate::http::client::{HttpClient, MemoryStore, TokenStore};
    use serde_json::json;
    use std::sync::Arc;
    use uuid::Uuid;
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn remove_assignee_204_no_body() {
        // The server returns 204 No Content (empty body). The adapter
        // must NOT try to JSON-decode the empty bytes — every other
        // DELETE endpoint in the codebase uses `request_bytes` +
        // `let _ = ...; Ok(())` for exactly this reason. `remove_assignee`
        // was an outlier that used `request::<Value>`, which fails
        // with `decode_failed: EOF while parsing a value at line 1
        // column 0` on an empty body even though the DELETE
        // succeeded server-side.
        let server = MockServer::start().await;
        let store = Arc::new(MemoryStore::default());
        store.set_access_token("AT").await.unwrap();
        let m = Mock::given(method("DELETE"))
            .and(path("/api/mission/7/assignee/100"))
            .and(header("authorization", "Bearer AT"))
            .respond_with(ResponseTemplate::new(204));
        server.register(m).await;
        let c = HttpClient::new(server.uri(), store);

        let result = remove_assignee(&c, 7, 100).await;
        assert!(
            result.is_ok(),
            "remove_assignee must succeed on 204; got {result:?}"
        );
    }

    #[test]
    fn mission_kind_serializes_snake_case() {
        assert_eq!(serde_json::to_string(&MissionKind::Crf).unwrap(), "\"crf\"");
        assert_eq!(
            serde_json::to_string(&MissionKind::Sdtm).unwrap(),
            "\"sdtm\""
        );
        assert_eq!(
            serde_json::to_string(&MissionKind::Adam).unwrap(),
            "\"adam\""
        );
        assert_eq!(serde_json::to_string(&MissionKind::Tfl).unwrap(), "\"tfl\"");
    }

    #[test]
    fn mission_role_serializes_snake_case() {
        assert_eq!(serde_json::to_string(&MissionRole::Dev).unwrap(), "\"dev\"");
        assert_eq!(serde_json::to_string(&MissionRole::Qc).unwrap(), "\"qc\"");
    }

    #[test]
    fn create_mission_request_round_trips() {
        let body = CreateMissionRequest {
            project_code: "p1".into(),
            mission_kind: MissionKind::Crf,
            mission_code: "AE".into(),
            assignees: vec![AssigneeDataArg {
                user_code: "u1".into(),
                role: MissionRole::Dev,
            }],
        };
        let j = serde_json::to_string(&body).unwrap();
        assert!(j.contains("\"projectCode\":\"p1\""));
        assert!(j.contains("\"missionKind\":\"crf\""));
        assert!(j.contains("\"missionCode\":\"AE\""));
        assert!(j.contains("\"userCode\":\"u1\""));
        assert!(j.contains("\"role\":\"dev\""));
        let parsed: CreateMissionRequest = serde_json::from_str(&j).unwrap();
        assert_eq!(parsed, body);
    }

    #[test]
    fn mission_view_response_parses_full_wire_shape() {
        let j = r#"{
            "id": 42,
            "projectCode": "p1",
            "missionKind": "crf",
            "missionCode": "AE",
            "assignees": [
                {
                    "id": 7,
                    "userCode": "u1",
                    "role": "qc",
                    "createdAt": "2026-01-01T00:00:00Z",
                    "updatedAt": "2026-01-01T00:00:00Z"
                }
            ],
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        }"#;
        let m: MissionViewResponse = serde_json::from_str(j).unwrap();
        assert_eq!(m.id, 42);
        assert_eq!(m.mission_kind, MissionKind::Crf);
        assert_eq!(m.assignees.len(), 1);
        assert_eq!(m.assignees[0].role, MissionRole::Qc);
    }

    #[test]
    fn issue_state_serializes_snake_case() {
        assert_eq!(
            serde_json::to_string(&IssueState::Opened).unwrap(),
            "\"opened\""
        );
        assert_eq!(
            serde_json::to_string(&IssueState::Closed).unwrap(),
            "\"closed\""
        );
    }

    #[test]
    fn issue_view_response_parses_full_wire_shape() {
        let j = r#"{
            "id": 7,
            "missionId": 10,
            "targetItem": "AE",
            "issuer": "carol",
            "description": "Missing CRF row in AE form",
            "state": "opened",
            "comments": [
                {
                    "user": "bob",
                    "content": "will fix by EOD",
                    "createdAt": "2026-01-01T00:00:00Z"
                }
            ],
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        }"#;
        let issue: IssueViewResponse = serde_json::from_str(j).unwrap();
        assert_eq!(issue.id, 7);
        assert_eq!(issue.state, IssueState::Opened);
        assert_eq!(issue.target_item.as_deref(), Some("AE"));
        assert_eq!(issue.comments.len(), 1);
        assert_eq!(issue.comments[0].user, "bob");
    }

    /// The conversation the note names.
    const CONVERSATION: &str = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";

    #[tokio::test]
    async fn the_notes_of_a_mission_are_read_from_the_server() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/mission/by-mission/7/agent-notes"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "agentNotes": [{
                    "id": 3,
                    "missionId": 7,
                    "conversationId": CONVERSATION,
                    "createdAt": "2026-01-01T00:00:00Z",
                    "updatedAt": "2026-01-01T00:00:00Z"
                }]
            })))
            .mount(&server)
            .await;
        let c = HttpClient::new(server.uri(), Arc::new(MemoryStore::default()));

        let notes = list_agent_notes_by_mission(&c, 7)
            .await
            .expect("the notes are read");

        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].mission_id, 7);
        assert_eq!(notes[0].conversation_id.to_string(), CONVERSATION);
    }

    #[tokio::test]
    async fn a_note_is_written_with_the_mission_the_conversation_and_the_text() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/mission/by-mission/7/agent-notes"))
            .and(body_json(json!({
                "conversationId": CONVERSATION,
                "content": "crf-annotator: the form is annotated."
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!({
                "id": 3,
                "missionId": 7,
                "conversationId": CONVERSATION,
                "content": "crf-annotator: the form is annotated.",
                "createdAt": "2026-01-01T00:00:00Z",
                "updatedAt": "2026-01-01T00:00:00Z"
            })))
            .mount(&server)
            .await;
        let c = HttpClient::new(server.uri(), Arc::new(MemoryStore::default()));

        let note = create_agent_note(
            &c,
            7,
            CreateAgentNoteRequest {
                conversation_id: Uuid::parse_str(CONVERSATION).unwrap(),
                content: "crf-annotator: the form is annotated.".to_owned(),
            },
        )
        .await
        .expect("the note is written");

        assert_eq!(note.mission_id, 7);
        assert_eq!(note.conversation_id.to_string(), CONVERSATION);
        assert_eq!(note.content, "crf-annotator: the form is annotated.");
    }
}
