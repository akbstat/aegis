//! Shared state injected into every handler via `axum::extract::State`.

use std::sync::Arc;

/// Shared state injected into every handler.
///
/// Cloned per worker task (axum's `State<T>: Clone` requires it);
/// all services are `Arc`, so the clone is cheap.
#[derive(Clone)]
pub struct AppState {
    pub auth: Arc<dyn apis::auth::AuthService>,
    pub user: Arc<dyn apis::user::UserService>,
    pub project: Arc<dyn apis::project::ProjectService>,
    pub terminology: Arc<dyn apis::terminology::TerminologyService>,
    pub domain_model: Arc<dyn apis::domain_model::DomainModelService>,
    pub mission: Arc<dyn apis::mission::MissionService>,
    pub crf: Arc<dyn apis::crf::CrfService>,
    pub sdtm_project: Arc<dyn apis::sdtm_project::SdtmProjectService>,
    pub structures: Arc<dyn apis::structures::StructureService>,
    /// The conversation tree. Scoped to the caller on every read and
    /// write.
    pub agent_conversations: Arc<dyn apis::agent::ConversationService>,
    /// The application's LLM credentials. Shared by everyone; writing
    /// one requires the admin or root role.
    pub agent_credentials: Arc<dyn apis::agent::CredentialService>,
    /// The application's custom agents. Shared by everyone; writing one
    /// requires the admin or root role.
    pub agent_custom_agents: Arc<dyn apis::agent::CustomAgentService>,
    /// The application's registered tools — the record of the tools the
    /// client apps offer. Shared by everyone; writing one requires the
    /// admin or root role.
    pub agent_registered_tools: Arc<dyn apis::agent::RegisteredToolService>,
    /// The work the agent is set to do inside a project. Writing one
    /// requires the leader of that project; reading one is open.
    pub agent_missions: Arc<dyn apis::agent::AgentMissionService>,
    pub log_ingestor: Arc<logging_utils::LogIngestor>,
}

#[cfg(test)]
pub(crate) mod test_support {
    //! Shared test doubles used by every per-module `tests` block.
    //!
    //! Each `tests` block that builds an `AppState` literally needs a
    //! stand-in implementation for every service field. To avoid
    //! copy-pasting 100-line `#[async_trait] impl` blocks across six
    //! test modules, the common null doubles live here.

    use std::sync::{Arc, Mutex};

    use async_trait::async_trait;

    /// A `StructureService` for tests that need an `AppState` but
    /// never touch the structures endpoints. Every method is
    /// `unimplemented!()`, like the other null doubles in this module.
    #[derive(Clone)]
    pub(crate) struct NullStructureService;

    #[async_trait]
    impl apis::structures::StructureService for NullStructureService {
        async fn create_structure(
            &self,
            _req: apis::structures::CreateStructureRequest,
        ) -> Result<apis::structures::StructureView, apis::structures::StructureApiError> {
            unimplemented!()
        }
        async fn get_structure(
            &self,
            _id: i64,
        ) -> Result<apis::structures::StructureView, apis::structures::StructureApiError> {
            unimplemented!()
        }
        async fn get_structure_meta(
            &self,
            _id: i64,
        ) -> Result<apis::structures::StructureMetaView, apis::structures::StructureApiError>
        {
            unimplemented!()
        }
        async fn list_structures(
            &self,
            _req: apis::structures::ListStructuresRequest,
        ) -> Result<apis::structures::StructureList, apis::structures::StructureApiError> {
            unimplemented!()
        }
        async fn rename_structure(
            &self,
            _req: apis::structures::RenameStructureRequest,
        ) -> Result<apis::structures::StructureView, apis::structures::StructureApiError> {
            unimplemented!()
        }
        async fn delete_structure(
            &self,
            _id: i64,
        ) -> Result<(), apis::structures::StructureApiError> {
            unimplemented!()
        }
        async fn add_node(
            &self,
            _req: apis::structures::AddNodeRequest,
        ) -> Result<apis::structures::NodeView, apis::structures::StructureApiError> {
            unimplemented!()
        }
        async fn update_node(
            &self,
            _req: apis::structures::UpdateNodeRequest,
        ) -> Result<apis::structures::NodeView, apis::structures::StructureApiError> {
            unimplemented!()
        }
        async fn delete_node(
            &self,
            _req: apis::structures::DeleteNodeRequest,
        ) -> Result<(), apis::structures::StructureApiError> {
            unimplemented!()
        }
        async fn list_own_nodes(
            &self,
            _structure_id: i64,
        ) -> Result<apis::structures::OwnNodeList, apis::structures::StructureApiError> {
            unimplemented!()
        }
        async fn build_structure(
            &self,
            _id: i64,
        ) -> Result<apis::structures::StructureTreeView, apis::structures::StructureApiError>
        {
            unimplemented!()
        }
    }

    /// A `SdtmProjectService` for tests that need an `AppState` but
    /// never touch the sdtm-project endpoints. Every method is
    /// `unimplemented!()`, like the other null doubles in this module.
    #[derive(Clone)]
    pub(crate) struct NullSdtmProjectService;

    #[async_trait]
    impl apis::sdtm_project::SdtmProjectService for NullSdtmProjectService {
        async fn create_version(
            &self,
            _req: apis::sdtm_project::CreateSdtmProjectVersionRequest,
        ) -> Result<
            apis::sdtm_project::SdtmProjectVersionView,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn get_version_by_id(
            &self,
            _id: i64,
        ) -> Result<
            apis::sdtm_project::SdtmProjectVersionView,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn list_versions_by_project(
            &self,
            _project_code: &str,
        ) -> Result<
            apis::sdtm_project::SdtmProjectVersionList,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn update_version(
            &self,
            _req: apis::sdtm_project::UpdateSdtmProjectVersionRequest,
        ) -> Result<
            apis::sdtm_project::SdtmProjectVersionView,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn delete_version(
            &self,
            _id: i64,
        ) -> Result<(), apis::sdtm_project::SdtmProjectApiError> {
            unimplemented!()
        }
        async fn create_domain(
            &self,
            _req: apis::sdtm_project::CreateSdtmProjectDomainRequest,
        ) -> Result<
            apis::sdtm_project::SdtmProjectDomainView,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn get_domain_by_id(
            &self,
            _id: i64,
        ) -> Result<
            apis::sdtm_project::SdtmProjectDomainView,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn list_domains_by_version(
            &self,
            _version_id: i64,
        ) -> Result<
            apis::sdtm_project::SdtmProjectDomainList,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn update_domain(
            &self,
            _req: apis::sdtm_project::UpdateSdtmProjectDomainRequest,
        ) -> Result<
            apis::sdtm_project::SdtmProjectDomainView,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn delete_domain(
            &self,
            _id: i64,
        ) -> Result<(), apis::sdtm_project::SdtmProjectApiError> {
            unimplemented!()
        }
        async fn create_variable(
            &self,
            _req: apis::sdtm_project::CreateSdtmProjectVariableRequest,
        ) -> Result<
            apis::sdtm_project::SdtmProjectVariableView,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn get_variable_by_id(
            &self,
            _id: i64,
        ) -> Result<
            apis::sdtm_project::SdtmProjectVariableView,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn list_variables_by_domain(
            &self,
            _domain_id: i64,
        ) -> Result<
            apis::sdtm_project::SdtmProjectVariableList,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn update_variable(
            &self,
            _req: apis::sdtm_project::UpdateSdtmProjectVariableRequest,
        ) -> Result<
            apis::sdtm_project::SdtmProjectVariableView,
            apis::sdtm_project::SdtmProjectApiError,
        > {
            unimplemented!()
        }
        async fn delete_variable(
            &self,
            _id: i64,
        ) -> Result<(), apis::sdtm_project::SdtmProjectApiError> {
            unimplemented!()
        }
    }

    /// A `LogIngestor` for tests that need an `AppState` but never
    /// touch the `log_ingest` endpoint. The internal tempdir is
    /// scoped to the returned `Arc`'s lifetime — when the test drops
    /// `AppState`, `LogIngestor::shutdown` runs (with its deadline)
    /// and the tempdir cleanup is best-effort. The dir does not need
    /// to be writable for tests that never call `submit`.
    pub(crate) fn unused_log_ingestor() -> Arc<logging_utils::LogIngestor> {
        use logging_utils::{LogIngestor, LogIngestorConfig};
        let tmp = tempfile::tempdir().expect("tempdir");
        let cfg = LogIngestorConfig::builder()
            .log_dir(tmp.path().to_path_buf())
            .file_name_prefix("unused.log".into())
            .build();
        Arc::new(LogIngestor::new(cfg).expect("ingestor init"))
    }

    /// Null terminology service for tests that don't exercise the
    /// terminology surface. Every method panics with
    /// `unimplemented!()` — the corresponding handler is never reached
    /// because the test either uses a different route or short-
    /// circuits on auth / role checks before the usecase is invoked.
    #[derive(Clone)]
    pub(crate) struct NullTerminologyService;

    #[async_trait]
    impl apis::terminology::TerminologyService for NullTerminologyService {
        async fn create_version(
            &self,
            _req: apis::terminology::CreateTerminologyVersionRequest,
        ) -> Result<apis::terminology::TerminologyVersionView, apis::terminology::TerminologyApiError>
        {
            unimplemented!()
        }
        async fn list_versions(
            &self,
        ) -> Result<
            Vec<apis::terminology::TerminologyVersionView>,
            apis::terminology::TerminologyApiError,
        > {
            unimplemented!()
        }
        async fn get_version_by_id(
            &self,
            _id: i64,
        ) -> Result<apis::terminology::TerminologyVersionView, apis::terminology::TerminologyApiError>
        {
            unimplemented!()
        }
        async fn update_version(
            &self,
            _req: apis::terminology::UpdateTerminologyVersionRequest,
        ) -> Result<apis::terminology::TerminologyVersionView, apis::terminology::TerminologyApiError>
        {
            unimplemented!()
        }
        async fn delete_version(
            &self,
            _id: i64,
        ) -> Result<(), apis::terminology::TerminologyApiError> {
            unimplemented!()
        }
        async fn create_code_list(
            &self,
            _req: apis::terminology::CreateCodeListRequest,
        ) -> Result<apis::terminology::CodeListView, apis::terminology::TerminologyApiError>
        {
            unimplemented!()
        }
        async fn list_code_lists(
            &self,
            _query: apis::terminology::CodeListListQuery,
        ) -> Result<
            apis::terminology::Page<apis::terminology::CodeListView>,
            apis::terminology::TerminologyApiError,
        > {
            unimplemented!()
        }
        async fn get_code_list_by_id(
            &self,
            _id: i64,
        ) -> Result<apis::terminology::CodeListView, apis::terminology::TerminologyApiError>
        {
            unimplemented!()
        }
        async fn update_code_list(
            &self,
            _req: apis::terminology::UpdateCodeListRequest,
        ) -> Result<apis::terminology::CodeListView, apis::terminology::TerminologyApiError>
        {
            unimplemented!()
        }
        async fn delete_code_list(
            &self,
            _id: i64,
        ) -> Result<(), apis::terminology::TerminologyApiError> {
            unimplemented!()
        }
        async fn create_code_item(
            &self,
            _req: apis::terminology::CreateCodeItemRequest,
        ) -> Result<apis::terminology::CodeItemView, apis::terminology::TerminologyApiError>
        {
            unimplemented!()
        }
        async fn list_code_items(
            &self,
            _query: apis::terminology::CodeItemListQuery,
        ) -> Result<
            apis::terminology::Page<apis::terminology::CodeItemView>,
            apis::terminology::TerminologyApiError,
        > {
            unimplemented!()
        }
        async fn list_code_items_by_version_and_code(
            &self,
            _version_id: i64,
            _code: &str,
        ) -> Result<Vec<apis::terminology::CodeItemView>, apis::terminology::TerminologyApiError>
        {
            unimplemented!()
        }
        async fn update_code_item(
            &self,
            _req: apis::terminology::UpdateCodeItemRequest,
        ) -> Result<apis::terminology::CodeItemView, apis::terminology::TerminologyApiError>
        {
            unimplemented!()
        }
        async fn delete_code_item(
            &self,
            _id: i64,
        ) -> Result<(), apis::terminology::TerminologyApiError> {
            unimplemented!()
        }
        async fn batch_create_code_items(
            &self,
            _req: apis::terminology::BatchCreateCodeItemsRequest,
        ) -> Result<
            apis::terminology::BatchCreateCodeItemsResponse,
            apis::terminology::TerminologyApiError,
        > {
            unimplemented!()
        }
    }

    /// Null domain-model service for tests that don't exercise the
    /// SDTM domain-model surface. Every method panics with
    /// `unimplemented!()` — the corresponding handler is never reached
    /// because the test either uses a different route or short-
    /// circuits on auth / role checks before the usecase is invoked.
    #[derive(Clone)]
    pub(crate) struct NullDomainModelService;

    #[async_trait]
    impl apis::domain_model::DomainModelService for NullDomainModelService {
        async fn create_version(
            &self,
            _req: apis::domain_model::CreateSdtmVersionRequest,
        ) -> Result<apis::domain_model::SdtmVersionView, apis::domain_model::DomainModelApiError>
        {
            unimplemented!()
        }
        async fn list_versions(
            &self,
        ) -> Result<apis::domain_model::SdtmVersionList, apis::domain_model::DomainModelApiError>
        {
            unimplemented!()
        }
        async fn update_version(
            &self,
            _req: apis::domain_model::UpdateSdtmVersionRequest,
        ) -> Result<apis::domain_model::SdtmVersionView, apis::domain_model::DomainModelApiError>
        {
            unimplemented!()
        }
        async fn delete_version(
            &self,
            _id: i64,
        ) -> Result<(), apis::domain_model::DomainModelApiError> {
            unimplemented!()
        }
        async fn create_domain(
            &self,
            _req: apis::domain_model::CreateSdtmDomainRequest,
        ) -> Result<apis::domain_model::SdtmDomainView, apis::domain_model::DomainModelApiError>
        {
            unimplemented!()
        }
        async fn get_domain_by_id(
            &self,
            _id: i64,
        ) -> Result<apis::domain_model::SdtmDomainView, apis::domain_model::DomainModelApiError>
        {
            unimplemented!()
        }
        async fn list_domains_by_version(
            &self,
            _version_id: i64,
        ) -> Result<apis::domain_model::SdtmDomainList, apis::domain_model::DomainModelApiError>
        {
            unimplemented!()
        }
        async fn update_domain(
            &self,
            _req: apis::domain_model::UpdateSdtmDomainRequest,
        ) -> Result<apis::domain_model::SdtmDomainView, apis::domain_model::DomainModelApiError>
        {
            unimplemented!()
        }
        async fn delete_domain(
            &self,
            _id: i64,
        ) -> Result<(), apis::domain_model::DomainModelApiError> {
            unimplemented!()
        }
        async fn create_variable(
            &self,
            _req: apis::domain_model::CreateSdtmVariableRequest,
        ) -> Result<apis::domain_model::SdtmVariableView, apis::domain_model::DomainModelApiError>
        {
            unimplemented!()
        }
        async fn get_variable_by_id(
            &self,
            _id: i64,
        ) -> Result<apis::domain_model::SdtmVariableView, apis::domain_model::DomainModelApiError>
        {
            unimplemented!()
        }
        async fn list_variables_by_domain(
            &self,
            _domain_id: i64,
        ) -> Result<apis::domain_model::SdtmVariableList, apis::domain_model::DomainModelApiError>
        {
            unimplemented!()
        }
        async fn update_variable(
            &self,
            _req: apis::domain_model::UpdateSdtmVariableRequest,
        ) -> Result<apis::domain_model::SdtmVariableView, apis::domain_model::DomainModelApiError>
        {
            unimplemented!()
        }
        async fn delete_variable(
            &self,
            _id: i64,
        ) -> Result<(), apis::domain_model::DomainModelApiError> {
            unimplemented!()
        }
    }

    /// Null mission service for tests that don't exercise the
    /// mission surface. Every method panics with `unimplemented!()`
    /// — the corresponding handler is never reached because the
    /// test either uses a different route or short-circuits on auth
    /// / role checks before the usecase is invoked.
    #[derive(Clone)]
    pub(crate) struct NullMissionService;

    #[async_trait]
    impl apis::mission::MissionService for NullMissionService {
        async fn create_mission(
            &self,
            _actor: &apis::mission::Actor,
            _req: apis::mission::CreateMissionRequest,
        ) -> Result<apis::mission::MissionView, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn batch_create_missions(
            &self,
            _actor: &apis::mission::Actor,
            _req: apis::mission::BatchCreateMissionsRequest,
        ) -> Result<Vec<apis::mission::MissionView>, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn get_mission_by_id(
            &self,
            _id: i64,
        ) -> Result<apis::mission::MissionView, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn list_missions_by_project(
            &self,
            _req: apis::mission::ListMissionsByProjectRequest,
        ) -> Result<Vec<apis::mission::MissionView>, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn list_missions_by_user(
            &self,
            _req: apis::mission::ListMissionsByUserRequest,
        ) -> Result<Vec<apis::mission::MissionView>, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn delete_mission(
            &self,
            _actor: &apis::mission::Actor,
            _id: i64,
        ) -> Result<(), apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn add_assignee(
            &self,
            _actor: &apis::mission::Actor,
            _mission_id: i64,
            _data: apis::mission::AssigneeData,
        ) -> Result<apis::mission::AssigneeView, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn remove_assignee(
            &self,
            _actor: &apis::mission::Actor,
            _mission_id: i64,
            _assignee_id: i64,
        ) -> Result<(), apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn list_issues_by_mission(
            &self,
            _req: apis::mission::ListIssuesByMissionRequest,
        ) -> Result<Vec<apis::mission::IssueView>, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn create_issue(
            &self,
            _actor: &apis::mission::Actor,
            _req: apis::mission::CreateIssueRequest,
        ) -> Result<apis::mission::IssueView, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn close_issue(
            &self,
            _actor: &apis::mission::Actor,
            _req: apis::mission::CloseIssueRequest,
            _issue_id: i64,
        ) -> Result<apis::mission::IssueView, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn reopen_issue(
            &self,
            _actor: &apis::mission::Actor,
            _req: apis::mission::ReopenIssueRequest,
            _issue_id: i64,
        ) -> Result<apis::mission::IssueView, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn update_issue_description(
            &self,
            _actor: &apis::mission::Actor,
            _issue_id: i64,
            _req: apis::mission::UpdateIssueDescriptionRequest,
        ) -> Result<apis::mission::IssueView, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn append_comment(
            &self,
            _actor: &apis::mission::Actor,
            _issue_id: i64,
            _req: apis::mission::AppendCommentRequest,
        ) -> Result<apis::mission::IssueView, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn list_agent_notes_by_mission(
            &self,
            _req: apis::mission::ListAgentNotesByMissionRequest,
        ) -> Result<Vec<apis::mission::AgentNoteSummaryView>, apis::mission::MissionApiError>
        {
            unimplemented!()
        }
        async fn get_agent_note_by_id(
            &self,
            _note_id: i64,
        ) -> Result<apis::mission::AgentNoteView, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn create_agent_note(
            &self,
            _actor: &apis::mission::Actor,
            _req: apis::mission::CreateAgentNoteRequest,
        ) -> Result<apis::mission::AgentNoteView, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn update_agent_note(
            &self,
            _actor: &apis::mission::Actor,
            _note_id: i64,
            _req: apis::mission::UpdateAgentNoteRequest,
        ) -> Result<apis::mission::AgentNoteView, apis::mission::MissionApiError> {
            unimplemented!()
        }
        async fn delete_agent_note(
            &self,
            _actor: &apis::mission::Actor,
            _note_id: i64,
        ) -> Result<(), apis::mission::MissionApiError> {
            unimplemented!()
        }
    }

    /// Null CRF service for tests that don't exercise the
    /// Case Report Form surface. Every method panics with
    /// `unimplemented!()` — the corresponding handler is never
    /// reached because the test either uses a different route or
    /// short-circuits on auth / role checks before the usecase is
    /// invoked.
    #[derive(Clone)]
    pub(crate) struct NullCrfService;

    #[async_trait]
    impl apis::crf::CrfService for NullCrfService {
        async fn create_version(
            &self,
            _req: apis::crf::CreateCrfVersionRequest,
        ) -> Result<apis::crf::CrfVersionView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn get_version_by_id(
            &self,
            _req: apis::crf::GetCrfVersionByIdRequest,
        ) -> Result<apis::crf::CrfVersionView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn list_versions_by_project(
            &self,
            _req: apis::crf::ListCrfVersionsByProjectRequest,
        ) -> Result<Vec<apis::crf::CrfVersionView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn update_version(
            &self,
            _req: apis::crf::UpdateCrfVersionRequest,
        ) -> Result<apis::crf::CrfVersionView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn delete_version(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn create_form(
            &self,
            _req: apis::crf::CreateCrfFormRequest,
        ) -> Result<apis::crf::CrfFormView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn get_form_by_id(
            &self,
            _req: apis::crf::GetCrfFormByIdRequest,
        ) -> Result<apis::crf::CrfFormView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn get_form_detail(
            &self,
            _req: apis::crf::GetCrfFormDetailRequest,
        ) -> Result<apis::crf::CrfFormDetailView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn list_forms_by_version(
            &self,
            _req: apis::crf::ListCrfFormsByVersionRequest,
        ) -> Result<Vec<apis::crf::CrfFormView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn update_form(
            &self,
            _req: apis::crf::UpdateCrfFormRequest,
        ) -> Result<apis::crf::CrfFormView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn delete_form(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn set_approved(
            &self,
            _req: apis::crf::SetCrfApprovedRequest,
        ) -> Result<apis::crf::CrfFormView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn set_reference(
            &self,
            _req: apis::crf::SetCrfReferenceRequest,
        ) -> Result<apis::crf::CrfFormView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn list_reference_forms(
            &self,
        ) -> Result<Vec<apis::crf::CrfFormView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn bulk_create_form(
            &self,
            _req: apis::crf::BulkCreateCrfFormRequest,
        ) -> Result<apis::crf::BulkCreateCrfFormResult, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn create_item(
            &self,
            _req: apis::crf::CreateCrfItemRequest,
        ) -> Result<apis::crf::CrfItemView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn get_item_by_id(
            &self,
            _req: apis::crf::GetCrfItemByIdRequest,
        ) -> Result<apis::crf::CrfItemView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn list_items_by_form(
            &self,
            _req: apis::crf::ListCrfItemsByFormRequest,
        ) -> Result<Vec<apis::crf::CrfItemView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn update_item(
            &self,
            _req: apis::crf::UpdateCrfItemRequest,
        ) -> Result<apis::crf::CrfItemView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn delete_item(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn create_option(
            &self,
            _req: apis::crf::CreateCrfOptionRequest,
        ) -> Result<apis::crf::CrfOptionView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn get_option_by_id(
            &self,
            _req: apis::crf::GetCrfOptionByIdRequest,
        ) -> Result<apis::crf::CrfOptionView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn list_options_by_item(
            &self,
            _req: apis::crf::ListCrfOptionsByItemRequest,
        ) -> Result<Vec<apis::crf::CrfOptionView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn update_option(
            &self,
            _req: apis::crf::UpdateCrfOptionRequest,
        ) -> Result<apis::crf::CrfOptionView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn delete_option(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn create_unit(
            &self,
            _req: apis::crf::CreateCrfUnitRequest,
        ) -> Result<apis::crf::CrfUnitView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn get_unit_by_id(
            &self,
            _req: apis::crf::GetCrfUnitByIdRequest,
        ) -> Result<apis::crf::CrfUnitView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn list_units_by_item(
            &self,
            _req: apis::crf::ListCrfUnitsByItemRequest,
        ) -> Result<Vec<apis::crf::CrfUnitView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn update_unit(
            &self,
            _req: apis::crf::UpdateCrfUnitRequest,
        ) -> Result<apis::crf::CrfUnitView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn delete_unit(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn create_domain_annotation(
            &self,
            _req: apis::crf::CreateDomainAnnotationRequest,
        ) -> Result<apis::crf::DomainAnnotationView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn get_domain_annotation_by_id(
            &self,
            _req: apis::crf::GetDomainAnnotationByIdRequest,
        ) -> Result<apis::crf::DomainAnnotationView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn list_domain_annotations_by_form(
            &self,
            _req: apis::crf::ListDomainAnnotationsByFormRequest,
        ) -> Result<Vec<apis::crf::DomainAnnotationView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn update_domain_annotation(
            &self,
            _req: apis::crf::UpdateDomainAnnotationRequest,
        ) -> Result<apis::crf::DomainAnnotationView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn delete_domain_annotation(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn create_annotation(
            &self,
            _req: apis::crf::CreateAnnotationRequest,
        ) -> Result<apis::crf::AnnotationView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn get_annotation_by_id(
            &self,
            _req: apis::crf::GetAnnotationByIdRequest,
        ) -> Result<apis::crf::AnnotationView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn list_annotations_by_form(
            &self,
            _req: apis::crf::ListAnnotationsByFormRequest,
        ) -> Result<Vec<apis::crf::AnnotationView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn list_annotations_by_item(
            &self,
            _req: apis::crf::ListAnnotationsByItemRequest,
        ) -> Result<Vec<apis::crf::AnnotationView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn list_annotations_by_option(
            &self,
            _req: apis::crf::ListAnnotationsByOptionRequest,
        ) -> Result<Vec<apis::crf::AnnotationView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn list_annotations_by_unit(
            &self,
            _req: apis::crf::ListAnnotationsByUnitRequest,
        ) -> Result<Vec<apis::crf::AnnotationView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn update_annotation(
            &self,
            _req: apis::crf::UpdateAnnotationRequest,
        ) -> Result<apis::crf::AnnotationView, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn delete_annotation(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn search_forms_by_version(
            &self,
            _req: apis::crf::SearchCrfFormsByVersionRequest,
        ) -> Result<Vec<apis::crf::CrfFormView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn search_items_by_version(
            &self,
            _req: apis::crf::SearchCrfItemsByVersionRequest,
        ) -> Result<Vec<apis::crf::CrfItemView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn search_options_by_version(
            &self,
            _req: apis::crf::SearchCrfOptionsByVersionRequest,
        ) -> Result<Vec<apis::crf::CrfOptionView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn search_units_by_version(
            &self,
            _req: apis::crf::SearchCrfUnitsByVersionRequest,
        ) -> Result<Vec<apis::crf::CrfUnitView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn search_domain_annotations_by_version(
            &self,
            _req: apis::crf::SearchDomainAnnotationsByVersionRequest,
        ) -> Result<Vec<apis::crf::DomainAnnotationView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
        async fn search_annotations_by_version(
            &self,
            _req: apis::crf::SearchAnnotationsByVersionRequest,
        ) -> Result<Vec<apis::crf::AnnotationView>, apis::crf::CrfApiError> {
            unimplemented!()
        }
    }
    /// A mock auth service for handler tests.
    ///
    /// `verify` hands back claims carrying the configured account
    /// role, so a test can act as a root, an admin, or a general
    /// caller. The role comes from the field, not from the token: a
    /// request carrying no bearer token never reaches this service —
    /// the extractor rejects it first.
    ///
    /// Every other method of the port panics with `unimplemented!()`.
    #[derive(Clone)]
    pub(crate) struct MockAuth {
        pub role: apis::user::Role,
    }

    impl Default for MockAuth {
        fn default() -> Self {
            Self {
                role: apis::user::Role::Admin,
            }
        }
    }

    #[async_trait]
    impl apis::auth::AuthService for MockAuth {
        async fn login_with_password(
            &self,
            _req: apis::auth::LoginWithPasswordRequest,
        ) -> Result<apis::auth::TokenPair, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn login_with_domain_user_info(
            &self,
            _req: apis::auth::LoginWithDomainUserInfoRequest,
        ) -> Result<apis::auth::TokenPair, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn verify(
            &self,
            _req: apis::auth::VerifyRequest,
        ) -> Result<apis::auth::AuthClaims, apis::auth::AuthApiError> {
            Ok(apis::auth::AuthClaims {
                code: "u1".into(),
                role: self.role,
                token_version: 0,
            })
        }
        async fn refresh(
            &self,
            _req: apis::auth::RefreshRequest,
        ) -> Result<apis::auth::RefreshResponse, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn find_user_credential_by_code(
            &self,
            _code: &str,
        ) -> Result<apis::auth::UserCredentialView, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn create_user_credential(
            &self,
            _req: apis::auth::CreateUserCredentialRequest,
        ) -> Result<apis::auth::UserCredentialView, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn update_user_credential(
            &self,
            _req: apis::auth::UpdateUserCredentialRequest,
        ) -> Result<apis::auth::UserCredentialView, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn remove_user_credential(
            &self,
            _code: &str,
        ) -> Result<apis::auth::RemoveUserCredentialResponse, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn logout(
            &self,
            _req: apis::auth::LogoutRequest,
        ) -> Result<apis::auth::LogoutResponse, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn register_user(
            &self,
            _req: apis::auth::RegisterUserRequest,
        ) -> Result<apis::auth::RegisterUserResponse, apis::auth::AuthApiError> {
            unimplemented!()
        }
    }

    /// A configurable CRF service double for handler tests.
    ///
    /// Only the methods a test actually exercises are configurable;
    /// every other method of the port panics with `unimplemented!()`,
    /// so a test that reaches one by accident fails loudly instead of
    /// quietly seeing a default.
    ///
    /// Configurable methods:
    ///
    /// - `get_form_by_id` — what the by-id read returns.
    /// - `set_reference` — what the reference toggle returns, and
    ///   the calls it received.
    /// - `list_reference_forms` — what the reference list returns.
    ///
    /// Each configurable method has a result field and an error field:
    /// set the error to make the call fail, set the result to make it
    /// succeed.
    #[derive(Clone, Default)]
    pub(crate) struct MockCrfService {
        pub get_form_by_id: Option<apis::crf::CrfFormView>,
        pub get_form_by_id_err: Option<apis::crf::CrfApiError>,
        pub set_reference: Option<apis::crf::CrfFormView>,
        pub set_reference_err: Option<apis::crf::CrfApiError>,
        pub list_reference_forms: Option<Vec<apis::crf::CrfFormView>>,
        pub list_reference_forms_err: Option<apis::crf::CrfApiError>,
        /// The reference-toggle calls the service received, in
        /// order. A test asserting "the service is never reached"
        /// reads this.
        pub set_reference_calls: Arc<Mutex<Vec<apis::crf::SetCrfReferenceRequest>>>,
    }

    #[async_trait]
    impl apis::crf::CrfService for MockCrfService {
        async fn create_version(
            &self,
            _req: apis::crf::CreateCrfVersionRequest,
        ) -> Result<apis::crf::CrfVersionView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: create_version is not configurable")
        }
        async fn get_version_by_id(
            &self,
            _req: apis::crf::GetCrfVersionByIdRequest,
        ) -> Result<apis::crf::CrfVersionView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: get_version_by_id is not configurable")
        }
        async fn list_versions_by_project(
            &self,
            _req: apis::crf::ListCrfVersionsByProjectRequest,
        ) -> Result<Vec<apis::crf::CrfVersionView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: list_versions_by_project is not configurable")
        }
        async fn update_version(
            &self,
            _req: apis::crf::UpdateCrfVersionRequest,
        ) -> Result<apis::crf::CrfVersionView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: update_version is not configurable")
        }
        async fn delete_version(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: delete_version is not configurable")
        }
        async fn create_form(
            &self,
            _req: apis::crf::CreateCrfFormRequest,
        ) -> Result<apis::crf::CrfFormView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: create_form is not configurable")
        }
        async fn get_form_by_id(
            &self,
            _req: apis::crf::GetCrfFormByIdRequest,
        ) -> Result<apis::crf::CrfFormView, apis::crf::CrfApiError> {
            if let Some(err) = self.get_form_by_id_err.clone() {
                return Err(err);
            }
            Ok(self
                .get_form_by_id
                .clone()
                .expect("get_form_by_id result configured"))
        }
        async fn get_form_detail(
            &self,
            _req: apis::crf::GetCrfFormDetailRequest,
        ) -> Result<apis::crf::CrfFormDetailView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: get_form_detail is not configurable")
        }
        async fn list_forms_by_version(
            &self,
            _req: apis::crf::ListCrfFormsByVersionRequest,
        ) -> Result<Vec<apis::crf::CrfFormView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: list_forms_by_version is not configurable")
        }
        async fn update_form(
            &self,
            _req: apis::crf::UpdateCrfFormRequest,
        ) -> Result<apis::crf::CrfFormView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: update_form is not configurable")
        }
        async fn delete_form(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: delete_form is not configurable")
        }
        async fn set_approved(
            &self,
            _req: apis::crf::SetCrfApprovedRequest,
        ) -> Result<apis::crf::CrfFormView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: set_approved is not configurable")
        }
        async fn set_reference(
            &self,
            req: apis::crf::SetCrfReferenceRequest,
        ) -> Result<apis::crf::CrfFormView, apis::crf::CrfApiError> {
            self.set_reference_calls.lock().unwrap().push(req);
            if let Some(err) = self.set_reference_err.clone() {
                return Err(err);
            }
            Ok(self
                .set_reference
                .clone()
                .expect("set_reference result configured"))
        }
        async fn list_reference_forms(
            &self,
        ) -> Result<Vec<apis::crf::CrfFormView>, apis::crf::CrfApiError> {
            if let Some(err) = self.list_reference_forms_err.clone() {
                return Err(err);
            }
            Ok(self
                .list_reference_forms
                .clone()
                .expect("list_reference_forms result configured"))
        }
        async fn bulk_create_form(
            &self,
            _req: apis::crf::BulkCreateCrfFormRequest,
        ) -> Result<apis::crf::BulkCreateCrfFormResult, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: bulk_create_form is not configurable")
        }
        async fn create_item(
            &self,
            _req: apis::crf::CreateCrfItemRequest,
        ) -> Result<apis::crf::CrfItemView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: create_item is not configurable")
        }
        async fn get_item_by_id(
            &self,
            _req: apis::crf::GetCrfItemByIdRequest,
        ) -> Result<apis::crf::CrfItemView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: get_item_by_id is not configurable")
        }
        async fn list_items_by_form(
            &self,
            _req: apis::crf::ListCrfItemsByFormRequest,
        ) -> Result<Vec<apis::crf::CrfItemView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: list_items_by_form is not configurable")
        }
        async fn update_item(
            &self,
            _req: apis::crf::UpdateCrfItemRequest,
        ) -> Result<apis::crf::CrfItemView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: update_item is not configurable")
        }
        async fn delete_item(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: delete_item is not configurable")
        }
        async fn create_option(
            &self,
            _req: apis::crf::CreateCrfOptionRequest,
        ) -> Result<apis::crf::CrfOptionView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: create_option is not configurable")
        }
        async fn get_option_by_id(
            &self,
            _req: apis::crf::GetCrfOptionByIdRequest,
        ) -> Result<apis::crf::CrfOptionView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: get_option_by_id is not configurable")
        }
        async fn list_options_by_item(
            &self,
            _req: apis::crf::ListCrfOptionsByItemRequest,
        ) -> Result<Vec<apis::crf::CrfOptionView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: list_options_by_item is not configurable")
        }
        async fn update_option(
            &self,
            _req: apis::crf::UpdateCrfOptionRequest,
        ) -> Result<apis::crf::CrfOptionView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: update_option is not configurable")
        }
        async fn delete_option(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: delete_option is not configurable")
        }
        async fn create_unit(
            &self,
            _req: apis::crf::CreateCrfUnitRequest,
        ) -> Result<apis::crf::CrfUnitView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: create_unit is not configurable")
        }
        async fn get_unit_by_id(
            &self,
            _req: apis::crf::GetCrfUnitByIdRequest,
        ) -> Result<apis::crf::CrfUnitView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: get_unit_by_id is not configurable")
        }
        async fn list_units_by_item(
            &self,
            _req: apis::crf::ListCrfUnitsByItemRequest,
        ) -> Result<Vec<apis::crf::CrfUnitView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: list_units_by_item is not configurable")
        }
        async fn update_unit(
            &self,
            _req: apis::crf::UpdateCrfUnitRequest,
        ) -> Result<apis::crf::CrfUnitView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: update_unit is not configurable")
        }
        async fn delete_unit(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: delete_unit is not configurable")
        }
        async fn create_domain_annotation(
            &self,
            _req: apis::crf::CreateDomainAnnotationRequest,
        ) -> Result<apis::crf::DomainAnnotationView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: create_domain_annotation is not configurable")
        }
        async fn get_domain_annotation_by_id(
            &self,
            _req: apis::crf::GetDomainAnnotationByIdRequest,
        ) -> Result<apis::crf::DomainAnnotationView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: get_domain_annotation_by_id is not configurable")
        }
        async fn list_domain_annotations_by_form(
            &self,
            _req: apis::crf::ListDomainAnnotationsByFormRequest,
        ) -> Result<Vec<apis::crf::DomainAnnotationView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: list_domain_annotations_by_form is not configurable")
        }
        async fn update_domain_annotation(
            &self,
            _req: apis::crf::UpdateDomainAnnotationRequest,
        ) -> Result<apis::crf::DomainAnnotationView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: update_domain_annotation is not configurable")
        }
        async fn delete_domain_annotation(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: delete_domain_annotation is not configurable")
        }
        async fn create_annotation(
            &self,
            _req: apis::crf::CreateAnnotationRequest,
        ) -> Result<apis::crf::AnnotationView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: create_annotation is not configurable")
        }
        async fn get_annotation_by_id(
            &self,
            _req: apis::crf::GetAnnotationByIdRequest,
        ) -> Result<apis::crf::AnnotationView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: get_annotation_by_id is not configurable")
        }
        async fn list_annotations_by_form(
            &self,
            _req: apis::crf::ListAnnotationsByFormRequest,
        ) -> Result<Vec<apis::crf::AnnotationView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: list_annotations_by_form is not configurable")
        }
        async fn list_annotations_by_item(
            &self,
            _req: apis::crf::ListAnnotationsByItemRequest,
        ) -> Result<Vec<apis::crf::AnnotationView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: list_annotations_by_item is not configurable")
        }
        async fn list_annotations_by_option(
            &self,
            _req: apis::crf::ListAnnotationsByOptionRequest,
        ) -> Result<Vec<apis::crf::AnnotationView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: list_annotations_by_option is not configurable")
        }
        async fn list_annotations_by_unit(
            &self,
            _req: apis::crf::ListAnnotationsByUnitRequest,
        ) -> Result<Vec<apis::crf::AnnotationView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: list_annotations_by_unit is not configurable")
        }
        async fn update_annotation(
            &self,
            _req: apis::crf::UpdateAnnotationRequest,
        ) -> Result<apis::crf::AnnotationView, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: update_annotation is not configurable")
        }
        async fn delete_annotation(&self, _id: i64) -> Result<(), apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: delete_annotation is not configurable")
        }
        async fn search_forms_by_version(
            &self,
            _req: apis::crf::SearchCrfFormsByVersionRequest,
        ) -> Result<Vec<apis::crf::CrfFormView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: search_forms_by_version is not configurable")
        }
        async fn search_items_by_version(
            &self,
            _req: apis::crf::SearchCrfItemsByVersionRequest,
        ) -> Result<Vec<apis::crf::CrfItemView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: search_items_by_version is not configurable")
        }
        async fn search_options_by_version(
            &self,
            _req: apis::crf::SearchCrfOptionsByVersionRequest,
        ) -> Result<Vec<apis::crf::CrfOptionView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: search_options_by_version is not configurable")
        }
        async fn search_units_by_version(
            &self,
            _req: apis::crf::SearchCrfUnitsByVersionRequest,
        ) -> Result<Vec<apis::crf::CrfUnitView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: search_units_by_version is not configurable")
        }
        async fn search_domain_annotations_by_version(
            &self,
            _req: apis::crf::SearchDomainAnnotationsByVersionRequest,
        ) -> Result<Vec<apis::crf::DomainAnnotationView>, apis::crf::CrfApiError> {
            unimplemented!(
                "MockCrfService: search_domain_annotations_by_version is not configurable"
            )
        }
        async fn search_annotations_by_version(
            &self,
            _req: apis::crf::SearchAnnotationsByVersionRequest,
        ) -> Result<Vec<apis::crf::AnnotationView>, apis::crf::CrfApiError> {
            unimplemented!("MockCrfService: search_annotations_by_version is not configurable")
        }
    }

    /// Null auth service for tests that need an `AppState` but don't
    /// exercise the auth surface. [`verify`](apis::auth::AuthService::verify)
    /// accepts any non-empty bearer token and returns a fixed
    /// `AuthClaims` so bearer-auth gates fire for tests that need a
    /// logged-in identity. Every other method panics with
    /// `unimplemented!()`.
    #[derive(Clone)]
    pub(crate) struct NullAuthService;

    #[async_trait]
    impl apis::auth::AuthService for NullAuthService {
        async fn login_with_password(
            &self,
            _req: apis::auth::LoginWithPasswordRequest,
        ) -> Result<apis::auth::TokenPair, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn login_with_domain_user_info(
            &self,
            _req: apis::auth::LoginWithDomainUserInfoRequest,
        ) -> Result<apis::auth::TokenPair, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn verify(
            &self,
            req: apis::auth::VerifyRequest,
        ) -> Result<apis::auth::AuthClaims, apis::auth::AuthApiError> {
            if req.access_token.is_empty() {
                return Err(apis::auth::AuthApiError::Verification("empty token".into()));
            }
            Ok(apis::auth::AuthClaims {
                code: "test-user".into(),
                role: apis::user::Role::General,
                token_version: 0,
            })
        }
        async fn refresh(
            &self,
            _req: apis::auth::RefreshRequest,
        ) -> Result<apis::auth::RefreshResponse, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn find_user_credential_by_code(
            &self,
            _code: &str,
        ) -> Result<apis::auth::UserCredentialView, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn create_user_credential(
            &self,
            _req: apis::auth::CreateUserCredentialRequest,
        ) -> Result<apis::auth::UserCredentialView, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn update_user_credential(
            &self,
            _req: apis::auth::UpdateUserCredentialRequest,
        ) -> Result<apis::auth::UserCredentialView, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn remove_user_credential(
            &self,
            _code: &str,
        ) -> Result<apis::auth::RemoveUserCredentialResponse, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn logout(
            &self,
            _req: apis::auth::LogoutRequest,
        ) -> Result<apis::auth::LogoutResponse, apis::auth::AuthApiError> {
            unimplemented!()
        }
        async fn register_user(
            &self,
            _req: apis::auth::RegisterUserRequest,
        ) -> Result<apis::auth::RegisterUserResponse, apis::auth::AuthApiError> {
            unimplemented!()
        }
    }

    /// Null user service for tests that need an `AppState` but never
    /// exercise the user surface. Every method panics with
    /// `unimplemented!()`.
    #[derive(Clone)]
    pub(crate) struct NullUserService;

    #[async_trait]
    impl apis::user::UserService for NullUserService {
        async fn create(
            &self,
            _req: apis::user::CreateUserRequest,
        ) -> Result<apis::user::UserView, apis::user::UserApiError> {
            unimplemented!()
        }
        async fn get_by_id(
            &self,
            _id: i32,
        ) -> Result<apis::user::UserView, apis::user::UserApiError> {
            unimplemented!()
        }
        async fn get_by_code(
            &self,
            _code: &str,
        ) -> Result<apis::user::UserView, apis::user::UserApiError> {
            unimplemented!()
        }
        async fn list(&self) -> Result<Vec<apis::user::UserView>, apis::user::UserApiError> {
            unimplemented!()
        }
        async fn update(
            &self,
            _req: apis::user::UpdateUserRequest,
        ) -> Result<apis::user::UserView, apis::user::UserApiError> {
            unimplemented!()
        }
    }

    /// Null project service for tests that need an `AppState` but
    /// never exercise the project surface. Every method panics with
    /// `unimplemented!()`.
    #[derive(Clone)]
    pub(crate) struct NullProjectService;

    #[async_trait]
    impl apis::project::ProjectService for NullProjectService {
        async fn create_project(
            &self,
            _req: apis::project::CreateProjectRequest,
        ) -> Result<apis::project::ProjectView, apis::project::ProjectApiError> {
            unimplemented!()
        }
        async fn get_project_by_id(
            &self,
            _id: i32,
        ) -> Result<apis::project::ProjectView, apis::project::ProjectApiError> {
            unimplemented!()
        }
        async fn get_project_by_code(
            &self,
            _code: &str,
        ) -> Result<apis::project::ProjectView, apis::project::ProjectApiError> {
            unimplemented!()
        }
        async fn list_projects(
            &self,
        ) -> Result<Vec<apis::project::ProjectView>, apis::project::ProjectApiError> {
            unimplemented!()
        }
        async fn update_project(
            &self,
            _req: apis::project::UpdateProjectRequest,
        ) -> Result<apis::project::ProjectView, apis::project::ProjectApiError> {
            unimplemented!()
        }
        async fn create_project_branch(
            &self,
            _req: apis::project::CreateProjectBranchRequest,
        ) -> Result<apis::project::ProjectBranchView, apis::project::ProjectApiError> {
            unimplemented!()
        }
        async fn get_project_branch_by_id(
            &self,
            _id: i32,
        ) -> Result<apis::project::ProjectBranchView, apis::project::ProjectApiError> {
            unimplemented!()
        }
        async fn list_project_branches(
            &self,
            _project_id: i32,
        ) -> Result<Vec<apis::project::ProjectBranchView>, apis::project::ProjectApiError> {
            unimplemented!()
        }
        async fn update_project_branch(
            &self,
            _req: apis::project::UpdateProjectBranchRequest,
        ) -> Result<apis::project::ProjectBranchView, apis::project::ProjectApiError> {
            unimplemented!()
        }
    }

    /// A `ConversationService` for tests that need an `AppState` but
    /// never touch the agent endpoints. Every method is
    /// `unimplemented!()`, like the other null doubles in this module.
    #[derive(Clone)]
    pub(crate) struct NullAgentConversationService;

    #[async_trait]
    impl apis::agent::ConversationService for NullAgentConversationService {
        async fn list_conversations(
            &self,
            _actor: &apis::agent::Actor,
        ) -> Result<apis::agent::ConversationList, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn create_conversation(
            &self,
            _actor: &apis::agent::Actor,
            _req: apis::agent::CreateConversationRequest,
        ) -> Result<apis::agent::ConversationView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn get_conversation(
            &self,
            _actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
        ) -> Result<apis::agent::ConversationView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn delete_conversation(
            &self,
            _actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
        ) -> Result<(), apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn send_message(
            &self,
            _actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::SendMessageRequest,
        ) -> Result<apis::agent::TurnView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn record_reply(
            &self,
            _actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::RecordReplyRequest,
        ) -> Result<apis::agent::TurnView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn fork(
            &self,
            _actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::ForkRequest,
        ) -> Result<apis::agent::TurnView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn switch_branch(
            &self,
            _actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::SwitchBranchRequest,
        ) -> Result<(), apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn set_system_prompt(
            &self,
            _actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::SetSystemPromptRequest,
        ) -> Result<(), apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn create_summary(
            &self,
            _actor: &apis::agent::Actor,
            _conversation_id: uuid::Uuid,
            _req: apis::agent::CreateSummaryRequest,
        ) -> Result<apis::agent::SummaryView, apis::agent::AgentApiError> {
            unimplemented!()
        }
    }

    /// A `CredentialService` for tests that need an `AppState` but
    /// never touch the agent endpoints. Every method is
    /// `unimplemented!()`, like the other null doubles in this module.
    #[derive(Clone)]
    pub(crate) struct NullAgentCredentialService;

    #[async_trait]
    impl apis::agent::CredentialService for NullAgentCredentialService {
        async fn list_credentials(
            &self,
            _actor: &apis::agent::Actor,
        ) -> Result<apis::agent::CredentialList, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn get_credential(
            &self,
            _actor: &apis::agent::Actor,
            _credential_id: uuid::Uuid,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn get_active_credential(
            &self,
            _actor: &apis::agent::Actor,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn create_credential(
            &self,
            _actor: &apis::agent::Actor,
            _req: apis::agent::CreateCredentialRequest,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn update_credential(
            &self,
            _actor: &apis::agent::Actor,
            _credential_id: uuid::Uuid,
            _req: apis::agent::UpdateCredentialRequest,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn delete_credential(
            &self,
            _actor: &apis::agent::Actor,
            _credential_id: uuid::Uuid,
        ) -> Result<(), apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn activate_credential(
            &self,
            _actor: &apis::agent::Actor,
            _credential_id: uuid::Uuid,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn deactivate_credential(
            &self,
            _actor: &apis::agent::Actor,
            _credential_id: uuid::Uuid,
        ) -> Result<apis::agent::CredentialView, apis::agent::AgentApiError> {
            unimplemented!()
        }
    }

    /// A `CustomAgentService` for tests that need an `AppState` but
    /// never touch the custom agent endpoints. Every method is
    /// `unimplemented!()`, like the other null doubles in this module.
    #[derive(Clone)]
    pub(crate) struct NullAgentCustomAgentService;

    /// An `AgentMissionService` for tests that need an `AppState` but
    /// never touch the agent mission endpoints. Every method is
    /// `unimplemented!()`, like the other null doubles in this module.
    #[derive(Clone)]
    pub(crate) struct NullAgentMissionService;

    #[async_trait]
    impl apis::agent::AgentMissionService for NullAgentMissionService {
        async fn create_agent_mission(
            &self,
            _actor: &apis::agent::Actor,
            _req: apis::agent::CreateAgentMissionRequest,
        ) -> Result<apis::agent::AgentMissionView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn get_agent_mission(
            &self,
            _actor: &apis::agent::Actor,
            _agent_mission_id: uuid::Uuid,
        ) -> Result<apis::agent::AgentMissionView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn list_agent_missions(
            &self,
            _actor: &apis::agent::Actor,
            _req: apis::agent::ListAgentMissionsRequest,
        ) -> Result<Vec<apis::agent::AgentMissionView>, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn get_agent_mission_by_nature(
            &self,
            _actor: &apis::agent::Actor,
            _project_code: &str,
            _mission_kind: apis::agent::AgentMissionKind,
            _mission_code: &str,
        ) -> Result<apis::agent::AgentMissionView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn create_agent_mission_attempt(
            &self,
            _actor: &apis::agent::Actor,
            _req: apis::agent::CreateAgentMissionAttemptRequest,
        ) -> Result<apis::agent::AgentMissionAttemptView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn get_agent_mission_attempt(
            &self,
            _actor: &apis::agent::Actor,
            _attempt_id: uuid::Uuid,
        ) -> Result<apis::agent::AgentMissionAttemptView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn list_agent_mission_attempts(
            &self,
            _actor: &apis::agent::Actor,
            _agent_mission_id: uuid::Uuid,
        ) -> Result<Vec<apis::agent::AgentMissionAttemptView>, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn delete_agent_mission_attempt(
            &self,
            _actor: &apis::agent::Actor,
            _attempt_id: uuid::Uuid,
        ) -> Result<(), apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn update_agent_mission_summary(
            &self,
            _actor: &apis::agent::Actor,
            _agent_mission_id: uuid::Uuid,
            _req: apis::agent::UpdateAgentMissionSummaryRequest,
        ) -> Result<apis::agent::AgentMissionView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn delete_agent_mission(
            &self,
            _actor: &apis::agent::Actor,
            _agent_mission_id: uuid::Uuid,
        ) -> Result<(), apis::agent::AgentApiError> {
            unimplemented!()
        }
    }

    #[async_trait]
    impl apis::agent::CustomAgentService for NullAgentCustomAgentService {
        async fn list_custom_agents(
            &self,
            _actor: &apis::agent::Actor,
        ) -> Result<apis::agent::CustomAgentList, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn get_custom_agent(
            &self,
            _actor: &apis::agent::Actor,
            _code: &str,
        ) -> Result<apis::agent::CustomAgentView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn create_custom_agent(
            &self,
            _actor: &apis::agent::Actor,
            _req: apis::agent::CreateCustomAgentRequest,
        ) -> Result<apis::agent::CustomAgentView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn update_custom_agent(
            &self,
            _actor: &apis::agent::Actor,
            _code: &str,
            _req: apis::agent::UpdateCustomAgentRequest,
        ) -> Result<apis::agent::CustomAgentView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn delete_custom_agent(
            &self,
            _actor: &apis::agent::Actor,
            _code: &str,
        ) -> Result<(), apis::agent::AgentApiError> {
            unimplemented!()
        }
    }

    /// A `RegisteredToolService` for tests that need an `AppState` but
    /// never touch the tool register. Every method is
    /// `unimplemented!()`, like the other null doubles in this module.
    #[derive(Clone)]
    pub(crate) struct NullAgentRegisteredToolService;

    #[async_trait]
    impl apis::agent::RegisteredToolService for NullAgentRegisteredToolService {
        async fn list_registered_tools(
            &self,
            _actor: &apis::agent::Actor,
        ) -> Result<apis::agent::RegisteredToolList, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn get_registered_tool(
            &self,
            _actor: &apis::agent::Actor,
            _code: &str,
        ) -> Result<apis::agent::RegisteredToolView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn create_registered_tool(
            &self,
            _actor: &apis::agent::Actor,
            _req: apis::agent::CreateRegisteredToolRequest,
        ) -> Result<apis::agent::RegisteredToolView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn update_registered_tool(
            &self,
            _actor: &apis::agent::Actor,
            _code: &str,
            _req: apis::agent::UpdateRegisteredToolRequest,
        ) -> Result<apis::agent::RegisteredToolView, apis::agent::AgentApiError> {
            unimplemented!()
        }
        async fn delete_registered_tool(
            &self,
            _actor: &apis::agent::Actor,
            _code: &str,
        ) -> Result<(), apis::agent::AgentApiError> {
            unimplemented!()
        }
    }
}
