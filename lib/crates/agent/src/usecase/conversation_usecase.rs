//! The conversation usecase.
//!
//! The rules that span the tree live here: which turn a fork hangs
//! off, which summaries are valid for a branch, what a conversation's
//! preview says, and which conversations a caller may see at all.

use std::collections::HashMap;

use apis::agent::Actor;
use chrono::Utc;
use uuid::Uuid;

use crate::domain::{
    Conversation, ConversationRepository, CredentialRepository, DomainError, NewAgentTurn,
    NewConversation, NewForkedTurn, NewPart, NewSummary, NewUserTurn, PREVIEW_MAX_CHARS, Summary,
    TITLE_MAX_CHARS, Turn, TurnRole, active_path, summaries_for_path, truncate,
};
use crate::usecase::commands::{
    CreateConversation, CreateSummary, Fork, RecordReply, SendMessage, SetSystemPrompt,
    SwitchBranch,
};
use crate::usecase::error::UsecaseError;
use crate::usecase::views::{ConversationSummaryView, ConversationView, SummaryView, TurnView};

/// The prompt a conversation falls back to.
///
/// A blank prompt means "unset", not "none": there is no state in
/// which the agent has no preamble.
pub const DEFAULT_SYSTEM_PROMPT: &str = "You are a helpful assistant. Answer the user's questions \
clearly and accurately, and say so when you do not know something.";

/// The title a conversation is given before it has a message.
pub const DEFAULT_CONVERSATION_TITLE: &str = "New conversation";

/// Async orchestration for the conversation tree.
///
/// Generic over both ports so tests can inject in-memory fakes.
pub struct ConversationUsecase<C, R> {
    conversations: C,
    credentials: R,
}

impl<C: ConversationRepository, R: CredentialRepository> ConversationUsecase<C, R> {
    /// Build a new `ConversationUsecase` wrapping the supplied
    /// repositories.
    pub fn new(conversations: C, credentials: R) -> Self {
        Self {
            conversations,
            credentials,
        }
    }

    /// The caller's conversations, most recently updated first.
    pub async fn list(&self, actor: &Actor) -> Result<Vec<ConversationSummaryView>, UsecaseError> {
        let conversations = self
            .conversations
            .list_conversations(&actor.user_code)
            .await?;
        let branch_texts = self
            .conversations
            .list_branch_texts(&actor.user_code)
            .await?;
        let previews: HashMap<Uuid, Option<String>> = branch_texts.into_iter().collect();

        Ok(conversations
            .into_iter()
            .map(|conversation| ConversationSummaryView {
                id: conversation.id,
                title: conversation.title,
                preview: previews
                    .get(&conversation.id)
                    .and_then(|text| text.as_ref())
                    .map(|text| truncate(text, PREVIEW_MAX_CHARS)),
                current_leaf_turn_id: conversation.current_leaf_turn_id,
                created_at: conversation.created_at,
                updated_at: conversation.updated_at,
            })
            .collect())
    }

    /// Create a conversation with its system turn and the system
    /// prompt.
    pub async fn create(
        &self,
        actor: &Actor,
        cmd: CreateConversation,
    ) -> Result<ConversationView, UsecaseError> {
        let prompt = match cmd.system_prompt {
            Some(ref prompt) if !prompt.trim().is_empty() => prompt.clone(),
            _ => DEFAULT_SYSTEM_PROMPT.to_string(),
        };
        let model_id = self.credentials.active_model_id().await?;

        let conversation = self
            .conversations
            .create_conversation(NewConversation {
                id: Uuid::new_v4(),
                owner_code: actor.user_code.clone(),
                title: DEFAULT_CONVERSATION_TITLE.to_string(),
                system_turn_id: Uuid::new_v4(),
                system_prompt: prompt,
                model_id,
                created_at: Utc::now(),
            })
            .await?;

        self.view_of(conversation).await
    }

    /// Read a conversation: its whole tree, its active branch, and the
    /// summaries valid for that branch.
    pub async fn get(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
    ) -> Result<ConversationView, UsecaseError> {
        let conversation = self
            .conversations
            .find_conversation_for_owner(conversation_id, &actor.user_code)
            .await?;
        self.view_of(conversation).await
    }

    /// Delete a conversation, its turns, their parts and its
    /// summaries.
    pub async fn delete(&self, actor: &Actor, conversation_id: Uuid) -> Result<(), UsecaseError> {
        self.conversations
            .find_conversation_for_owner(conversation_id, &actor.user_code)
            .await?;
        self.conversations
            .delete_conversation(conversation_id)
            .await?;
        Ok(())
    }

    /// Append a user turn to the active branch and advance the
    /// branch's leaf to it.
    pub async fn send_message(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        cmd: SendMessage,
    ) -> Result<TurnView, UsecaseError> {
        let conversation = self
            .conversations
            .find_conversation_for_owner(conversation_id, &actor.user_code)
            .await?;

        // A repeated client-supplied id is a retry, not a conflict.
        if let Some(turn_id) = cmd.turn_id
            && let Ok(existing) = self.conversations.find_turn(turn_id).await
        {
            return if existing.conversation_id == conversation_id {
                Ok(TurnView::from(existing))
            } else {
                Err(UsecaseError::Validation(DomainError::TurnNotInConversation))
            };
        }

        if cmd.text.trim().is_empty() {
            return Err(UsecaseError::Validation(DomainError::EmptyText));
        }

        let parent_turn_id = conversation
            .current_leaf_turn_id
            .ok_or(UsecaseError::Repository(DomainError::TurnNotFound))?;
        let parent = self.conversations.find_turn(parent_turn_id).await?;

        // The first message names the conversation: the previous leaf
        // was the system turn, which says nothing that was said.
        let title = if parent.role == TurnRole::System {
            Some(truncate(&cmd.text, TITLE_MAX_CHARS))
        } else {
            None
        };

        let model_id = self.credentials.active_model_id().await?;

        let turn = self
            .conversations
            .append_user_turn(NewUserTurn {
                id: cmd.turn_id.unwrap_or_else(Uuid::new_v4),
                conversation_id,
                parent_turn_id,
                text: cmd.text,
                model_id,
                title,
                created_at: Utc::now(),
            })
            .await?;

        Ok(TurnView::from(turn))
    }

    /// Record the agent's reply: one turn and all of its parts.
    pub async fn record_reply(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        cmd: RecordReply,
    ) -> Result<TurnView, UsecaseError> {
        self.conversations
            .find_conversation_for_owner(conversation_id, &actor.user_code)
            .await?;

        // A repeated client-supplied id is a retry, not a conflict.
        if let Some(turn_id) = cmd.turn_id
            && let Ok(existing) = self.conversations.find_turn(turn_id).await
        {
            return if existing.conversation_id == conversation_id {
                Ok(TurnView::from(existing))
            } else {
                Err(UsecaseError::Validation(DomainError::TurnNotInConversation))
            };
        }

        let parent = self.conversations.find_turn(cmd.parent_turn_id).await?;
        if parent.conversation_id != conversation_id {
            return Err(UsecaseError::Validation(DomainError::TurnNotInConversation));
        }

        let model_id = self.credentials.active_model_id().await?;

        let parts = cmd
            .parts
            .into_iter()
            .enumerate()
            .map(|(ordinal, part)| NewPart {
                id: Uuid::new_v4(),
                ordinal: ordinal as i32,
                kind: part.kind,
                text: part.text,
                data: part.data,
            })
            .collect();

        let turn = self
            .conversations
            .append_agent_turn(NewAgentTurn {
                id: cmd.turn_id.unwrap_or_else(Uuid::new_v4),
                conversation_id,
                parent_turn_id: cmd.parent_turn_id,
                parts,
                model_id,
                created_at: Utc::now(),
            })
            .await?;

        Ok(TurnView::from(turn))
    }

    /// Fork a user turn into a sibling, creating a second branch that
    /// shares everything above it.
    pub async fn fork(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        cmd: Fork,
    ) -> Result<TurnView, UsecaseError> {
        self.conversations
            .find_conversation_for_owner(conversation_id, &actor.user_code)
            .await?;

        if cmd.text.trim().is_empty() {
            return Err(UsecaseError::Validation(DomainError::EmptyText));
        }

        // The turn being forked must belong to the conversation, and
        // its role must be `user` — a fork starts from something the
        // user said.
        let forked = self.conversations.find_turn(cmd.from_turn_id).await?;
        if forked.conversation_id != conversation_id {
            return Err(UsecaseError::Validation(DomainError::TurnNotInConversation));
        }
        if forked.role != TurnRole::User {
            return Err(UsecaseError::Validation(DomainError::NotAUserTurn));
        }

        // The fork takes the place of the turn it forks from: it
        // hangs off that turn's parent, so the two share everything
        // above and the forked turn and its reply leave the branch.
        let parent_turn_id = forked
            .parent_turn_id
            .ok_or(UsecaseError::Repository(DomainError::TurnNotFound))?;
        let parent = self.conversations.find_turn(parent_turn_id).await?;
        if parent.role == TurnRole::System {
            // The first message of a conversation cannot be forked:
            // its branch point would be the system turn, and there
            // would be no way back to the branch the user left.
            return Err(UsecaseError::Validation(
                DomainError::CannotForkFirstMessage,
            ));
        }

        let model_id = self.credentials.active_model_id().await?;

        let turn = self
            .conversations
            .append_forked_turn(NewForkedTurn {
                id: cmd.turn_id.unwrap_or_else(Uuid::new_v4),
                conversation_id,
                parent_turn_id,
                text: cmd.text,
                model_id,
                created_at: Utc::now(),
            })
            .await?;

        Ok(TurnView::from(turn))
    }

    /// Point the conversation at a different leaf, switching to
    /// another branch. Nothing is created.
    pub async fn switch_branch(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        cmd: SwitchBranch,
    ) -> Result<(), UsecaseError> {
        self.conversations
            .find_conversation_for_owner(conversation_id, &actor.user_code)
            .await?;

        let turn = self.conversations.find_turn(cmd.leaf_turn_id).await?;
        if turn.conversation_id != conversation_id {
            return Err(UsecaseError::Validation(DomainError::TurnNotInConversation));
        }

        self.conversations
            .set_active_leaf(conversation_id, cmd.leaf_turn_id)
            .await?;
        Ok(())
    }

    /// Rewrite the system prompt held by the conversation's system
    /// turn.
    ///
    /// The prompt is read fresh for every run, so editing it affects
    /// the turns made after the edit and only those.
    pub async fn set_system_prompt(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        cmd: SetSystemPrompt,
    ) -> Result<(), UsecaseError> {
        self.conversations
            .find_conversation_for_owner(conversation_id, &actor.user_code)
            .await?;

        // An absent prompt leaves the stored one alone; a blank one
        // resolves to the default.
        let Some(prompt) = cmd.system_prompt else {
            return Ok(());
        };
        let prompt = if prompt.trim().is_empty() {
            DEFAULT_SYSTEM_PROMPT.to_string()
        } else {
            prompt
        };

        self.conversations
            .set_system_prompt(conversation_id, &prompt)
            .await?;
        Ok(())
    }

    /// Store a summary against the turn it covers through.
    pub async fn create_summary(
        &self,
        actor: &Actor,
        conversation_id: Uuid,
        cmd: CreateSummary,
    ) -> Result<SummaryView, UsecaseError> {
        self.conversations
            .find_conversation_for_owner(conversation_id, &actor.user_code)
            .await?;

        if cmd.text.trim().is_empty() {
            return Err(UsecaseError::Validation(DomainError::EmptyText));
        }

        let turn = self.conversations.find_turn(cmd.upto_turn_id).await?;
        if turn.conversation_id != conversation_id {
            return Err(UsecaseError::Validation(DomainError::TurnNotInConversation));
        }

        let summary = self
            .conversations
            .insert_summary(NewSummary {
                id: Uuid::new_v4(),
                conversation_id,
                upto_turn_id: cmd.upto_turn_id,
                text: cmd.text,
                created_at: Utc::now(),
            })
            .await?;

        Ok(SummaryView::from(summary))
    }

    /// Assemble the view of a conversation: its tree, its active
    /// branch, and the summaries valid for that branch.
    async fn view_of(&self, conversation: Conversation) -> Result<ConversationView, UsecaseError> {
        let turns = self.conversations.list_turns(conversation.id).await?;
        let summaries = self.conversations.list_summaries(conversation.id).await?;
        Ok(assemble(conversation, turns, summaries))
    }
}

/// Fold a conversation, its turns and its summaries into the view the
/// client reads.
fn assemble(
    conversation: Conversation,
    turns: Vec<Turn>,
    summaries: Vec<Summary>,
) -> ConversationView {
    let path = active_path(&turns, conversation.current_leaf_turn_id);
    let valid = summaries_for_path(&summaries, &path);

    ConversationView {
        id: conversation.id,
        owner_code: conversation.owner_code,
        title: conversation.title,
        current_leaf_turn_id: conversation.current_leaf_turn_id,
        created_at: conversation.created_at,
        updated_at: conversation.updated_at,
        turns: turns.into_iter().map(TurnView::from).collect(),
        active_path: path,
        summaries: valid.into_iter().map(SummaryView::from).collect(),
    }
}
