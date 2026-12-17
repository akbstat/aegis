use async_trait::async_trait;

use apis::mission::{
    Actor, AgentNoteSummaryView as ApiAgentNoteSummaryView, AgentNoteView as ApiAgentNoteView,
    AppendCommentRequest, AssigneeData, AssigneeView as ApiAssigneeView,
    BatchCreateMissionsRequest, CloseIssueRequest, CreateAgentNoteRequest, CreateIssueRequest,
    CreateMissionRequest, IssueCommentView as ApiIssueCommentView, IssueState as ApiIssueState,
    IssueView as ApiIssueView, ListAgentNotesByMissionRequest, ListIssuesByMissionRequest,
    ListMissionsByProjectRequest, ListMissionsByUserRequest, MissionApiError,
    MissionKind as ApiKind, MissionRole as ApiRole, MissionService, MissionView as ApiMissionView,
    ReopenIssueRequest, UpdateAgentNoteRequest, UpdateIssueDescriptionRequest,
};

use crate::domain::{
    AssigneeRepository, DomainError, MissionAgentNoteRepository, MissionIssueRepository,
    MissionRepository, ProjectLookup, UserLookup,
};
use crate::usecase::{
    AssigneeData as UcAssigneeData, BatchCreateMissions as UcBatchCreateMissions,
    CreateAgentNote as UcCreateAgentNote, CreateIssue as UcCreateIssue,
    CreateMission as UcCreateMission, MissionAgentNoteUsecase, MissionIssueUsecase, MissionUsecase,
    UsecaseError,
};

use crate::usecase::AgentNoteSummaryView as UcAgentNoteSummaryView;
use crate::usecase::AgentNoteView as UcAgentNoteView;
use crate::usecase::AssigneeView as UcAssigneeView;
use crate::usecase::IssueCommentView as UcIssueCommentView;
use crate::usecase::IssueView as UcIssueView;
use crate::usecase::MissionView as UcMissionView;
use crate::usecase::{
    MissionAgentNoteUsecaseConfig, MissionIssueUsecaseConfig, MissionUsecaseConfig,
};

pub struct MissionServiceImpl<M, A, P, U, I, N> {
    usecase: MissionUsecase<M, A, P, U>,
    issue_usecase: MissionIssueUsecase<M, A, P, I>,
    agent_note_usecase: MissionAgentNoteUsecase<M, A, P, N>,
}

impl<M, A, P, U, I, N> MissionServiceImpl<M, A, P, U, I, N>
where
    M: MissionRepository,
    A: AssigneeRepository,
    P: ProjectLookup,
    U: UserLookup,
    I: MissionIssueRepository,
    N: MissionAgentNoteRepository,
{
    pub fn from_usecase(
        usecase: MissionUsecase<M, A, P, U>,
        issue_usecase: MissionIssueUsecase<M, A, P, I>,
        agent_note_usecase: MissionAgentNoteUsecase<M, A, P, N>,
    ) -> Self {
        Self {
            usecase,
            issue_usecase,
            agent_note_usecase,
        }
    }

    /// Convenience constructor: builds the three usecases from the
    /// six backing pieces and returns a single facade. Mirrors
    /// the legacy `from_repos(mission_repo, assignee_repo,
    /// projects, users)` so the server wiring stays a one-liner.
    pub fn from_repos(
        mission_repo: std::sync::Arc<M>,
        assignee_repo: std::sync::Arc<A>,
        projects: std::sync::Arc<P>,
        users: std::sync::Arc<U>,
        issue_repo: std::sync::Arc<I>,
        agent_note_repo: std::sync::Arc<N>,
    ) -> Self
    where
        M: Clone,
        A: Clone,
        P: Clone,
        U: Clone,
        I: Clone,
        N: Clone,
    {
        let mission_usecase = MissionUsecase::new(MissionUsecaseConfig {
            mission_repo: (*mission_repo).clone(),
            assignee_repo: (*assignee_repo).clone(),
            project_lookup: (*projects).clone(),
            user_lookup: (*users).clone(),
        });
        let issue_usecase = MissionIssueUsecase::new(MissionIssueUsecaseConfig {
            mission_repo: (*mission_repo).clone(),
            assignee_repo: (*assignee_repo).clone(),
            project_lookup: (*projects).clone(),
            issue_repo: (*issue_repo).clone(),
        });
        let agent_note_usecase = MissionAgentNoteUsecase::new(MissionAgentNoteUsecaseConfig {
            mission_repo: (*mission_repo).clone(),
            assignee_repo: (*assignee_repo).clone(),
            project_lookup: (*projects).clone(),
            note_repo: (*agent_note_repo).clone(),
        });
        Self::from_usecase(mission_usecase, issue_usecase, agent_note_usecase)
    }
}

#[async_trait]
impl<M, A, P, U, I, N> MissionService for MissionServiceImpl<M, A, P, U, I, N>
where
    M: MissionRepository + 'static,
    A: AssigneeRepository + 'static,
    P: ProjectLookup + 'static,
    U: UserLookup + 'static,
    I: MissionIssueRepository + 'static,
    N: MissionAgentNoteRepository + 'static,
{
    async fn create_mission(
        &self,
        actor: &Actor,
        req: CreateMissionRequest,
    ) -> Result<ApiMissionView, MissionApiError> {
        self.usecase
            .create_mission(
                actor,
                UcCreateMission {
                    project_code: req.project_code,
                    mission_kind: req.mission_kind.into(),
                    mission_code: req.mission_code,
                    assignees: req
                        .assignees
                        .into_iter()
                        .map(|a| UcAssigneeData {
                            user_code: a.user_code,
                            role: a.role.into(),
                        })
                        .collect(),
                },
            )
            .await
            .map(into_api_mission)
            .map_err(map_error)
    }

    async fn batch_create_missions(
        &self,
        actor: &Actor,
        req: BatchCreateMissionsRequest,
    ) -> Result<Vec<ApiMissionView>, MissionApiError> {
        self.usecase
            .batch_create_missions(
                actor,
                UcBatchCreateMissions {
                    project_code: req.project_code,
                    mission_kind: req.mission_kind.into(),
                    mission_codes: req.mission_codes,
                },
            )
            .await
            .map(|v| v.into_iter().map(into_api_mission).collect())
            .map_err(map_error)
    }

    async fn get_mission_by_id(&self, id: i64) -> Result<ApiMissionView, MissionApiError> {
        self.usecase
            .get_mission_by_id(id)
            .await
            .map(into_api_mission)
            .map_err(map_error)
    }

    async fn list_missions_by_project(
        &self,
        req: ListMissionsByProjectRequest,
    ) -> Result<Vec<ApiMissionView>, MissionApiError> {
        self.usecase
            .list_missions_by_project(&req.project_code, req.kind.map(Into::into))
            .await
            .map(|v| v.into_iter().map(into_api_mission).collect())
            .map_err(map_error)
    }

    async fn list_missions_by_user(
        &self,
        req: ListMissionsByUserRequest,
    ) -> Result<Vec<ApiMissionView>, MissionApiError> {
        self.usecase
            .list_missions_by_user(&req.user_code)
            .await
            .map(|v| v.into_iter().map(into_api_mission).collect())
            .map_err(map_error)
    }

    async fn delete_mission(&self, actor: &Actor, id: i64) -> Result<(), MissionApiError> {
        self.usecase
            .delete_mission(actor, id)
            .await
            .map_err(map_error)
    }

    async fn add_assignee(
        &self,
        actor: &Actor,
        mission_id: i64,
        data: AssigneeData,
    ) -> Result<ApiAssigneeView, MissionApiError> {
        self.usecase
            .add_assignee(
                actor,
                mission_id,
                UcAssigneeData {
                    user_code: data.user_code,
                    role: data.role.into(),
                },
            )
            .await
            .map(into_api_assignee)
            .map_err(map_error)
    }

    async fn remove_assignee(
        &self,
        actor: &Actor,
        mission_id: i64,
        assignee_id: i64,
    ) -> Result<(), MissionApiError> {
        self.usecase
            .remove_assignee(actor, mission_id, assignee_id)
            .await
            .map_err(map_error)
    }

    async fn list_issues_by_mission(
        &self,
        req: ListIssuesByMissionRequest,
    ) -> Result<Vec<ApiIssueView>, MissionApiError> {
        self.issue_usecase
            .list_issues_by_mission(req.mission_id, req.state.map(Into::into))
            .await
            .map(|v| v.into_iter().map(into_api_issue).collect())
            .map_err(map_error)
    }

    async fn create_issue(
        &self,
        actor: &Actor,
        req: CreateIssueRequest,
    ) -> Result<ApiIssueView, MissionApiError> {
        self.issue_usecase
            .create_issue(
                actor,
                UcCreateIssue {
                    mission_id: req.mission_id,
                    target_item: req.target_item,
                    description: req.description,
                },
            )
            .await
            .map(into_api_issue)
            .map_err(map_error)
    }

    async fn close_issue(
        &self,
        actor: &Actor,
        _req: CloseIssueRequest,
        issue_id: i64,
    ) -> Result<ApiIssueView, MissionApiError> {
        self.issue_usecase
            .close_issue(actor, issue_id)
            .await
            .map(into_api_issue)
            .map_err(map_error)
    }

    async fn reopen_issue(
        &self,
        actor: &Actor,
        _req: ReopenIssueRequest,
        issue_id: i64,
    ) -> Result<ApiIssueView, MissionApiError> {
        self.issue_usecase
            .reopen_issue(actor, issue_id)
            .await
            .map(into_api_issue)
            .map_err(map_error)
    }

    async fn update_issue_description(
        &self,
        actor: &Actor,
        issue_id: i64,
        req: UpdateIssueDescriptionRequest,
    ) -> Result<ApiIssueView, MissionApiError> {
        self.issue_usecase
            .update_issue_description(actor, issue_id, req.description)
            .await
            .map(into_api_issue)
            .map_err(map_error)
    }

    async fn append_comment(
        &self,
        actor: &Actor,
        issue_id: i64,
        req: AppendCommentRequest,
    ) -> Result<ApiIssueView, MissionApiError> {
        self.issue_usecase
            .append_comment(actor, issue_id, req.content)
            .await
            .map(into_api_issue)
            .map_err(map_error)
    }

    async fn list_agent_notes_by_mission(
        &self,
        req: ListAgentNotesByMissionRequest,
    ) -> Result<Vec<ApiAgentNoteSummaryView>, MissionApiError> {
        self.agent_note_usecase
            .list_agent_notes_by_mission(req.mission_id)
            .await
            .map(|v| v.into_iter().map(into_api_agent_note_summary).collect())
            .map_err(map_error)
    }

    async fn get_agent_note_by_id(
        &self,
        note_id: i64,
    ) -> Result<ApiAgentNoteView, MissionApiError> {
        self.agent_note_usecase
            .get_agent_note_by_id(note_id)
            .await
            .map(into_api_agent_note)
            .map_err(map_error)
    }

    async fn create_agent_note(
        &self,
        actor: &Actor,
        req: CreateAgentNoteRequest,
    ) -> Result<ApiAgentNoteView, MissionApiError> {
        self.agent_note_usecase
            .create_agent_note(
                actor,
                UcCreateAgentNote {
                    mission_id: req.mission_id,
                    conversation_id: req.conversation_id,
                    content: req.content,
                },
            )
            .await
            .map(into_api_agent_note)
            .map_err(map_error)
    }

    async fn update_agent_note(
        &self,
        actor: &Actor,
        note_id: i64,
        req: UpdateAgentNoteRequest,
    ) -> Result<ApiAgentNoteView, MissionApiError> {
        self.agent_note_usecase
            .update_agent_note(actor, note_id, req.content)
            .await
            .map(into_api_agent_note)
            .map_err(map_error)
    }

    async fn delete_agent_note(&self, actor: &Actor, note_id: i64) -> Result<(), MissionApiError> {
        self.agent_note_usecase
            .delete_agent_note(actor, note_id)
            .await
            .map_err(map_error)
    }
}

// ---- apis <-> domain enum bridges ----

impl From<ApiKind> for crate::domain::MissionKind {
    fn from(k: ApiKind) -> Self {
        match k {
            ApiKind::Crf => crate::domain::MissionKind::Crf,
            ApiKind::Sdtm => crate::domain::MissionKind::Sdtm,
            ApiKind::Adam => crate::domain::MissionKind::Adam,
            ApiKind::Tfl => crate::domain::MissionKind::Tfl,
        }
    }
}

impl From<crate::domain::MissionKind> for ApiKind {
    fn from(k: crate::domain::MissionKind) -> Self {
        match k {
            crate::domain::MissionKind::Crf => ApiKind::Crf,
            crate::domain::MissionKind::Sdtm => ApiKind::Sdtm,
            crate::domain::MissionKind::Adam => ApiKind::Adam,
            crate::domain::MissionKind::Tfl => ApiKind::Tfl,
        }
    }
}

impl From<ApiRole> for crate::domain::MissionRole {
    fn from(r: ApiRole) -> Self {
        match r {
            ApiRole::Dev => crate::domain::MissionRole::Dev,
            ApiRole::Qc => crate::domain::MissionRole::Qc,
        }
    }
}

impl From<crate::domain::MissionRole> for ApiRole {
    fn from(r: crate::domain::MissionRole) -> Self {
        match r {
            crate::domain::MissionRole::Dev => ApiRole::Dev,
            crate::domain::MissionRole::Qc => ApiRole::Qc,
        }
    }
}

impl From<ApiIssueState> for crate::domain::IssueState {
    fn from(s: ApiIssueState) -> Self {
        match s {
            ApiIssueState::Opened => crate::domain::IssueState::Opened,
            ApiIssueState::Closed => crate::domain::IssueState::Closed,
        }
    }
}

impl From<crate::domain::IssueState> for ApiIssueState {
    fn from(s: crate::domain::IssueState) -> Self {
        match s {
            crate::domain::IssueState::Opened => ApiIssueState::Opened,
            crate::domain::IssueState::Closed => ApiIssueState::Closed,
        }
    }
}

// ---- view bridges ----

fn into_api_mission(m: UcMissionView) -> ApiMissionView {
    ApiMissionView {
        id: m.id,
        project_code: m.project_code,
        mission_kind: m.mission_kind.into(),
        mission_code: m.mission_code,
        assignees: m.assignees.into_iter().map(into_api_assignee).collect(),
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn into_api_assignee(a: UcAssigneeView) -> ApiAssigneeView {
    ApiAssigneeView {
        id: a.id,
        user_code: a.user_code,
        role: a.role.into(),
        created_at: a.created_at,
        updated_at: a.updated_at,
    }
}

fn into_api_issue(i: UcIssueView) -> ApiIssueView {
    ApiIssueView {
        id: i.id,
        mission_id: i.mission_id,
        target_item: i.target_item,
        issuer: i.issuer,
        description: i.description,
        state: i.state.into(),
        comments: i.comments.into_iter().map(into_api_issue_comment).collect(),
        created_at: i.created_at,
        updated_at: i.updated_at,
    }
}

fn into_api_issue_comment(c: UcIssueCommentView) -> ApiIssueCommentView {
    ApiIssueCommentView {
        user: c.user,
        content: c.content,
        created_at: c.created_at,
    }
}

fn into_api_agent_note_summary(n: UcAgentNoteSummaryView) -> ApiAgentNoteSummaryView {
    ApiAgentNoteSummaryView {
        id: n.id,
        mission_id: n.mission_id,
        conversation_id: n.conversation_id,
        created_at: n.created_at,
        updated_at: n.updated_at,
    }
}

fn into_api_agent_note(n: UcAgentNoteView) -> ApiAgentNoteView {
    ApiAgentNoteView {
        id: n.id,
        mission_id: n.mission_id,
        conversation_id: n.conversation_id,
        content: n.content,
        created_at: n.created_at,
        updated_at: n.updated_at,
    }
}

fn map_error(e: UsecaseError) -> MissionApiError {
    match e {
        UsecaseError::Forbidden {
            user_code,
            project_code,
        } => MissionApiError::Forbidden {
            user_code,
            project_code,
        },
        UsecaseError::Domain(d) => match d {
            DomainError::EmptyMissionCode
            | DomainError::EmptyMissionCodeAtPosition(_)
            | DomainError::EmptyMissionBatch
            | DomainError::EmptyUserCode
            | DomainError::UnknownMissionKind(_)
            | DomainError::UnknownMissionRole(_) => MissionApiError::Validation(d.to_string()),
            DomainError::NotFound => MissionApiError::NotFound,
            DomainError::AssigneeNotFound => MissionApiError::AssigneeNotFound,
            DomainError::MissionIssueNotFound => MissionApiError::IssueNotFound,
            DomainError::ProjectNotFound(c) => MissionApiError::ProjectNotFound(c),
            DomainError::UserNotFound(c) => MissionApiError::UserNotFound(c),
            DomainError::DuplicateMission {
                project_code,
                mission_kind,
                mission_code,
            } => MissionApiError::DuplicateMission {
                project_code,
                mission_kind: mission_kind.into(),
                mission_code,
            },
            DomainError::DuplicateAssignee {
                mission_id,
                user_code,
                role,
            } => MissionApiError::DuplicateAssignee {
                mission_id,
                user_code,
                role: role.into(),
            },
            DomainError::EmptyIssueDescription
            | DomainError::EmptyIssueIssuer
            | DomainError::EmptyCommentContent => MissionApiError::Validation(d.to_string()),
            DomainError::EmptyAgentNoteContent => MissionApiError::Validation(d.to_string()),
            DomainError::AgentNoteNotFound => MissionApiError::AgentNoteNotFound,
            DomainError::Repository(s) => MissionApiError::Repository(s),
        },
    }
}
