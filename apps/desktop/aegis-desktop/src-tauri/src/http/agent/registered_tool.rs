//! HTTP functions under `/api/agent/registered-tools`.
//!
//! A registered tool is a record of a tool one client app registered: the
//! code the model calls it by, the description the model reads, and the
//! client app that owns it. The code is the only thing that names it and
//! it does not change, so it is the path segment every read and every
//! write is addressed by.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::http::client::HttpClient;
use crate::http::dto::ApiError;
use crate::http::path::percent_encode_segment;

/// One registered tool, as the server holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredToolViewResponse {
    /// The code the model calls the tool by.
    pub code: String,
    /// The description the model reads to decide whether to call it.
    pub description: String,
    /// The client app that owns the tool.
    pub client: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Every registered tool the application holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredToolListResponse {
    pub registered_tools: Vec<RegisteredToolViewResponse>,
}

/// The fields a create may set.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRegisteredToolRequest {
    /// The code the model calls the tool by. It is written once and does
    /// not change afterwards.
    pub code: String,
    pub description: String,
    /// The client app that owns the tool.
    pub client: String,
}

/// The fields an update may change.
///
/// The code is not among them: it is the tool's only identity and it does
/// not change. Every field is optional and one that is absent leaves the
/// stored value alone — so a change that carries only a description
/// leaves the client app alone too.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRegisteredToolRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
}

/// Every registered tool the application holds.
pub async fn list(c: &HttpClient) -> Result<Vec<RegisteredToolViewResponse>, ApiError> {
    let resp: RegisteredToolListResponse = c
        .request(
            reqwest::Method::GET,
            "/api/agent/registered-tools",
            None::<&()>,
        )
        .await?;
    Ok(resp.registered_tools)
}

/// One registered tool, named by its code.
pub async fn get_by_code(
    c: &HttpClient,
    code: &str,
) -> Result<RegisteredToolViewResponse, ApiError> {
    c.request(
        reqwest::Method::GET,
        &format!(
            "/api/agent/registered-tools/{}",
            percent_encode_segment(code)
        ),
        None::<&()>,
    )
    .await
}

/// Record a new registered tool.
pub async fn create(
    c: &HttpClient,
    body: CreateRegisteredToolRequest,
) -> Result<RegisteredToolViewResponse, ApiError> {
    c.request(
        reqwest::Method::POST,
        "/api/agent/registered-tools",
        Some(&body),
    )
    .await
}

/// Change a registered tool. The code is not among the fields it may
/// change.
pub async fn update(
    c: &HttpClient,
    code: &str,
    body: UpdateRegisteredToolRequest,
) -> Result<RegisteredToolViewResponse, ApiError> {
    c.request(
        reqwest::Method::PATCH,
        &format!(
            "/api/agent/registered-tools/{}",
            percent_encode_segment(code)
        ),
        Some(&body),
    )
    .await
}

/// Remove a registered tool.
pub async fn delete(c: &HttpClient, code: &str) -> Result<(), ApiError> {
    // Use `request_bytes` so we don't try to deserialize an empty 204 body
    // into a typed TResp.
    let _ = c
        .request_bytes(
            reqwest::Method::DELETE,
            &format!(
                "/api/agent/registered-tools/{}",
                percent_encode_segment(code)
            ),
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

    /// The registered tool the server would send.
    fn body() -> serde_json::Value {
        serde_json::json!({
            "code": "list_projects",
            "description": "List the projects in the workspace.",
            "client": "aegis-desktop",
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-02T00:00:00Z"
        })
    }

    #[tokio::test]
    async fn list_returns_the_registered_tools_the_server_sent() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/registered-tools"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "registeredTools": [body()]
            })))
            .mount(&server)
            .await;

        let tools = list(&client(&server).await).await.unwrap();

        assert_eq!(tools.len(), 1);
        let tool = &tools[0];
        assert_eq!(tool.code, "list_projects");
        assert_eq!(tool.description, "List the projects in the workspace.");
        assert_eq!(tool.client, "aegis-desktop");
        assert_eq!(
            tool.created_at,
            Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
        );
        assert_eq!(
            tool.updated_at,
            Utc.with_ymd_and_hms(2026, 1, 2, 0, 0, 0).unwrap()
        );
    }

    #[tokio::test]
    async fn get_by_code_reads_the_registered_tool_named_by_its_code() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/agent/registered-tools/list_projects"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body()))
            .mount(&server)
            .await;

        let tool = get_by_code(&client(&server).await, "list_projects")
            .await
            .unwrap();

        assert_eq!(tool.code, "list_projects");
    }

    #[tokio::test]
    async fn create_sends_the_code_the_description_and_the_client_app() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/agent/registered-tools"))
            .and(body_json(serde_json::json!({
                "code": "list_projects",
                "description": "List the projects in the workspace.",
                "client": "aegis-desktop"
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(body()))
            .mount(&server)
            .await;

        let tool = create(
            &client(&server).await,
            CreateRegisteredToolRequest {
                code: "list_projects".to_owned(),
                description: "List the projects in the workspace.".to_owned(),
                client: "aegis-desktop".to_owned(),
            },
        )
        .await
        .unwrap();

        assert_eq!(tool.code, "list_projects");
    }

    #[tokio::test]
    async fn a_change_that_carries_only_a_description_leaves_the_client_app_alone() {
        let server = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/agent/registered-tools/list_projects"))
            .and(body_json(serde_json::json!({
                "description": "List the projects in the workspace."
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(body()))
            .mount(&server)
            .await;

        update(
            &client(&server).await,
            "list_projects",
            UpdateRegisteredToolRequest {
                description: Some("List the projects in the workspace.".to_owned()),
                client: None,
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
                assert!(
                    sent.get("client").is_none(),
                    "the client app was sent: {sent}"
                );
                assert!(sent.get("code").is_none(), "the code was sent: {sent}");
            });
    }

    #[tokio::test]
    async fn delete_removes_the_registered_tool_named_by_its_code() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/agent/registered-tools/list_projects"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;

        delete(&client(&server).await, "list_projects")
            .await
            .expect("the registered tool is removed");
    }
}
