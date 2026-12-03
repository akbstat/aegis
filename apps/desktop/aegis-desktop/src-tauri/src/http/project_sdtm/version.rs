//! HTTP functions under `/api/sdtm-project/versions`.
//!
//! A *project SDTM version* is one snapshot of a project's SDTM model
//! tree. The project code is the scope key — versions are listed per
//! project, never globally.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::http::client::HttpClient;
use crate::http::dto::ApiError;

/// Wire mirror of the server's `SdtmProjectVersionViewResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSdtmVersionViewResponse {
    pub id: i64,
    pub project_code: String,
    pub version_name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Envelope returned by `GET /api/sdtm-project/versions`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSdtmVersionListResponse {
    pub versions: Vec<ProjectSdtmVersionViewResponse>,
}

/// Body for `POST /api/sdtm-project/versions`.
///
/// The server's `CreateSdtmProjectVersionRequest` carries the project
/// code in the body (not the path), so the desktop mirrors it here
/// rather than inventing a different shape.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectSdtmVersionRequest {
    pub project_code: String,
    pub version_name: String,
}

/// `GET /api/sdtm-project/versions?projectCode=…` — list a project's
/// SDTM versions.
///
/// An unknown project code yields an empty list (not a 404), so an
/// empty result is not an error the caller has to distinguish.
pub async fn list_by_project(
    c: &HttpClient,
    project_code: &str,
) -> Result<ProjectSdtmVersionListResponse, ApiError> {
    c.request(
        reqwest::Method::GET,
        &format!("/api/sdtm-project/versions?projectCode={project_code}"),
        None::<&()>,
    )
    .await
}

/// `POST /api/sdtm-project/versions` — create a version for a project.
///
/// The server rejects a duplicate `(projectCode, versionName)` pair
/// with `409 duplicate_sdtm_project_version`.
pub async fn create(
    c: &HttpClient,
    project_code: &str,
    version_name: &str,
) -> Result<ProjectSdtmVersionViewResponse, ApiError> {
    let body = CreateProjectSdtmVersionRequest {
        project_code: project_code.to_string(),
        version_name: version_name.to_string(),
    };
    c.request(
        reqwest::Method::POST,
        "/api/sdtm-project/versions",
        Some(&body),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::sync::Arc;
    use wiremock::matchers::{body_json, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use crate::http::client::{HttpClient, MemoryStore, TokenStore};

    fn client(server: &MockServer) -> HttpClient {
        let store = Arc::new(MemoryStore::default());
        let _ = store.set_access_token("AT");
        let _ = store.set_refresh_token("RT");
        HttpClient::new(server.uri(), store)
    }

    #[tokio::test]
    async fn list_by_project_returns_versions() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/sdtm-project/versions"))
            .and(query_param("projectCode", "P1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "versions": [{
                    "id": 3,
                    "projectCode": "P1",
                    "versionName": "2026-03-27",
                    "createdAt": "2026-01-01T00:00:00Z",
                    "updatedAt": "2026-01-02T00:00:00Z"
                }]
            })))
            .mount(&server)
            .await;

        let resp = list_by_project(&client(&server), "P1").await.unwrap();

        assert_eq!(resp.versions.len(), 1);
        assert_eq!(resp.versions[0].id, 3);
        assert_eq!(resp.versions[0].project_code, "P1");
        assert_eq!(resp.versions[0].version_name, "2026-03-27");
        assert_eq!(
            resp.versions[0].created_at,
            Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
        );
    }

    #[tokio::test]
    async fn create_posts_project_code_and_version_name() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/sdtm-project/versions"))
            .and(body_json(serde_json::json!({
                "projectCode": "P1",
                "versionName": "2026-03-27",
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(serde_json::json!({
                "id": 5,
                "projectCode": "P1",
                "versionName": "2026-03-27",
                "createdAt": "2026-01-01T00:00:00Z",
                "updatedAt": "2026-01-01T00:00:00Z"
            })))
            .mount(&server)
            .await;

        let resp = create(&client(&server), "P1", "2026-03-27").await.unwrap();

        assert_eq!(resp.id, 5);
        assert_eq!(resp.project_code, "P1");
        assert_eq!(resp.version_name, "2026-03-27");
    }
}
