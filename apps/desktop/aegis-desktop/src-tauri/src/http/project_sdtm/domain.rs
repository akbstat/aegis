//! HTTP functions under `/api/sdtm-project/domains`.
//!
//! A *project SDTM domain* is one domain (AE, DM, …) inside a
//! project's SDTM version. It is the per-project copy of a domain —
//! distinct from the global SDTM *model* domain served by
//! `/api/domain-model`, which is the standard the project copies from.
//!
//! The domain carries no assignee: assignees live on the `Mission`
//! aggregate, keyed by `(project, kind = "sdtm", missionCode =
//! domainCode)`. See `features/mission` on the TS side.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::http::client::HttpClient;
use crate::http::dto::{ApiError, DomainCategory};

/// Localised description + structure of a domain.
///
/// The server's `SdtmProjectDomainDescription` / `…Detail` use plain
/// snake_case field names (`lang`, `details`, `description`,
/// `structure`), so no `rename_all` is needed here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSdtmDomainDescriptionDetail {
    pub description: String,
    pub structure: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSdtmDomainDescription {
    pub lang: String,
    pub details: ProjectSdtmDomainDescriptionDetail,
}

/// Wire mirror of the server's `SdtmProjectDomainViewResponse`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSdtmDomainViewResponse {
    pub id: i64,
    pub sdtm_project_version_id: i64,
    pub domain_code: String,
    pub category: DomainCategory,
    pub descriptions: Vec<ProjectSdtmDomainDescription>,
    pub key_variables: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Envelope returned by `GET /api/sdtm-project/versions/{id}/domains`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSdtmDomainListResponse {
    pub domains: Vec<ProjectSdtmDomainViewResponse>,
}

/// Body for `POST /api/sdtm-project/domains`.
///
/// `descriptions` and `key_variables` are required by the server — it
/// rejects a missing key with `400 validation_failed`. Note that the
/// server also rejects a *non-empty* `key_variables` on create with
/// `400 key_variable_not_found`: a brand-new domain has no variables
/// yet, so key variables can only be attached later via
/// `PUT /api/sdtm-project/domains/{id}`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectSdtmDomainRequest {
    pub sdtm_project_version_id: i64,
    pub domain_code: String,
    pub category: DomainCategory,
    pub descriptions: Vec<ProjectSdtmDomainDescription>,
    pub key_variables: Vec<String>,
}

/// `GET /api/sdtm-project/versions/{version_id}/domains` — list the
/// domains of one version.
///
/// The server returns them ordered by `id ASC` (creation order); the
/// desktop sorts by domain code for display.
pub async fn list_by_version(
    c: &HttpClient,
    version_id: i64,
) -> Result<ProjectSdtmDomainListResponse, ApiError> {
    c.request(
        reqwest::Method::GET,
        &format!("/api/sdtm-project/versions/{version_id}/domains"),
        None::<&()>,
    )
    .await
}

/// `POST /api/sdtm-project/domains` — create a domain inside a version.
///
/// A duplicate `(versionId, domainCode)` pair is rejected with
/// `409 duplicate_sdtm_project_domain`.
pub async fn create(
    c: &HttpClient,
    body: CreateProjectSdtmDomainRequest,
) -> Result<ProjectSdtmDomainViewResponse, ApiError> {
    c.request(
        reqwest::Method::POST,
        "/api/sdtm-project/domains",
        Some(&body),
    )
    .await
}

/// `DELETE /api/sdtm-project/domains/{id}` — hard delete a domain.
///
/// Cascades to the domain's variables on the server.
pub async fn delete(c: &HttpClient, id: i64) -> Result<(), ApiError> {
    // `request_bytes` + `let _ = ...` so the empty 204 body is not
    // JSON-decoded — every other DELETE endpoint in this crate
    // follows the same pattern (see `crf::form::delete`).
    let _ = c
        .request_bytes(
            reqwest::Method::DELETE,
            &format!("/api/sdtm-project/domains/{id}"),
            None::<&()>,
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use wiremock::matchers::{body_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use crate::http::client::{HttpClient, MemoryStore, TokenStore};

    fn client(server: &MockServer) -> HttpClient {
        let store = Arc::new(MemoryStore::default());
        let _ = store.set_access_token("AT");
        let _ = store.set_refresh_token("RT");
        HttpClient::new(server.uri(), store)
    }

    #[tokio::test]
    async fn list_by_version_returns_domains() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/sdtm-project/versions/7/domains"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "domains": [{
                    "id": 11,
                    "sdtmProjectVersionId": 7,
                    "domainCode": "AE",
                    "category": "Events",
                    "descriptions": [{
                        "lang": "en",
                        "details": { "description": "Adverse Events", "structure": "One record per subject" }
                    }],
                    "keyVariables": [],
                    "createdAt": "2026-01-01T00:00:00Z",
                    "updatedAt": "2026-01-01T00:00:00Z"
                }]
            })))
            .mount(&server)
            .await;

        let resp = list_by_version(&client(&server), 7).await.unwrap();

        assert_eq!(resp.domains.len(), 1);
        let domain = &resp.domains[0];
        assert_eq!(domain.id, 11);
        assert_eq!(domain.sdtm_project_version_id, 7);
        assert_eq!(domain.domain_code, "AE");
        assert_eq!(domain.category, DomainCategory::Events);
        assert_eq!(domain.descriptions.len(), 1);
        assert_eq!(domain.descriptions[0].lang, "en");
        assert_eq!(domain.descriptions[0].details.description, "Adverse Events");
        assert_eq!(
            domain.descriptions[0].details.structure,
            "One record per subject"
        );
        assert!(domain.key_variables.is_empty());
    }

    #[tokio::test]
    async fn create_posts_the_full_domain_shape() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/sdtm-project/domains"))
            .and(body_json(serde_json::json!({
                "sdtmProjectVersionId": 7,
                "domainCode": "AE",
                "category": "Events",
                "descriptions": [{
                    "lang": "en",
                    "details": { "description": "Adverse Events", "structure": "One record per subject" }
                }],
                "keyVariables": [],
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(serde_json::json!({
                "id": 11,
                "sdtmProjectVersionId": 7,
                "domainCode": "AE",
                "category": "Events",
                "descriptions": [],
                "keyVariables": [],
                "createdAt": "2026-01-01T00:00:00Z",
                "updatedAt": "2026-01-01T00:00:00Z"
            })))
            .mount(&server)
            .await;

        let resp = create(
            &client(&server),
            CreateProjectSdtmDomainRequest {
                sdtm_project_version_id: 7,
                domain_code: "AE".to_string(),
                category: DomainCategory::Events,
                descriptions: vec![ProjectSdtmDomainDescription {
                    lang: "en".to_string(),
                    details: ProjectSdtmDomainDescriptionDetail {
                        description: "Adverse Events".to_string(),
                        structure: "One record per subject".to_string(),
                    },
                }],
                key_variables: vec![],
            },
        )
        .await
        .unwrap();

        assert_eq!(resp.id, 11);
        assert_eq!(resp.domain_code, "AE");
    }

    #[tokio::test]
    async fn delete_tolerates_an_empty_no_content_body() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/api/sdtm-project/domains/11"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;

        // A 204 carries no body; decoding it as JSON would fail the
        // delete even though the server-side delete succeeded.
        delete(&client(&server), 11).await.unwrap();
    }
}
