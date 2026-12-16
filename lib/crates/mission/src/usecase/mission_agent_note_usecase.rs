use apis::mission::Actor;

use crate::domain::{
    AssigneeRepository, DomainError, MissionAgentNoteNew, MissionAgentNoteRepository,
    MissionRepository, MissionRole, ProjectLookup,
};

use super::commands::CreateAgentNote;
use super::error::UsecaseError;
use super::views::{AgentNoteSummaryView, AgentNoteView};

pub struct MissionAgentNoteUsecaseConfig<M, A, P, N> {
    pub mission_repo: M,
    pub assignee_repo: A,
    pub project_lookup: P,
    pub note_repo: N,
}

pub struct MissionAgentNoteUsecase<M, A, P, N> {
    pub(crate) mission_repo: M,
    pub(crate) assignee_repo: A,
    pub(crate) project_lookup: P,
    pub(crate) note_repo: N,
}

impl<M, A, P, N> MissionAgentNoteUsecase<M, A, P, N>
where
    M: MissionRepository,
    A: AssigneeRepository,
    P: ProjectLookup,
    N: MissionAgentNoteRepository,
{
    pub fn new(config: MissionAgentNoteUsecaseConfig<M, A, P, N>) -> Self {
        Self {
            mission_repo: config.mission_repo,
            assignee_repo: config.assignee_repo,
            project_lookup: config.project_lookup,
            note_repo: config.note_repo,
        }
    }

    /// Authorisation shared by create / update / delete: project
    /// leader OR mission DEV assignee OR mission QC assignee.
    ///
    /// A note carries no review state of its own, so one tier is
    /// enough — anyone attached to the mission may correct it.
    async fn ensure_can_manage(
        &self,
        actor: &Actor,
        project_code: &str,
        mission_id: i64,
    ) -> Result<(), UsecaseError> {
        if self
            .project_lookup
            .is_leader(project_code, &actor.user_code)
            .await?
        {
            return Ok(());
        }
        for role in [MissionRole::Dev, MissionRole::Qc] {
            if self
                .assignee_repo
                .is_assignee(mission_id, &actor.user_code, role)
                .await?
            {
                return Ok(());
            }
        }
        Err(UsecaseError::Forbidden {
            user_code: actor.user_code.clone(),
            project_code: project_code.to_string(),
        })
    }

    /// The notes on a mission, oldest first. Reading is open to any
    /// authenticated user, so this carries no actor.
    pub async fn list_agent_notes_by_mission(
        &self,
        mission_id: i64,
    ) -> Result<Vec<AgentNoteSummaryView>, UsecaseError> {
        Ok(self
            .note_repo
            .list_by_mission(mission_id)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// One note in full, including its content. Reading is open to
    /// any authenticated user, so this carries no actor.
    pub async fn get_agent_note_by_id(&self, note_id: i64) -> Result<AgentNoteView, UsecaseError> {
        let note = self.note_repo.find_by_id(note_id).await?;
        Ok(note.into())
    }

    /// Record an agent's working note on a mission. The note names
    /// the conversation the agent worked in. That identifier is
    /// treated as opaque: it is not checked against the agent
    /// crate's conversations, and the conversation's owner is not
    /// resolved back onto the note.
    pub async fn create_agent_note(
        &self,
        actor: &Actor,
        input: CreateAgentNote,
    ) -> Result<AgentNoteView, UsecaseError> {
        // Empty content is rejected here so the repo's CHECK is a
        // safety net rather than the first line of defence.
        if input.content.trim().is_empty() {
            return Err(UsecaseError::Domain(DomainError::EmptyAgentNoteContent));
        }
        let mission = self.mission_repo.find_by_id(input.mission_id).await?;
        self.ensure_can_manage(actor, &mission.project_code, mission.id)
            .await?;
        let note = self
            .note_repo
            .create(MissionAgentNoteNew {
                mission_id: input.mission_id,
                conversation_id: input.conversation_id,
                content: input.content,
            })
            .await?;
        Ok(note.into())
    }

    /// Replace a note's content. The conversation the note names and
    /// the owning mission are left as they are — the link is a fact
    /// about the moment the note was written.
    pub async fn update_agent_note(
        &self,
        actor: &Actor,
        note_id: i64,
        content: String,
    ) -> Result<AgentNoteView, UsecaseError> {
        if content.trim().is_empty() {
            return Err(UsecaseError::Domain(DomainError::EmptyAgentNoteContent));
        }
        let note = self.note_repo.find_by_id(note_id).await?;
        let mission = self.mission_repo.find_by_id(note.mission_id).await?;
        self.ensure_can_manage(actor, &mission.project_code, mission.id)
            .await?;
        let note = self.note_repo.update_content(note_id, content).await?;
        Ok(note.into())
    }

    /// Hard delete a note.
    pub async fn delete_agent_note(&self, actor: &Actor, note_id: i64) -> Result<(), UsecaseError> {
        let note = self.note_repo.find_by_id(note_id).await?;
        let mission = self.mission_repo.find_by_id(note.mission_id).await?;
        self.ensure_can_manage(actor, &mission.project_code, mission.id)
            .await?;
        self.note_repo.delete(note_id).await?;
        Ok(())
    }
}
