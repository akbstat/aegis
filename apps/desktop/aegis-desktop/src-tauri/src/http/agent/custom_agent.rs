//! HTTP functions under `/api/agent/custom-agents`.
//!
//! A custom agent is a named, reusable configuration of the agent: its
//! code, its description, its preamble, and the names of the tools it may
//! call. The code is the only thing that names it and it does not change,
//! so it is the path segment every read and every write is addressed by.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::http::client::HttpClient;
use crate::http::dto::ApiError;
use crate::http::path::percent_encode_segment;

/// One custom agent, as the server holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomAgentViewResponse {
    /// The code that names the custom agent.
    pub code: String,
    /// What the custom agent is for.
    pub description: String,
    /// The instructions the custom agent carries.
    pub preamble: String,
    /// The names of the tools it may call. Names, and nothing more: the
    /// server checks none of them against the register.
    pub tools: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Every custom agent the application holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomAgentListResponse {
    pub custom_agents: Vec<CustomAgentViewResponse>,
}

/// The fields a create may set.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCustomAgentRequest {
    /// The code that names the custom agent. It is written once and does
    /// not change afterwards.
    pub code: String,
    pub description: String,
    pub preamble: String,
    /// The names of the tools the custom agent may call. An empty list is
    /// a custom agent that names no tools, and that is a thing worth
    /// recording.
    pub tools: Vec<String>,
}

/// The fields an update may change.
///
/// The code is not among them: it is the custom agent's only identity and
/// it does not change (ADR 0014). Every field is optional and one that is
/// absent leaves the stored value alone. The tool names are optional as a
/// whole — absent leaves them alone, and an empty list names no tools.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCustomAgentRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preamble: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<String>>,
}

/// Every custom agent the application holds.
pub async fn list(c: &HttpClient) -> Result<Vec<CustomAgentViewResponse>, ApiError> {
    let resp: CustomAgentListResponse = c
        .request(
            reqwest::Method::GET,
            "/api/agent/custom-agents",
            None::<&()>,
        )
        .await?;
    Ok(resp.custom_agents)
}

/// One custom agent, named by its code.
pub async fn get_by_code(c: &HttpClient, code: &str) -> Result<CustomAgentViewResponse, ApiError> {
    c.request(
        reqwest::Method::GET,
        &format!("/api/agent/custom-agents/{}", percent_encode_segment(code)),
        None::<&()>,
    )
    .await
}

/// Record a new custom agent.
pub async fn create(
    c: &HttpClient,
    body: CreateCustomAgentRequest,
) -> Result<CustomAgentViewResponse, ApiError> {
    c.request(
        reqwest::Method::POST,
        "/api/agent/custom-agents",
        Some(&body),
    )
    .await
}

/// Change a custom agent. The code is not among the fields it may
/// change.
pub async fn update(
    c: &HttpClient,
    code: &str,
    body: UpdateCustomAgentRequest,
) -> Result<CustomAgentViewResponse, ApiError> {
    c.request(
        reqwest::Method::PATCH,
        &format!("/api/agent/custom-agents/{}", percent_encode_segment(code)),
        Some(&body),
    )
    .await
}

/// Remove a custom agent.
pub async fn delete(c: &HttpClient, code: &str) -> Result<(), ApiError> {
    // Use `request_bytes` so we don't try to deserialize an empty 204 body
    // into a typed TResp.
    let _ = c
        .request_bytes(
            reqwest::Method::DELETE,
            &format!("/api/agent/custom-agents/{}", percent_encode_segment(code)),
            None::<&()>,
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use std::sync::Arc;
    use wiremock::matchers::{body_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::http::client::{HttpClient, MemoryStore, TokenStore};

    async fn client(server: &MockServer) -> HttpClient {
        let store = Arc::new(MemoryStore::default());
        let _ = store.set_access_token("AT").await;
        let _ = store.set_refresh_token("RT").await;
        HttpClient::new(server.uri(), store)
    }

    /// The custom agent the server would send.
    fn body() -> serde_json::Value {
        serde_json::json!({
            "code": "crf-builder",
            "description": "builds crf forms",
            "preamble": "You build CRF forms.",
            "tools": ["create_crf_annotation"],
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-02T00:00:00Z"
        })
    }

    #[tokio::test]
    async fn list_returns_the_custom_agents_the_server_sent() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/custom-agents"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "customAgents": [body()]
            })))
            .mount(&server)
            .await;

        let agents = list(&client(&server).await).await.unwrap();

        assert_eq!(agents.len(), 1);
        let agent = &agents[0];
        assert_eq!(agent.code, "crf-builder");
        assert_eq!(agent.description, "builds crf forms");
        assert_eq!(agent.preamble, "You build CRF forms.");
        assert_eq!(agent.tools, vec!["create_crf_annotation".to_owned()]);
        assert_eq!(
            agent.created_at,
            Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
        );
        assert_eq!(
            agent.updated_at,
            Utc.with_ymd_and_hms(2026, 1, 2, 0, 0, 0).unwrap()
        );
    }

    #[tokio::test]
    async fn get_by_code_reads_the_custom_agent_named_by_its_code() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/custom-agents/crf-builder"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body()))
            .mount(&server)
            .await;

        let agent = get_by_code(&client(&server).await, "crf-builder")
            .await
            .unwrap();

        assert_eq!(agent.code, "crf-builder");
    }

    #[tokio::test]
    async fn a_code_with_a_space_in_it_is_escaped_into_the_path() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/custom-agents/crf%20builder"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body()))
            .mount(&server)
            .await;

        get_by_code(&client(&server).await, "crf builder")
            .await
            .expect("the code travels as one path segment");

        server
            .received_requests()
            .await
            .expect("the request is recorded")
            .iter()
            .for_each(|request| {
                assert_eq!(request.url.path(), "/api/agent/custom-agents/crf%20builder");
            });
    }

    #[tokio::test]
    async fn create_sends_the_code_the_description_the_preamble_and_the_tools() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/agent/custom-agents"))
            .and(body_json(serde_json::json!({
                "code": "crf-builder",
                "description": "builds crf forms",
                "preamble": "You build CRF forms.",
                "tools": ["create_crf_annotation"]
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(body()))
            .mount(&server)
            .await;

        let agent = create(
            &client(&server).await,
            CreateCustomAgentRequest {
                code: "crf-builder".to_owned(),
                description: "builds crf forms".to_owned(),
                preamble: "You build CRF forms.".to_owned(),
                tools: vec!["create_crf_annotation".to_owned()],
            },
        )
        .await
        .unwrap();

        assert_eq!(agent.code, "crf-builder");
    }

    #[tokio::test]
    async fn update_sends_only_the_fields_that_may_change() {
        let server = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/agent/custom-agents/crf-builder"))
            .and(body_json(serde_json::json!({
                "description": "builds crf forms"
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(body()))
            .mount(&server)
            .await;

        update(
            &client(&server).await,
            "crf-builder",
            UpdateCustomAgentRequest {
                description: Some("builds crf forms".to_owned()),
                preamble: None,
                tools: None,
            },
        )
        .await
        .unwrap();

        server
            .received_requests()
            .await
            .expect("the request is recorded")
            .iter()
            .for_each(|request| {
                let sent: serde_json::Value =
                    serde_json::from_slice(&request.body).expect("the body is json");
                assert!(sent.get("code").is_none(), "the code was sent: {sent}");
                assert!(
                    sent.get("preamble").is_none(),
                    "the preamble was sent: {sent}"
                );
                assert!(sent.get("tools").is_none(), "the tools were sent: {sent}");
            });
    }

    #[tokio::test]
    async fn an_update_that_names_no_tools_sends_an_empty_list() {
        let server = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/agent/custom-agents/crf-builder"))
            .and(body_json(serde_json::json!({ "tools": [] })))
            .respond_with(ResponseTemplate::new(200).set_body_json(body()))
            .mount(&server)
            .await;

        update(
            &client(&server).await,
            "crf-builder",
            UpdateCustomAgentRequest {
                description: None,
                preamble: None,
                tools: Some(Vec::new()),
            },
        )
        .await
        .unwrap();

        server
            .received_requests()
            .await
            .expect("the request is recorded")
            .iter()
            .for_each(|request| {
                let sent: serde_json::Value =
                    serde_json::from_slice(&request.body).expect("the body is json");
                assert_eq!(sent["tools"], serde_json::json!([]));
            });
    }

    #[tokio::test]
    async fn delete_removes_the_custom_agent_named_by_its_code() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/agent/custom-agents/crf-builder"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;

        delete(&client(&server).await, "crf-builder")
            .await
            .expect("the custom agent is removed");
    }
}
