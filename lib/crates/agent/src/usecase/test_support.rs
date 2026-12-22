//! Shared test doubles for the agent crate's in-memory ports.
//!
//! The fakes live here rather than in one test module so that both
//! the usecase tests and the facade tests can drive the same
//! implementations.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use apis::agent::Actor;
use apis::user::Role;
use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use uuid::Uuid;

use crate::domain::{
    AgentMission, AgentMissionAttempt, AgentMissionAttemptRepository, AgentMissionKind,
    AgentMissionRepository, Conversation, ConversationRepository, Credential, CredentialRepository,
    CredentialUpdate, CustomAgent, CustomAgentRepository, CustomAgentUpdate, DomainError,
    NewAgentMission, NewAgentMissionAttempt, NewAgentTurn, NewBatchedAgentMission, NewConversation,
    NewCredential, NewCustomAgent, NewForkedTurn, NewRegisteredTool, NewSummary, NewUserTurn, Part,
    PartKind, ProjectLookup, RegisteredTool, RegisteredToolRepository, RegisteredToolUpdate,
    Summary, Turn, TurnRole, branch_text,
};
use crate::usecase::{
    AgentMissionUsecase, ConversationUsecase, CredentialUsecase, CustomAgentUsecase,
    RegisteredToolUsecase,
};

// ---- fixtures -------------------------------------------------------------

pub(crate) fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
}

pub(crate) fn actor(user_code: &str, role: Role) -> Actor {
    Actor {
        user_code: user_code.to_string(),
        role,
    }
}

pub(crate) fn root() -> Actor {
    actor("root1", Role::Root)
}

pub(crate) fn admin() -> Actor {
    actor("admin1", Role::Admin)
}

pub(crate) fn general() -> Actor {
    actor("user1", Role::General)
}

// ---- in-memory fakes ------------------------------------------------------

/// Everything the fakes store. One lock, so no ordering discipline
/// is needed between the conversations, the turns and the summaries.
#[derive(Default)]
pub(crate) struct Store {
    pub(crate) conversations: Vec<Conversation>,
    pub(crate) turns: Vec<Turn>,
    pub(crate) summaries: Vec<Summary>,
    pub(crate) credentials: Vec<Credential>,
    pub(crate) custom_agents: Vec<CustomAgent>,
    pub(crate) registered_tools: Vec<RegisteredTool>,
    pub(crate) agent_missions: Vec<AgentMission>,
    pub(crate) agent_mission_attempts: Vec<AgentMissionAttempt>,
}

/// The in-memory conversation store.
#[derive(Clone, Default)]
pub(crate) struct FakeConversations {
    pub(crate) store: Arc<Mutex<Store>>,
}

impl FakeConversations {
    /// Seed a conversation with its system turn, without going through
    /// the usecase. Returns the conversation and its system turn.
    pub(crate) fn seed(&self, owner_code: &str, prompt: &str) -> (Uuid, Uuid) {
        let mut store = self.store.lock().unwrap();
        let conversation_id = Uuid::new_v4();
        let system_turn_id = Uuid::new_v4();
        let conversation = Conversation::for_repository(
            conversation_id,
            owner_code.to_string(),
            "New conversation".to_string(),
            Some(system_turn_id),
            now(),
            now(),
        );
        let mut system_turn = Turn::for_repository(
            system_turn_id,
            conversation_id,
            None,
            TurnRole::System,
            now(),
            Vec::new(),
        );
        system_turn.parts.push(Part::for_repository(
            Uuid::new_v4(),
            0,
            PartKind::Text,
            Some(prompt.to_string()),
            None,
        ));
        store.conversations.push(conversation);
        store.turns.push(system_turn);
        (conversation_id, system_turn_id)
    }

    /// The turns of a conversation, in insertion order.
    pub(crate) fn turns_of(&self, conversation_id: Uuid) -> Vec<Turn> {
        let store = self.store.lock().unwrap();
        store
            .turns
            .iter()
            .filter(|turn| turn.conversation_id == conversation_id)
            .cloned()
            .collect()
    }
}

#[async_trait]
impl ConversationRepository for FakeConversations {
    async fn create_conversation(
        &self,
        input: NewConversation,
    ) -> Result<Conversation, DomainError> {
        let mut store = self.store.lock().unwrap();
        let conversation = Conversation::for_repository(
            input.id,
            input.owner_code,
            input.title,
            Some(input.system_turn_id),
            input.created_at,
            input.created_at,
        );
        let mut system_turn = Turn::for_repository(
            input.system_turn_id,
            input.id,
            None,
            TurnRole::System,
            input.created_at,
            Vec::new(),
        );
        system_turn.parts.push(Part::for_repository(
            Uuid::new_v4(),
            0,
            PartKind::Text,
            Some(input.system_prompt),
            None,
        ));
        store.conversations.push(conversation.clone());
        store.turns.push(system_turn);
        Ok(conversation)
    }

    async fn append_user_turn(&self, input: NewUserTurn) -> Result<Turn, DomainError> {
        let mut store = self.store.lock().unwrap();
        let mut turn = Turn::for_repository(
            input.id,
            input.conversation_id,
            Some(input.parent_turn_id),
            TurnRole::User,
            input.created_at,
            Vec::new(),
        );
        turn.parts.push(Part::for_repository(
            Uuid::new_v4(),
            0,
            PartKind::Text,
            Some(input.text),
            None,
        ));
        store.turns.push(turn.clone());
        if let Some(conversation) = store
            .conversations
            .iter_mut()
            .find(|c| c.id == input.conversation_id)
        {
            conversation.current_leaf_turn_id = Some(input.id);
            conversation.updated_at = input.created_at;
            if let Some(title) = input.title {
                conversation.title = title;
            }
        }
        Ok(turn)
    }

    async fn append_agent_turn(&self, input: NewAgentTurn) -> Result<Turn, DomainError> {
        let mut store = self.store.lock().unwrap();
        let parts = input
            .parts
            .into_iter()
            .map(|part| {
                Part::for_repository(part.id, part.ordinal, part.kind, part.text, part.data)
            })
            .collect();
        let turn = Turn::for_repository(
            input.id,
            input.conversation_id,
            Some(input.parent_turn_id),
            TurnRole::Agent,
            input.created_at,
            parts,
        );
        store.turns.push(turn.clone());
        if let Some(conversation) = store
            .conversations
            .iter_mut()
            .find(|c| c.id == input.conversation_id)
        {
            conversation.current_leaf_turn_id = Some(input.id);
            conversation.updated_at = input.created_at;
        }
        Ok(turn)
    }

    async fn append_forked_turn(&self, input: NewForkedTurn) -> Result<Turn, DomainError> {
        let mut store = self.store.lock().unwrap();
        let mut turn = Turn::for_repository(
            input.id,
            input.conversation_id,
            Some(input.parent_turn_id),
            TurnRole::User,
            input.created_at,
            Vec::new(),
        );
        turn.parts.push(Part::for_repository(
            Uuid::new_v4(),
            0,
            PartKind::Text,
            Some(input.text),
            None,
        ));
        store.turns.push(turn.clone());
        if let Some(conversation) = store
            .conversations
            .iter_mut()
            .find(|c| c.id == input.conversation_id)
        {
            conversation.current_leaf_turn_id = Some(input.id);
            conversation.updated_at = input.created_at;
        }
        Ok(turn)
    }

    async fn set_active_leaf(
        &self,
        conversation_id: Uuid,
        leaf_turn_id: Uuid,
    ) -> Result<(), DomainError> {
        let mut store = self.store.lock().unwrap();
        if let Some(conversation) = store
            .conversations
            .iter_mut()
            .find(|c| c.id == conversation_id)
        {
            conversation.current_leaf_turn_id = Some(leaf_turn_id);
            conversation.updated_at = Utc::now();
        }
        Ok(())
    }

    async fn set_system_prompt(
        &self,
        conversation_id: Uuid,
        prompt: &str,
    ) -> Result<(), DomainError> {
        let mut store = self.store.lock().unwrap();
        let system_turn_id = store
            .turns
            .iter()
            .find(|turn| turn.conversation_id == conversation_id && turn.role == TurnRole::System)
            .map(|turn| turn.id)
            .ok_or(DomainError::TurnNotFound)?;
        if let Some(turn) = store
            .turns
            .iter_mut()
            .find(|turn| turn.id == system_turn_id)
        {
            turn.parts.clear();
            turn.parts.push(Part::for_repository(
                Uuid::new_v4(),
                0,
                PartKind::Text,
                Some(prompt.to_string()),
                None,
            ));
        }
        Ok(())
    }

    async fn insert_summary(&self, input: NewSummary) -> Result<Summary, DomainError> {
        let mut store = self.store.lock().unwrap();
        if store.summaries.iter().any(|s| {
            s.conversation_id == input.conversation_id && s.upto_turn_id == input.upto_turn_id
        }) {
            return Err(DomainError::DuplicateSummary);
        }
        let summary = Summary::for_repository(
            input.id,
            input.conversation_id,
            input.upto_turn_id,
            input.text,
            input.created_at,
        );
        store.summaries.push(summary.clone());
        Ok(summary)
    }

    async fn delete_conversation(&self, conversation_id: Uuid) -> Result<(), DomainError> {
        let mut store = self.store.lock().unwrap();
        store.conversations.retain(|c| c.id != conversation_id);
        store.turns.retain(|t| t.conversation_id != conversation_id);
        store
            .summaries
            .retain(|s| s.conversation_id != conversation_id);
        Ok(())
    }

    async fn find_conversation(&self, conversation_id: Uuid) -> Result<Conversation, DomainError> {
        let store = self.store.lock().unwrap();
        store
            .conversations
            .iter()
            .find(|c| c.id == conversation_id)
            .cloned()
            .ok_or(DomainError::ConversationNotFound)
    }

    async fn find_conversation_for_owner(
        &self,
        conversation_id: Uuid,
        owner_code: &str,
    ) -> Result<Conversation, DomainError> {
        let store = self.store.lock().unwrap();
        store
            .conversations
            .iter()
            .find(|c| c.id == conversation_id && c.owner_code == owner_code)
            .cloned()
            // A conversation belonging to someone else is not found,
            // not forbidden.
            .ok_or(DomainError::ConversationNotFound)
    }

    async fn list_conversations(&self, owner_code: &str) -> Result<Vec<Conversation>, DomainError> {
        let store = self.store.lock().unwrap();
        let mut conversations: Vec<Conversation> = store
            .conversations
            .iter()
            .filter(|c| c.owner_code == owner_code)
            .cloned()
            .collect();
        conversations.sort_by_key(|c| std::cmp::Reverse(c.updated_at));
        Ok(conversations)
    }

    async fn list_branch_texts(
        &self,
        owner_code: &str,
    ) -> Result<Vec<(Uuid, Option<String>)>, DomainError> {
        let store = self.store.lock().unwrap();
        let mut out = Vec::new();
        for conversation in store
            .conversations
            .iter()
            .filter(|c| c.owner_code == owner_code)
        {
            let own: Vec<Turn> = store
                .turns
                .iter()
                .filter(|turn| turn.conversation_id == conversation.id)
                .cloned()
                .collect();
            let text = branch_text(&own, conversation.current_leaf_turn_id).map(str::to_string);
            out.push((conversation.id, text));
        }
        Ok(out)
    }

    async fn list_turns(&self, conversation_id: Uuid) -> Result<Vec<Turn>, DomainError> {
        let store = self.store.lock().unwrap();
        Ok(store
            .turns
            .iter()
            .filter(|turn| turn.conversation_id == conversation_id)
            .cloned()
            .collect())
    }

    async fn find_turn(&self, turn_id: Uuid) -> Result<Turn, DomainError> {
        let store = self.store.lock().unwrap();
        store
            .turns
            .iter()
            .find(|turn| turn.id == turn_id)
            .cloned()
            .ok_or(DomainError::TurnNotFound)
    }

    async fn list_summaries(&self, conversation_id: Uuid) -> Result<Vec<Summary>, DomainError> {
        let store = self.store.lock().unwrap();
        Ok(store
            .summaries
            .iter()
            .filter(|summary| summary.conversation_id == conversation_id)
            .cloned()
            .collect())
    }
}

/// The in-memory credential store.
#[derive(Clone, Default)]
pub(crate) struct FakeCredentials {
    pub(crate) store: Arc<Mutex<Store>>,
}

impl FakeCredentials {
    /// The model the application is using, if there is one.
    pub(crate) fn active_model(&self) -> Option<String> {
        let store = self.store.lock().unwrap();
        store
            .credentials
            .iter()
            .find(|c| c.is_active)
            .map(|c| c.model_id.clone())
    }
}

#[async_trait]
impl CredentialRepository for FakeCredentials {
    async fn create(&self, input: NewCredential) -> Result<Credential, DomainError> {
        let mut store = self.store.lock().unwrap();
        if store.credentials.iter().any(|c| c.name == input.name) {
            return Err(DomainError::DuplicateName(input.name));
        }
        let credential = Credential::for_repository(
            input.id,
            input.name,
            input.base_url,
            input.api_key,
            input.model_id,
            input.context_window,
            false,
            input.created_at,
            input.created_at,
        );
        store.credentials.push(credential.clone());
        Ok(credential)
    }

    async fn find(&self, credential_id: Uuid) -> Result<Credential, DomainError> {
        let store = self.store.lock().unwrap();
        store
            .credentials
            .iter()
            .find(|c| c.id == credential_id)
            .cloned()
            .ok_or(DomainError::CredentialNotFound)
    }

    async fn list(&self) -> Result<Vec<Credential>, DomainError> {
        let store = self.store.lock().unwrap();
        Ok(store.credentials.clone())
    }

    async fn find_active(&self) -> Result<Option<Credential>, DomainError> {
        let store = self.store.lock().unwrap();
        Ok(store.credentials.iter().find(|c| c.is_active).cloned())
    }

    async fn active_model_id(&self) -> Result<Option<String>, DomainError> {
        Ok(self.active_model())
    }

    async fn update(&self, input: CredentialUpdate) -> Result<Credential, DomainError> {
        let mut store = self.store.lock().unwrap();
        let credential = store
            .credentials
            .iter_mut()
            .find(|c| c.id == input.id)
            .ok_or(DomainError::CredentialNotFound)?;
        if let Some(name) = input.name {
            credential.name = name;
        }
        if let Some(base_url) = input.base_url {
            credential.base_url = base_url;
        }
        if let Some(api_key) = input.api_key {
            credential.api_key = api_key;
        }
        if let Some(model_id) = input.model_id {
            credential.model_id = model_id;
        }
        if let Some(context_window) = input.context_window {
            credential.context_window = context_window;
        }
        credential.updated_at = Utc::now();
        Ok(credential.clone())
    }

    async fn delete(&self, credential_id: Uuid) -> Result<(), DomainError> {
        let mut store = self.store.lock().unwrap();
        store.credentials.retain(|c| c.id != credential_id);
        Ok(())
    }

    async fn activate(&self, credential_id: Uuid) -> Result<Credential, DomainError> {
        let mut store = self.store.lock().unwrap();
        if !store.credentials.iter().any(|c| c.id == credential_id) {
            return Err(DomainError::CredentialNotFound);
        }
        for credential in store.credentials.iter_mut() {
            credential.is_active = credential.id == credential_id;
        }
        Ok(store
            .credentials
            .iter()
            .find(|c| c.id == credential_id)
            .cloned()
            .expect("the credential was just found"))
    }

    async fn deactivate(&self, credential_id: Uuid) -> Result<Credential, DomainError> {
        let mut store = self.store.lock().unwrap();
        let credential = store
            .credentials
            .iter_mut()
            .find(|c| c.id == credential_id)
            .ok_or(DomainError::CredentialNotFound)?;
        credential.is_active = false;
        credential.updated_at = Utc::now();
        Ok(credential.clone())
    }
}

/// The in-memory custom agent store.
#[derive(Clone, Default)]
pub(crate) struct FakeCustomAgents {
    pub(crate) store: Arc<Mutex<Store>>,
}
#[async_trait]
impl CustomAgentRepository for FakeCustomAgents {
    async fn create(&self, input: NewCustomAgent) -> Result<CustomAgent, DomainError> {
        let mut store = self.store.lock().unwrap();
        if store.custom_agents.iter().any(|c| c.code == input.code) {
            return Err(DomainError::DuplicateCode(input.code));
        }
        let custom_agent = CustomAgent::for_repository(
            input.code,
            input.description,
            input.preamble,
            input.tools,
            input.created_at,
            input.created_at,
        );
        store.custom_agents.push(custom_agent.clone());
        Ok(custom_agent)
    }

    async fn find(&self, code: &str) -> Result<CustomAgent, DomainError> {
        let store = self.store.lock().unwrap();
        store
            .custom_agents
            .iter()
            .find(|c| c.code == code)
            .cloned()
            .ok_or(DomainError::CustomAgentNotFound)
    }

    async fn list(&self) -> Result<Vec<CustomAgent>, DomainError> {
        let store = self.store.lock().unwrap();
        Ok(store.custom_agents.clone())
    }

    async fn update(&self, input: CustomAgentUpdate) -> Result<CustomAgent, DomainError> {
        let mut store = self.store.lock().unwrap();
        let custom_agent = store
            .custom_agents
            .iter_mut()
            .find(|c| c.code == input.code)
            .ok_or(DomainError::CustomAgentNotFound)?;
        if let Some(description) = input.description {
            custom_agent.description = description;
        }
        if let Some(preamble) = input.preamble {
            custom_agent.preamble = preamble;
        }
        if let Some(tools) = input.tools {
            custom_agent.tools = tools;
        }
        custom_agent.updated_at = Utc::now();
        Ok(custom_agent.clone())
    }

    async fn delete(&self, code: &str) -> Result<(), DomainError> {
        let mut store = self.store.lock().unwrap();
        let before = store.custom_agents.len();
        store.custom_agents.retain(|c| c.code != code);
        if store.custom_agents.len() == before {
            return Err(DomainError::CustomAgentNotFound);
        }
        Ok(())
    }
}

/// The in-memory registered tool store.
#[derive(Clone, Default)]
pub(crate) struct FakeRegisteredTools {
    pub(crate) store: Arc<Mutex<Store>>,
}

#[async_trait]
impl RegisteredToolRepository for FakeRegisteredTools {
    async fn create(&self, input: NewRegisteredTool) -> Result<RegisteredTool, DomainError> {
        let mut store = self.store.lock().unwrap();
        if store.registered_tools.iter().any(|t| t.code == input.code) {
            return Err(DomainError::DuplicateRegisteredToolCode(input.code));
        }
        let registered_tool = RegisteredTool::for_repository(
            input.code,
            input.description,
            input.client,
            input.created_at,
            input.created_at,
        );
        store.registered_tools.push(registered_tool.clone());
        Ok(registered_tool)
    }

    async fn find(&self, code: &str) -> Result<RegisteredTool, DomainError> {
        let store = self.store.lock().unwrap();
        store
            .registered_tools
            .iter()
            .find(|t| t.code == code)
            .cloned()
            .ok_or(DomainError::RegisteredToolNotFound)
    }

    async fn list(&self) -> Result<Vec<RegisteredTool>, DomainError> {
        let store = self.store.lock().unwrap();
        Ok(store.registered_tools.clone())
    }

    async fn update(&self, input: RegisteredToolUpdate) -> Result<RegisteredTool, DomainError> {
        let mut store = self.store.lock().unwrap();
        let registered_tool = store
            .registered_tools
            .iter_mut()
            .find(|t| t.code == input.code)
            .ok_or(DomainError::RegisteredToolNotFound)?;
        if let Some(description) = input.description {
            registered_tool.description = description;
        }
        if let Some(client) = input.client {
            registered_tool.client = client;
        }
        registered_tool.updated_at = Utc::now();
        Ok(registered_tool.clone())
    }

    async fn delete(&self, code: &str) -> Result<(), DomainError> {
        let mut store = self.store.lock().unwrap();
        let before = store.registered_tools.len();
        store.registered_tools.retain(|t| t.code != code);
        if store.registered_tools.len() == before {
            return Err(DomainError::RegisteredToolNotFound);
        }
        Ok(())
    }
}

/// A usecase pair over the in-memory fakes.
pub(crate) struct Harness {
    pub(crate) conversations: FakeConversations,
    pub(crate) credentials: FakeCredentials,
    pub(crate) conversation_usecase: ConversationUsecase<FakeConversations, FakeCredentials>,
    pub(crate) credential_usecase: CredentialUsecase<FakeCredentials>,
    pub(crate) custom_agent_usecase: CustomAgentUsecase<FakeCustomAgents>,
    pub(crate) registered_tool_usecase: RegisteredToolUsecase<FakeRegisteredTools>,
    pub(crate) agent_mission_usecase:
        AgentMissionUsecase<FakeAgentMissions, FakeAgentMissionAttempts, FakeProjects>,
}

impl Harness {
    pub(crate) fn new() -> Self {
        let store = Arc::new(Mutex::new(Store::default()));
        let conversations = FakeConversations {
            store: store.clone(),
        };
        let credentials = FakeCredentials {
            store: store.clone(),
        };
        let custom_agents = FakeCustomAgents {
            store: store.clone(),
        };
        let registered_tools = FakeRegisteredTools {
            store: store.clone(),
        };
        let agent_missions = FakeAgentMissions {
            store: store.clone(),
        };
        let agent_mission_attempts = FakeAgentMissionAttempts {
            store: store.clone(),
        };
        let projects = FakeProjects::with_project("AEGIS-1", &["user1", "root1"]);
        Self {
            conversation_usecase: ConversationUsecase::new(
                conversations.clone(),
                credentials.clone(),
            ),
            credential_usecase: CredentialUsecase::new(credentials.clone()),
            custom_agent_usecase: CustomAgentUsecase::new(custom_agents),
            registered_tool_usecase: RegisteredToolUsecase::new(registered_tools),
            agent_mission_usecase: AgentMissionUsecase::new(
                agent_missions,
                agent_mission_attempts,
                projects,
            ),
            conversations,
            credentials,
        }
    }
}

/// The in-memory agent mission store.
#[derive(Clone, Default)]
pub(crate) struct FakeAgentMissions {
    pub(crate) store: Arc<Mutex<Store>>,
}

#[async_trait]
impl AgentMissionRepository for FakeAgentMissions {
    async fn create(&self, input: NewAgentMission) -> Result<AgentMission, DomainError> {
        let mut store = self.store.lock().unwrap();
        // The natural key is unique together: the project, the kind
        // and the code name the work, and no two rows may claim the
        // same one.
        if store.agent_missions.iter().any(|m| {
            m.project_code == input.project_code
                && m.mission_kind == input.mission_kind
                && m.mission_code == input.mission_code
        }) {
            return Err(DomainError::DuplicateAgentMission {
                project_code: input.project_code,
                mission_kind: input.mission_kind,
                mission_code: input.mission_code,
            });
        }
        let agent_mission = AgentMission::for_repository(
            input.id,
            input.project_code,
            input.mission_kind,
            input.mission_code,
            input.mission_summary,
            input.created_at,
            input.created_at,
        );
        store.agent_missions.push(agent_mission.clone());
        Ok(agent_mission)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<AgentMission, DomainError> {
        let store = self.store.lock().unwrap();
        store
            .agent_missions
            .iter()
            .find(|m| m.id == id)
            .cloned()
            .ok_or(DomainError::AgentMissionNotFound)
    }

    /// Mirrors the live adapter's two observable rules: the batch is
    /// written whole or not at all, and a code that is already taken —
    /// against a stored agent mission or against an earlier code in
    /// the same batch — fails the whole batch, naming the offending
    /// code.
    async fn bulk_create(
        &self,
        project_code: &str,
        mission_kind: AgentMissionKind,
        missions: &[NewBatchedAgentMission],
    ) -> Result<Vec<AgentMission>, DomainError> {
        let mut store = self.store.lock().unwrap();

        // The whole list is checked before the first row is written,
        // so a code that is taken leaves nothing behind.
        let mut seen: HashSet<&str> = HashSet::with_capacity(missions.len());
        for mission in missions {
            let already_stored = store.agent_missions.iter().any(|m| {
                m.project_code == project_code
                    && m.mission_kind == mission_kind
                    && m.mission_code == mission.mission_code
            });
            let repeated = !seen.insert(mission.mission_code.as_str());
            if already_stored || repeated {
                return Err(DomainError::DuplicateAgentMission {
                    project_code: project_code.to_string(),
                    mission_kind,
                    mission_code: mission.mission_code.clone(),
                });
            }
        }

        let mut created = Vec::with_capacity(missions.len());
        for mission in missions {
            let agent_mission = AgentMission::for_repository(
                mission.id,
                project_code.to_string(),
                mission_kind,
                mission.mission_code.clone(),
                // The work has not been done yet, and the account of it
                // is written when it is.
                None,
                mission.created_at,
                mission.created_at,
            );
            store.agent_missions.push(agent_mission.clone());
            created.push(agent_mission);
        }
        Ok(created)
    }

    async fn find_by_natural_key(
        &self,
        project_code: &str,
        mission_kind: AgentMissionKind,
        mission_code: &str,
    ) -> Result<AgentMission, DomainError> {
        let store = self.store.lock().unwrap();
        store
            .agent_missions
            .iter()
            .find(|m| {
                m.project_code == project_code
                    && m.mission_kind == mission_kind
                    && m.mission_code == mission_code
            })
            .cloned()
            .ok_or(DomainError::AgentMissionNotFound)
    }

    async fn list_by_project(
        &self,
        project_code: &str,
        mission_kind: Option<AgentMissionKind>,
    ) -> Result<Vec<AgentMission>, DomainError> {
        let store = self.store.lock().unwrap();
        Ok(store
            .agent_missions
            .iter()
            .filter(|m| {
                m.project_code == project_code
                    && mission_kind.is_none_or(|kind| m.mission_kind == kind)
            })
            .cloned()
            .collect())
    }

    async fn update_summary(
        &self,
        id: Uuid,
        mission_summary: String,
    ) -> Result<AgentMission, DomainError> {
        let mut store = self.store.lock().unwrap();
        let agent_mission = store
            .agent_missions
            .iter_mut()
            .find(|m| m.id == id)
            .ok_or(DomainError::AgentMissionNotFound)?;
        agent_mission.mission_summary = Some(mission_summary);
        agent_mission.updated_at = Utc::now();
        Ok(agent_mission.clone())
    }

    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        let mut store = self.store.lock().unwrap();
        let before = store.agent_missions.len();
        store.agent_missions.retain(|m| m.id != id);
        if store.agent_missions.len() == before {
            return Err(DomainError::AgentMissionNotFound);
        }
        // The attempts go with the work they were made on.
        store
            .agent_mission_attempts
            .retain(|a| a.agent_mission_id != id);
        Ok(())
    }
}

/// A project the fake lookup knows about.
#[derive(Clone)]
pub(crate) struct FakeProject {
    pub(crate) code: String,
    pub(crate) leaders: Vec<String>,
}

/// The in-memory project lookup.
#[derive(Clone, Default)]
pub(crate) struct FakeProjects {
    pub(crate) projects: Arc<Mutex<Vec<FakeProject>>>,
}

impl FakeProjects {
    /// A lookup that knows one project, led by the given people.
    pub(crate) fn with_project(code: &str, leaders: &[&str]) -> Self {
        Self {
            projects: Arc::new(Mutex::new(vec![FakeProject {
                code: code.to_string(),
                leaders: leaders.iter().map(|leader| leader.to_string()).collect(),
            }])),
        }
    }
}

#[async_trait]
impl ProjectLookup for FakeProjects {
    async fn get_by_code(&self, code: &str) -> Result<(), DomainError> {
        let projects = self.projects.lock().unwrap();
        if projects.iter().any(|p| p.code == code) {
            return Ok(());
        }
        Err(DomainError::ProjectNotFound(code.to_string()))
    }

    async fn is_leader(&self, project_code: &str, user_code: &str) -> Result<bool, DomainError> {
        let projects = self.projects.lock().unwrap();
        let project = projects
            .iter()
            .find(|p| p.code == project_code)
            .ok_or_else(|| DomainError::ProjectNotFound(project_code.to_string()))?;
        Ok(project.leaders.iter().any(|leader| leader == user_code))
    }
}

/// The in-memory agent mission attempt store.
#[derive(Clone, Default)]
pub(crate) struct FakeAgentMissionAttempts {
    pub(crate) store: Arc<Mutex<Store>>,
}

#[async_trait]
impl AgentMissionAttemptRepository for FakeAgentMissionAttempts {
    async fn create(
        &self,
        input: NewAgentMissionAttempt,
    ) -> Result<AgentMissionAttempt, DomainError> {
        let mut store = self.store.lock().unwrap();
        // One owner holds one attempt on one agent mission.
        if store
            .agent_mission_attempts
            .iter()
            .any(|a| a.agent_mission_id == input.agent_mission_id && a.owner == input.owner)
        {
            return Err(DomainError::DuplicateAgentMissionAttempt {
                agent_mission_id: input.agent_mission_id,
                owner: input.owner,
            });
        }
        let attempt = AgentMissionAttempt::for_repository(
            input.id,
            input.agent_mission_id,
            input.owner,
            input.custom_agent_code,
            input.conversation_id,
            input.created_at,
            input.created_at,
        );
        store.agent_mission_attempts.push(attempt.clone());
        Ok(attempt)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<AgentMissionAttempt, DomainError> {
        let store = self.store.lock().unwrap();
        store
            .agent_mission_attempts
            .iter()
            .find(|a| a.id == id)
            .cloned()
            .ok_or(DomainError::AgentMissionAttemptNotFound)
    }

    async fn list_by_mission(
        &self,
        agent_mission_id: Uuid,
    ) -> Result<Vec<AgentMissionAttempt>, DomainError> {
        let store = self.store.lock().unwrap();
        Ok(store
            .agent_mission_attempts
            .iter()
            .filter(|a| a.agent_mission_id == agent_mission_id)
            .cloned()
            .collect())
    }

    async fn delete(&self, id: Uuid) -> Result<(), DomainError> {
        let mut store = self.store.lock().unwrap();
        let before = store.agent_mission_attempts.len();
        store.agent_mission_attempts.retain(|a| a.id != id);
        if store.agent_mission_attempts.len() == before {
            return Err(DomainError::AgentMissionAttemptNotFound);
        }
        Ok(())
    }
}
