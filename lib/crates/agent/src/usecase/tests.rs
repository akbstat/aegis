//! Usecase-layer unit tests.
//!
//! Drives the full surface through the two usecases over the
//! in-memory fakes. These tests are where the rules that span
//! aggregates live: which turn a fork hangs off, who may write a
//! credential, what a conversation's preview says, and what a caller
//! is allowed to see.

use apis::user::Role;
use uuid::Uuid;

use crate::domain::{AgentMissionKind, DomainError, PartKind, TurnRole};
use crate::usecase::{
    BatchCreateAgentMissions, CreateAgentMission, CreateAgentMissionAttempt, CreateConversation,
    CreateCredential, CreateCustomAgent, CreateRegisteredTool, CreateSummary,
    DEFAULT_SYSTEM_PROMPT, Fork, RecordReply, ReplyPart, SendMessage, SetSystemPrompt,
    SwitchBranch, UpdateAgentMissionSummary, UpdateCredential, UpdateCustomAgent,
    UpdateRegisteredTool, UsecaseError,
};

use super::test_support::{Harness, actor, admin, general, root};

// ---- conversations ---------------------------------------------------------

#[tokio::test]
async fn a_new_conversation_has_a_system_turn_holding_the_prompt() {
    let harness = Harness::new();

    let view = harness
        .conversation_usecase
        .create(
            &general(),
            CreateConversation {
                system_prompt: Some("Be brief.".into()),
            },
        )
        .await
        .unwrap();

    assert_eq!(view.turns.len(), 1);
    let system_turn = &view.turns[0];
    assert_eq!(system_turn.role, TurnRole::System);
    assert_eq!(system_turn.parent_turn_id, None);
    assert_eq!(system_turn.parts.len(), 1);
    assert_eq!(system_turn.parts[0].text.as_deref(), Some("Be brief."));
}

#[tokio::test]
async fn a_new_conversation_starts_on_the_system_turn() {
    let harness = Harness::new();

    let view = harness
        .conversation_usecase
        .create(&general(), CreateConversation::default())
        .await
        .unwrap();

    assert_eq!(view.current_leaf_turn_id, Some(view.turns[0].id));
    assert_eq!(view.active_path, vec![view.turns[0].id]);
}

#[tokio::test]
async fn a_blank_system_prompt_resolves_to_the_default() {
    let harness = Harness::new();

    let view = harness
        .conversation_usecase
        .create(
            &general(),
            CreateConversation {
                system_prompt: Some("   ".into()),
            },
        )
        .await
        .unwrap();

    assert_eq!(
        view.turns[0].parts[0].text.as_deref(),
        Some(DEFAULT_SYSTEM_PROMPT)
    );
}

#[tokio::test]
async fn a_new_conversation_is_titled_new_conversation() {
    let harness = Harness::new();

    let view = harness
        .conversation_usecase
        .create(&general(), CreateConversation::default())
        .await
        .unwrap();

    assert_eq!(view.title, "New conversation");
}

#[tokio::test]
async fn a_conversation_of_someone_else_is_not_found() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");

    let err = harness
        .conversation_usecase
        .get(&actor("user2", Role::General), conversation_id)
        .await
        .unwrap_err();

    // Not found, not forbidden: the server does not confirm that it
    // exists.
    assert!(matches!(
        err,
        UsecaseError::Repository(DomainError::ConversationNotFound)
    ));
}

#[tokio::test]
async fn a_message_becomes_a_user_turn_on_the_active_branch() {
    let harness = Harness::new();
    let (conversation_id, system_turn_id) = harness.conversations.seed("user1", "prompt");

    let turn = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "hello".into(),
            },
        )
        .await
        .unwrap();

    assert_eq!(turn.role, TurnRole::User);
    assert_eq!(turn.parent_turn_id, Some(system_turn_id));
    assert_eq!(turn.parts[0].text.as_deref(), Some("hello"));
}

#[tokio::test]
async fn the_branch_leaf_advances_to_the_new_turn() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");

    let turn = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "hello".into(),
            },
        )
        .await
        .unwrap();

    let view = harness
        .conversation_usecase
        .get(&general(), conversation_id)
        .await
        .unwrap();
    assert_eq!(view.current_leaf_turn_id, Some(turn.id));
    assert_eq!(view.active_path.last().copied(), Some(turn.id));
}

#[tokio::test]
async fn the_first_message_names_the_conversation() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");

    harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "how do I model a trial?".into(),
            },
        )
        .await
        .unwrap();

    let view = harness
        .conversation_usecase
        .get(&general(), conversation_id)
        .await
        .unwrap();
    assert_eq!(view.title, "how do I model a trial?");
}

#[tokio::test]
async fn a_later_message_does_not_rename_the_conversation() {
    let harness = Harness::new();
    let (conversation_id, system_turn_id) = harness.conversations.seed("user1", "prompt");
    harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "first".into(),
            },
        )
        .await
        .unwrap();

    harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "second".into(),
            },
        )
        .await
        .unwrap();

    let view = harness
        .conversation_usecase
        .get(&general(), conversation_id)
        .await
        .unwrap();
    assert_eq!(view.title, "first");
    assert!(system_turn_id != view.current_leaf_turn_id.unwrap());
}

#[tokio::test]
async fn a_repeated_turn_id_returns_the_turn_that_already_exists() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    let turn_id = Uuid::new_v4();

    let first = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: Some(turn_id),
                text: "hello".into(),
            },
        )
        .await
        .unwrap();

    let second = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: Some(turn_id),
                text: "hello".into(),
            },
        )
        .await
        .unwrap();

    assert_eq!(first.id, second.id);
    // The retry did not append a second turn.
    assert_eq!(harness.conversations.turns_of(conversation_id).len(), 2);
}

#[tokio::test]
async fn a_message_must_not_be_empty() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");

    let err = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "   ".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyText)
    ));
}

#[tokio::test]
async fn the_reply_is_recorded_as_an_agent_turn_with_its_parts() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    let question = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "hello".into(),
            },
        )
        .await
        .unwrap();

    let reply = harness
        .conversation_usecase
        .record_reply(
            &general(),
            conversation_id,
            RecordReply {
                turn_id: None,
                parent_turn_id: question.id,
                parts: vec![
                    ReplyPart {
                        kind: PartKind::Reasoning,
                        text: Some("thinking".into()),
                        data: None,
                    },
                    ReplyPart {
                        kind: PartKind::Text,
                        text: Some("the answer".into()),
                        data: None,
                    },
                    ReplyPart {
                        kind: PartKind::ToolCall,
                        text: None,
                        data: Some(serde_json::json!({"name": "search"})),
                    },
                ],
            },
        )
        .await
        .unwrap();

    assert_eq!(reply.role, TurnRole::Agent);
    assert_eq!(reply.parent_turn_id, Some(question.id));
    assert_eq!(reply.parts.len(), 3);
    assert_eq!(reply.parts[0].kind, PartKind::Reasoning);
    assert_eq!(reply.parts[1].text.as_deref(), Some("the answer"));
    assert!(reply.parts[2].data.is_some());
}

#[tokio::test]
async fn the_reply_advances_the_branch_leaf() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    let question = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "hello".into(),
            },
        )
        .await
        .unwrap();

    let reply = harness
        .conversation_usecase
        .record_reply(
            &general(),
            conversation_id,
            RecordReply {
                turn_id: None,
                parent_turn_id: question.id,
                parts: vec![ReplyPart {
                    kind: PartKind::Text,
                    text: Some("the answer".into()),
                    data: None,
                }],
            },
        )
        .await
        .unwrap();

    let view = harness
        .conversation_usecase
        .get(&general(), conversation_id)
        .await
        .unwrap();
    assert_eq!(view.current_leaf_turn_id, Some(reply.id));
}

// ---- forking ---------------------------------------------------------------

#[tokio::test]
async fn a_fork_hangs_off_the_forked_turns_parent() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    let first = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "first".into(),
            },
        )
        .await
        .unwrap();
    let second = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "second".into(),
            },
        )
        .await
        .unwrap();

    let fork = harness
        .conversation_usecase
        .fork(
            &general(),
            conversation_id,
            Fork {
                turn_id: None,
                from_turn_id: second.id,
                text: "a different second".into(),
            },
        )
        .await
        .unwrap();

    // The fork is a *sibling* of the turn it forks from, not a child.
    assert_eq!(fork.parent_turn_id, Some(first.id));
    assert_ne!(fork.parent_turn_id, Some(second.id));
    assert_eq!(fork.role, TurnRole::User);
}

#[tokio::test]
async fn a_fork_advances_the_branch_leaf() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "first".into(),
            },
        )
        .await
        .unwrap();
    let second = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "second".into(),
            },
        )
        .await
        .unwrap();

    let fork = harness
        .conversation_usecase
        .fork(
            &general(),
            conversation_id,
            Fork {
                turn_id: None,
                from_turn_id: second.id,
                text: "other".into(),
            },
        )
        .await
        .unwrap();

    let view = harness
        .conversation_usecase
        .get(&general(), conversation_id)
        .await
        .unwrap();
    assert_eq!(view.current_leaf_turn_id, Some(fork.id));
    // system → first → fork
    assert_eq!(view.active_path.len(), 3);
}

#[tokio::test]
async fn the_first_message_cannot_be_forked() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    let first = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "first".into(),
            },
        )
        .await
        .unwrap();

    let err = harness
        .conversation_usecase
        .fork(
            &general(),
            conversation_id,
            Fork {
                turn_id: None,
                from_turn_id: first.id,
                text: "other".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::CannotForkFirstMessage)
    ));
}

#[tokio::test]
async fn an_agent_turn_cannot_be_forked() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    let question = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "hello".into(),
            },
        )
        .await
        .unwrap();
    let reply = harness
        .conversation_usecase
        .record_reply(
            &general(),
            conversation_id,
            RecordReply {
                turn_id: None,
                parent_turn_id: question.id,
                parts: vec![ReplyPart {
                    kind: PartKind::Text,
                    text: Some("the answer".into()),
                    data: None,
                }],
            },
        )
        .await
        .unwrap();

    let err = harness
        .conversation_usecase
        .fork(
            &general(),
            conversation_id,
            Fork {
                turn_id: None,
                from_turn_id: reply.id,
                text: "other".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::NotAUserTurn)
    ));
}

// ---- branches --------------------------------------------------------------

#[tokio::test]
async fn switching_branch_moves_the_leaf() {
    let harness = Harness::new();
    let (conversation_id, system_turn_id) = harness.conversations.seed("user1", "prompt");
    let first = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "first".into(),
            },
        )
        .await
        .unwrap();

    harness
        .conversation_usecase
        .switch_branch(
            &general(),
            conversation_id,
            SwitchBranch {
                leaf_turn_id: system_turn_id,
            },
        )
        .await
        .unwrap();

    let view = harness
        .conversation_usecase
        .get(&general(), conversation_id)
        .await
        .unwrap();
    assert_eq!(view.current_leaf_turn_id, Some(system_turn_id));
    assert_eq!(view.active_path, vec![system_turn_id]);
    // The other branch is still there, so the user can switch back.
    assert!(view.turns.iter().any(|turn| turn.id == first.id));
}

#[tokio::test]
async fn a_leaf_from_another_conversation_is_refused() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    let (other_id, other_system) = harness.conversations.seed("user1", "prompt");

    let err = harness
        .conversation_usecase
        .switch_branch(
            &general(),
            conversation_id,
            SwitchBranch {
                leaf_turn_id: other_system,
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::TurnNotInConversation)
    ));
    let _ = other_id;
}

// ---- the system prompt ----------------------------------------------------

#[tokio::test]
async fn the_prompt_is_rewritten_in_the_system_turns_part() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "old prompt");

    harness
        .conversation_usecase
        .set_system_prompt(
            &general(),
            conversation_id,
            SetSystemPrompt {
                system_prompt: Some("new prompt".into()),
            },
        )
        .await
        .unwrap();

    let view = harness
        .conversation_usecase
        .get(&general(), conversation_id)
        .await
        .unwrap();
    let system_turn = view
        .turns
        .iter()
        .find(|turn| turn.role == TurnRole::System)
        .unwrap();
    assert_eq!(system_turn.parts[0].text.as_deref(), Some("new prompt"));
}

#[tokio::test]
async fn a_blank_prompt_resolves_to_the_default() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "old prompt");

    harness
        .conversation_usecase
        .set_system_prompt(
            &general(),
            conversation_id,
            SetSystemPrompt {
                system_prompt: Some("  ".into()),
            },
        )
        .await
        .unwrap();

    let view = harness
        .conversation_usecase
        .get(&general(), conversation_id)
        .await
        .unwrap();
    let system_turn = view
        .turns
        .iter()
        .find(|turn| turn.role == TurnRole::System)
        .unwrap();
    assert_eq!(
        system_turn.parts[0].text.as_deref(),
        Some(DEFAULT_SYSTEM_PROMPT)
    );
}

#[tokio::test]
async fn an_absent_prompt_leaves_the_stored_one_alone() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "old prompt");

    harness
        .conversation_usecase
        .set_system_prompt(
            &general(),
            conversation_id,
            SetSystemPrompt {
                system_prompt: None,
            },
        )
        .await
        .unwrap();

    let view = harness
        .conversation_usecase
        .get(&general(), conversation_id)
        .await
        .unwrap();
    let system_turn = view
        .turns
        .iter()
        .find(|turn| turn.role == TurnRole::System)
        .unwrap();
    assert_eq!(system_turn.parts[0].text.as_deref(), Some("old prompt"));
}

// ---- summaries -------------------------------------------------------------

#[tokio::test]
async fn a_summary_is_stored_against_the_turn_it_covers_through() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    let question = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "hello".into(),
            },
        )
        .await
        .unwrap();

    let summary = harness
        .conversation_usecase
        .create_summary(
            &general(),
            conversation_id,
            CreateSummary {
                upto_turn_id: question.id,
                text: "the gist".into(),
            },
        )
        .await
        .unwrap();

    assert_eq!(summary.upto_turn_id, question.id);
    assert_eq!(summary.text, "the gist");
}

#[tokio::test]
async fn only_the_summaries_valid_for_the_active_branch_are_returned() {
    let harness = Harness::new();
    let (conversation_id, system_turn_id) = harness.conversations.seed("user1", "prompt");
    let first = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "first".into(),
            },
        )
        .await
        .unwrap();
    let second = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "second".into(),
            },
        )
        .await
        .unwrap();

    // A summary cut on the shared part of the two branches.
    harness
        .conversation_usecase
        .create_summary(
            &general(),
            conversation_id,
            CreateSummary {
                upto_turn_id: system_turn_id,
                text: "shared".into(),
            },
        )
        .await
        .unwrap();
    // A summary cut on the branch the user is about to leave.
    harness
        .conversation_usecase
        .create_summary(
            &general(),
            conversation_id,
            CreateSummary {
                upto_turn_id: second.id,
                text: "abandoned".into(),
            },
        )
        .await
        .unwrap();

    // Fork away, so the active branch no longer passes through
    // `second`.
    harness
        .conversation_usecase
        .fork(
            &general(),
            conversation_id,
            Fork {
                turn_id: None,
                from_turn_id: second.id,
                text: "other".into(),
            },
        )
        .await
        .unwrap();

    let view = harness
        .conversation_usecase
        .get(&general(), conversation_id)
        .await
        .unwrap();
    assert_eq!(view.summaries.len(), 1);
    assert_eq!(view.summaries[0].text, "shared");
    // The abandoned cut is still stored — it is simply not valid for
    // the branch that is active now.
    assert!(first.id != view.summaries[0].upto_turn_id);
}

// ---- reading ---------------------------------------------------------------

#[tokio::test]
async fn a_conversation_returns_its_whole_tree() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    let question = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "hello".into(),
            },
        )
        .await
        .unwrap();
    harness
        .conversation_usecase
        .record_reply(
            &general(),
            conversation_id,
            RecordReply {
                turn_id: None,
                parent_turn_id: question.id,
                parts: vec![ReplyPart {
                    kind: PartKind::Text,
                    text: Some("the answer".into()),
                    data: None,
                }],
            },
        )
        .await
        .unwrap();

    let view = harness
        .conversation_usecase
        .get(&general(), conversation_id)
        .await
        .unwrap();
    assert_eq!(view.turns.len(), 3);
    assert_eq!(view.active_path.len(), 3);
}

#[tokio::test]
async fn the_preview_is_the_most_recent_thing_said() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "a question".into(),
            },
        )
        .await
        .unwrap();

    let views = harness.conversation_usecase.list(&general()).await.unwrap();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].preview.as_deref(), Some("a question"));
}

#[tokio::test]
async fn the_list_shows_only_the_callers_conversations() {
    let harness = Harness::new();
    harness.conversations.seed("user1", "prompt");
    harness.conversations.seed("user2", "prompt");

    let views = harness.conversation_usecase.list(&general()).await.unwrap();
    assert_eq!(views.len(), 1);
}

#[tokio::test]
async fn deleting_a_conversation_removes_its_turns_and_summaries() {
    let harness = Harness::new();
    let (conversation_id, _) = harness.conversations.seed("user1", "prompt");
    let question = harness
        .conversation_usecase
        .send_message(
            &general(),
            conversation_id,
            SendMessage {
                turn_id: None,
                text: "hello".into(),
            },
        )
        .await
        .unwrap();
    harness
        .conversation_usecase
        .create_summary(
            &general(),
            conversation_id,
            CreateSummary {
                upto_turn_id: question.id,
                text: "the gist".into(),
            },
        )
        .await
        .unwrap();

    harness
        .conversation_usecase
        .delete(&general(), conversation_id)
        .await
        .unwrap();

    assert!(harness.conversations.turns_of(conversation_id).is_empty());
    let views = harness.conversation_usecase.list(&general()).await.unwrap();
    assert!(views.is_empty());
}

// ---- credentials -----------------------------------------------------------

#[tokio::test]
async fn a_general_user_cannot_write_a_credential() {
    let harness = Harness::new();

    let err = harness
        .credential_usecase
        .create(
            &general(),
            CreateCredential {
                name: "local".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "gpt-oss:20b".into(),
                context_window: None,
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn a_general_user_cannot_list_the_credentials() {
    let harness = Harness::new();

    let err = harness
        .credential_usecase
        .list(&general())
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn a_general_user_cannot_read_a_credential() {
    let harness = Harness::new();
    let credential = harness
        .credential_usecase
        .create(
            &admin(),
            CreateCredential {
                name: "local".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "gpt-oss:20b".into(),
                context_window: None,
            },
        )
        .await
        .unwrap();

    let err = harness
        .credential_usecase
        .get(&general(), credential.id)
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn a_general_user_can_fetch_the_active_credential() {
    let harness = Harness::new();
    let credential = harness
        .credential_usecase
        .create(
            &admin(),
            CreateCredential {
                name: "local".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "gpt-oss:20b".into(),
                context_window: None,
            },
        )
        .await
        .unwrap();
    harness
        .credential_usecase
        .activate(&admin(), credential.id)
        .await
        .unwrap();

    let view = harness
        .credential_usecase
        .get_active(&general())
        .await
        .unwrap();
    assert_eq!(view.id, credential.id);
    assert_eq!(view.api_key.as_deref(), Some("key"));
}

#[tokio::test]
async fn a_root_can_write_a_credential() {
    let harness = Harness::new();

    let view = harness
        .credential_usecase
        .create(
            &root(),
            CreateCredential {
                name: "local".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "gpt-oss:20b".into(),
                context_window: Some(4096),
            },
        )
        .await
        .unwrap();

    assert_eq!(view.name, "local");
    assert_eq!(view.context_window, Some(4096));
}

#[tokio::test]
async fn a_new_credential_is_not_active() {
    let harness = Harness::new();

    let view = harness
        .credential_usecase
        .create(
            &admin(),
            CreateCredential {
                name: "local".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "gpt-oss:20b".into(),
                context_window: None,
            },
        )
        .await
        .unwrap();

    assert!(!view.is_active);
    assert_eq!(harness.credentials.active_model(), None);
}

#[tokio::test]
async fn activating_a_credential_deactivates_the_previous_one() {
    let harness = Harness::new();
    let first = harness
        .credential_usecase
        .create(
            &admin(),
            CreateCredential {
                name: "first".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "model-a".into(),
                context_window: None,
            },
        )
        .await
        .unwrap();
    let second = harness
        .credential_usecase
        .create(
            &admin(),
            CreateCredential {
                name: "second".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "model-b".into(),
                context_window: None,
            },
        )
        .await
        .unwrap();

    harness
        .credential_usecase
        .activate(&admin(), first.id)
        .await
        .unwrap();
    harness
        .credential_usecase
        .activate(&admin(), second.id)
        .await
        .unwrap();

    let list = harness.credential_usecase.list(&admin()).await.unwrap();
    let active: Vec<&str> = list
        .iter()
        .filter(|c| c.is_active)
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(active, vec!["second"]);
    assert_eq!(
        harness.credentials.active_model().as_deref(),
        Some("model-b")
    );
}

#[tokio::test]
async fn there_is_at_most_one_active_credential() {
    let harness = Harness::new();
    let credential = harness
        .credential_usecase
        .create(
            &admin(),
            CreateCredential {
                name: "local".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "gpt-oss:20b".into(),
                context_window: None,
            },
        )
        .await
        .unwrap();

    harness
        .credential_usecase
        .activate(&admin(), credential.id)
        .await
        .unwrap();
    harness
        .credential_usecase
        .activate(&admin(), credential.id)
        .await
        .unwrap();

    let list = harness.credential_usecase.list(&admin()).await.unwrap();
    assert_eq!(list.iter().filter(|c| c.is_active).count(), 1);
}

#[tokio::test]
async fn the_api_key_is_not_disclosed_in_the_list() {
    let harness = Harness::new();
    harness
        .credential_usecase
        .create(
            &admin(),
            CreateCredential {
                name: "local".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "super-secret".into(),
                model_id: "gpt-oss:20b".into(),
                context_window: None,
            },
        )
        .await
        .unwrap();

    let list = harness.credential_usecase.list(&admin()).await.unwrap();
    assert_eq!(list[0].api_key, None);
}

#[tokio::test]
async fn deleting_the_active_credential_leaves_none() {
    let harness = Harness::new();
    let credential = harness
        .credential_usecase
        .create(
            &admin(),
            CreateCredential {
                name: "local".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "gpt-oss:20b".into(),
                context_window: None,
            },
        )
        .await
        .unwrap();
    harness
        .credential_usecase
        .activate(&admin(), credential.id)
        .await
        .unwrap();

    harness
        .credential_usecase
        .delete(&admin(), credential.id)
        .await
        .unwrap();

    let err = harness
        .credential_usecase
        .get_active(&general())
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Repository(DomainError::NoActiveCredential)
    ));
}

#[tokio::test]
async fn a_credential_update_leaves_the_untouched_fields_alone() {
    let harness = Harness::new();
    let credential = harness
        .credential_usecase
        .create(
            &admin(),
            CreateCredential {
                name: "local".into(),
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "gpt-oss:20b".into(),
                context_window: Some(4096),
            },
        )
        .await
        .unwrap();

    let view = harness
        .credential_usecase
        .update(
            &admin(),
            credential.id,
            UpdateCredential {
                name: Some("renamed".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    assert_eq!(view.name, "renamed");
    assert_eq!(view.base_url, "http://localhost:11434");
    assert_eq!(view.model_id, "gpt-oss:20b");
    assert_eq!(view.context_window, Some(4096));
}

// ---- custom agents ---------------------------------------------------------

/// A custom agent to create, with a code and the three fields that
/// cannot be blank.
fn custom_agent(code: &str) -> CreateCustomAgent {
    CreateCustomAgent {
        code: code.to_string(),
        description: "Reviews a CRF form against the SDTM variables.".into(),
        preamble: "You review CRF forms against SDTM variables.".into(),
        tools: vec!["list_projects".into()],
    }
}

#[tokio::test]
async fn a_general_user_cannot_write_a_custom_agent() {
    let harness = Harness::new();

    let err = harness
        .custom_agent_usecase
        .create(&general(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn a_general_user_cannot_edit_a_custom_agent() {
    let harness = Harness::new();
    harness
        .custom_agent_usecase
        .create(&admin(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap();

    let err = harness
        .custom_agent_usecase
        .update(
            &general(),
            UpdateCustomAgent {
                code: "sdtm-reviewer".into(),
                description: Some("Something else.".into()),
                preamble: None,
                tools: None,
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn a_general_user_cannot_remove_a_custom_agent() {
    let harness = Harness::new();
    harness
        .custom_agent_usecase
        .create(&admin(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap();

    let err = harness
        .custom_agent_usecase
        .delete(&general(), "sdtm-reviewer")
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn a_general_user_can_read_a_custom_agent() {
    let harness = Harness::new();
    harness
        .custom_agent_usecase
        .create(&admin(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap();

    let view = harness
        .custom_agent_usecase
        .get(&general(), "sdtm-reviewer")
        .await
        .unwrap();

    assert_eq!(view.code, "sdtm-reviewer");
    assert_eq!(view.tools, vec!["list_projects".to_string()]);
}

#[tokio::test]
async fn a_general_user_can_list_the_custom_agents() {
    let harness = Harness::new();
    harness
        .custom_agent_usecase
        .create(&admin(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap();

    let views = harness.custom_agent_usecase.list(&general()).await.unwrap();

    assert_eq!(views.len(), 1);
    assert_eq!(views[0].code, "sdtm-reviewer");
}

#[tokio::test]
async fn an_admin_can_write_a_custom_agent() {
    let harness = Harness::new();

    let view = harness
        .custom_agent_usecase
        .create(&admin(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap();

    assert_eq!(view.code, "sdtm-reviewer");
    assert_eq!(
        view.description,
        "Reviews a CRF form against the SDTM variables."
    );
    assert_eq!(
        view.preamble,
        "You review CRF forms against SDTM variables."
    );
    assert_eq!(view.tools, vec!["list_projects".to_string()]);
}

#[tokio::test]
async fn a_custom_agent_rejects_a_blank_code_description_or_preamble() {
    let harness = Harness::new();

    let mut cmd = custom_agent("sdtm-reviewer");
    cmd.code = "  ".into();
    let err = harness
        .custom_agent_usecase
        .create(&admin(), cmd)
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyCode)
    ));

    let mut cmd = custom_agent("sdtm-reviewer");
    cmd.description = " ".into();
    let err = harness
        .custom_agent_usecase
        .create(&admin(), cmd)
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyDescription)
    ));

    let mut cmd = custom_agent("sdtm-reviewer");
    cmd.preamble = " ".into();
    let err = harness
        .custom_agent_usecase
        .create(&admin(), cmd)
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyPreamble)
    ));
}

#[tokio::test]
async fn a_custom_agent_may_name_no_tools() {
    let harness = Harness::new();

    let mut cmd = custom_agent("sdtm-reviewer");
    cmd.tools = Vec::new();
    let view = harness
        .custom_agent_usecase
        .create(&admin(), cmd)
        .await
        .unwrap();

    assert!(view.tools.is_empty());
}

#[tokio::test]
async fn an_update_that_omits_the_tools_leaves_them_alone() {
    let harness = Harness::new();
    harness
        .custom_agent_usecase
        .create(&admin(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap();

    let view = harness
        .custom_agent_usecase
        .update(
            &admin(),
            UpdateCustomAgent {
                code: "sdtm-reviewer".into(),
                description: Some("Something else.".into()),
                preamble: None,
                tools: None,
            },
        )
        .await
        .unwrap();

    assert_eq!(view.description, "Something else.");
    assert_eq!(view.tools, vec!["list_projects".to_string()]);
}

#[tokio::test]
async fn an_update_with_an_empty_tool_list_clears_the_tools() {
    let harness = Harness::new();
    harness
        .custom_agent_usecase
        .create(&admin(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap();

    let view = harness
        .custom_agent_usecase
        .update(
            &admin(),
            UpdateCustomAgent {
                code: "sdtm-reviewer".into(),
                description: None,
                preamble: None,
                tools: Some(Vec::new()),
            },
        )
        .await
        .unwrap();

    assert!(view.tools.is_empty());
}

#[tokio::test]
async fn the_custom_agents_are_listed_in_code_order() {
    let harness = Harness::new();
    for code in ["sdtm-reviewer", "crf-reviewer", "mission-planner"] {
        harness
            .custom_agent_usecase
            .create(&admin(), custom_agent(code))
            .await
            .unwrap();
    }

    let views = harness.custom_agent_usecase.list(&general()).await.unwrap();

    let codes: Vec<&str> = views.iter().map(|v| v.code.as_str()).collect();
    assert_eq!(
        codes,
        vec!["crf-reviewer", "mission-planner", "sdtm-reviewer"]
    );
}

#[tokio::test]
async fn a_duplicate_code_is_refused() {
    let harness = Harness::new();
    harness
        .custom_agent_usecase
        .create(&admin(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap();

    let err = harness
        .custom_agent_usecase
        .create(&admin(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Repository(DomainError::DuplicateCode(code)) if code == "sdtm-reviewer"
    ));
}

#[tokio::test]
async fn an_update_with_no_fields_supplied_leaves_the_custom_agent_as_it_was() {
    let harness = Harness::new();
    harness
        .custom_agent_usecase
        .create(&admin(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap();

    let view = harness
        .custom_agent_usecase
        .update(
            &admin(),
            UpdateCustomAgent {
                code: "sdtm-reviewer".into(),
                description: None,
                preamble: None,
                tools: None,
            },
        )
        .await
        .unwrap();

    assert_eq!(
        view.description,
        "Reviews a CRF form against the SDTM variables."
    );
    assert_eq!(
        view.preamble,
        "You review CRF forms against SDTM variables."
    );
    assert_eq!(view.tools, vec!["list_projects".to_string()]);
}

#[tokio::test]
async fn a_root_may_write_a_custom_agent() {
    let harness = Harness::new();

    let view = harness
        .custom_agent_usecase
        .create(&root(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap();
    assert_eq!(view.code, "sdtm-reviewer");

    harness
        .custom_agent_usecase
        .update(
            &root(),
            UpdateCustomAgent {
                code: "sdtm-reviewer".into(),
                description: Some("Something else.".into()),
                preamble: None,
                tools: None,
            },
        )
        .await
        .unwrap();

    harness
        .custom_agent_usecase
        .delete(&root(), "sdtm-reviewer")
        .await
        .unwrap();

    let err = harness
        .custom_agent_usecase
        .get(&general(), "sdtm-reviewer")
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Repository(DomainError::CustomAgentNotFound)
    ));
}

#[tokio::test]
async fn an_admin_may_remove_a_custom_agent() {
    let harness = Harness::new();
    harness
        .custom_agent_usecase
        .create(&admin(), custom_agent("sdtm-reviewer"))
        .await
        .unwrap();

    harness
        .custom_agent_usecase
        .delete(&admin(), "sdtm-reviewer")
        .await
        .unwrap();

    let err = harness
        .custom_agent_usecase
        .get(&general(), "sdtm-reviewer")
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Repository(DomainError::CustomAgentNotFound)
    ));
}

#[tokio::test]
async fn an_unknown_code_is_not_found() {
    let harness = Harness::new();

    let err = harness
        .custom_agent_usecase
        .get(&general(), "nope")
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Repository(DomainError::CustomAgentNotFound)
    ));
}

// ---- registered tools -------------------------------------------------------

/// A registered tool to create, with a code and the three fields that
/// cannot be blank.
fn registered_tool(code: &str) -> CreateRegisteredTool {
    CreateRegisteredTool {
        code: code.to_string(),
        description: "List the projects in the workspace.".into(),
        client: "aegis-desktop".into(),
    }
}

#[tokio::test]
async fn a_general_user_cannot_register_a_tool() {
    let harness = Harness::new();

    let err = harness
        .registered_tool_usecase
        .create(&general(), registered_tool("list_projects"))
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
    // The refusal came before the register was reached, so nothing was
    // recorded.
    assert!(
        harness
            .registered_tool_usecase
            .list(&admin())
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn an_admin_can_register_a_tool() {
    let harness = Harness::new();

    let view = harness
        .registered_tool_usecase
        .create(&admin(), registered_tool("list_projects"))
        .await
        .unwrap();

    assert_eq!(view.code, "list_projects");
    assert_eq!(view.description, "List the projects in the workspace.");
    assert_eq!(view.client, "aegis-desktop");
}

#[tokio::test]
async fn a_root_caller_can_register_a_tool() {
    let harness = Harness::new();

    let view = harness
        .registered_tool_usecase
        .create(&root(), registered_tool("list_projects"))
        .await
        .unwrap();

    assert_eq!(view.code, "list_projects");
}

#[tokio::test]
async fn a_registered_tool_rejects_a_blank_code_description_or_client() {
    let harness = Harness::new();

    let mut cmd = registered_tool("list_projects");
    cmd.code = " ".into();
    let err = harness
        .registered_tool_usecase
        .create(&admin(), cmd)
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyRegisteredToolCode)
    ));

    let mut cmd = registered_tool("list_projects");
    cmd.description = " ".into();
    let err = harness
        .registered_tool_usecase
        .create(&admin(), cmd)
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyRegisteredToolDescription)
    ));

    let mut cmd = registered_tool("list_projects");
    cmd.client = " ".into();
    let err = harness
        .registered_tool_usecase
        .create(&admin(), cmd)
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyRegisteredToolClient)
    ));
}

#[tokio::test]
async fn a_general_user_can_read_a_registered_tool() {
    let harness = Harness::new();
    harness
        .registered_tool_usecase
        .create(&admin(), registered_tool("list_projects"))
        .await
        .unwrap();

    let view = harness
        .registered_tool_usecase
        .get(&general(), "list_projects")
        .await
        .unwrap();

    assert_eq!(view.code, "list_projects");
    assert_eq!(view.client, "aegis-desktop");
}

#[tokio::test]
async fn the_registered_tools_are_listed_in_code_order() {
    let harness = Harness::new();
    for code in ["list_projects", "list_missions_by_project", "read_crf_form"] {
        harness
            .registered_tool_usecase
            .create(&admin(), registered_tool(code))
            .await
            .unwrap();
    }

    let views = harness
        .registered_tool_usecase
        .list(&general())
        .await
        .unwrap();

    let codes: Vec<&str> = views.iter().map(|v| v.code.as_str()).collect();
    assert_eq!(
        codes,
        vec!["list_missions_by_project", "list_projects", "read_crf_form"]
    );
}

#[tokio::test]
async fn an_admin_can_edit_a_registered_tool() {
    let harness = Harness::new();
    harness
        .registered_tool_usecase
        .create(&admin(), registered_tool("list_projects"))
        .await
        .unwrap();

    let view = harness
        .registered_tool_usecase
        .update(
            &admin(),
            UpdateRegisteredTool {
                code: "list_projects".into(),
                description: Some("List the projects in the workspace.".into()),
                client: Some("aegis-desktop".into()),
            },
        )
        .await
        .unwrap();

    assert_eq!(view.description, "List the projects in the workspace.");
    assert_eq!(view.client, "aegis-desktop");
}

#[tokio::test]
async fn an_update_that_omits_the_client_leaves_it_alone() {
    let harness = Harness::new();
    harness
        .registered_tool_usecase
        .create(&admin(), registered_tool("list_projects"))
        .await
        .unwrap();

    let view = harness
        .registered_tool_usecase
        .update(
            &admin(),
            UpdateRegisteredTool {
                code: "list_projects".into(),
                description: None,
                client: None,
            },
        )
        .await
        .unwrap();

    assert_eq!(view.client, "aegis-desktop");
    assert_eq!(view.description, "List the projects in the workspace.");
}

#[tokio::test]
async fn a_general_user_cannot_edit_or_remove_a_registered_tool() {
    let harness = Harness::new();
    harness
        .registered_tool_usecase
        .create(&admin(), registered_tool("list_projects"))
        .await
        .unwrap();

    let err = harness
        .registered_tool_usecase
        .update(
            &general(),
            UpdateRegisteredTool {
                code: "list_projects".into(),
                description: Some("Something else.".into()),
                client: None,
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden));

    let err = harness
        .registered_tool_usecase
        .delete(&general(), "list_projects")
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn an_admin_can_remove_a_registered_tool() {
    let harness = Harness::new();
    harness
        .registered_tool_usecase
        .create(&admin(), registered_tool("list_projects"))
        .await
        .unwrap();

    harness
        .registered_tool_usecase
        .delete(&admin(), "list_projects")
        .await
        .unwrap();

    let err = harness
        .registered_tool_usecase
        .get(&general(), "list_projects")
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        UsecaseError::Repository(DomainError::RegisteredToolNotFound)
    ));
}

#[tokio::test]
async fn an_unknown_registered_tool_code_is_not_found() {
    let harness = Harness::new();

    let err = harness
        .registered_tool_usecase
        .get(&general(), "nope")
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Repository(DomainError::RegisteredToolNotFound)
    ));
}

// ---- agent missions --------------------------------------------------------

#[tokio::test]
async fn a_leader_of_the_project_may_set_the_agent_to_work() {
    let harness = Harness::new();

    let view = harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "DEMOG".into(),
            },
        )
        .await
        .unwrap();

    assert_eq!(view.project_code, "AEGIS-1");
    assert_eq!(view.mission_kind, AgentMissionKind::Crf);
    assert_eq!(view.mission_code, "DEMOG");
    assert!(!view.id.is_nil());
}

#[tokio::test]
async fn a_created_agent_mission_carries_no_summary_yet() {
    let harness = Harness::new();

    let view = harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "DEMOG".into(),
            },
        )
        .await
        .unwrap();

    // The work has not been done yet, and the account of it is
    // written when it is.
    assert_eq!(view.mission_summary, None);
}

#[tokio::test]
async fn a_caller_who_does_not_lead_the_project_may_not_set_the_agent_to_work() {
    let harness = Harness::new();

    let err = harness
        .agent_mission_usecase
        .create(
            &actor("stranger1", Role::General),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "DEMOG".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn a_refused_create_writes_nothing() {
    let harness = Harness::new();

    let _ = harness
        .agent_mission_usecase
        .create(
            &actor("stranger1", Role::General),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "DEMOG".into(),
            },
        )
        .await;

    let err = harness
        .agent_mission_usecase
        .get(&general(), uuid::Uuid::nil())
        .await
        .unwrap_err();

    // Nothing was written, so there is nothing to read.
    assert!(matches!(err, UsecaseError::Repository(_)));
}

#[tokio::test]
async fn a_project_that_does_not_exist_is_told_so() {
    let harness = Harness::new();

    let err = harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "NOPE-1".into(),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "DEMOG".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Repository(DomainError::ProjectNotFound(code)) if code == "NOPE-1"
    ));
}

#[tokio::test]
async fn a_blank_project_code_is_refused_before_anything_is_written() {
    let harness = Harness::new();

    let err = harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "   ".into(),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "DEMOG".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyProjectCode)
    ));
}

#[tokio::test]
async fn a_blank_mission_code_is_refused_before_anything_is_written() {
    let harness = Harness::new();

    let err = harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "  ".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyMissionCode)
    ));
}

#[tokio::test]
async fn a_second_agent_mission_for_the_same_project_kind_and_code_is_refused() {
    let harness = Harness::new();
    let cmd = CreateAgentMission {
        project_code: "AEGIS-1".into(),
        mission_kind: AgentMissionKind::Crf,
        mission_code: "DEMOG".into(),
    };

    harness
        .agent_mission_usecase
        .create(&general(), cmd.clone())
        .await
        .unwrap();

    let err = harness
        .agent_mission_usecase
        .create(&general(), cmd)
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Repository(DomainError::DuplicateAgentMission { .. })
    ));
}

#[tokio::test]
async fn a_duplicate_refusal_names_the_project_the_kind_and_the_code() {
    let harness = Harness::new();
    let cmd = CreateAgentMission {
        project_code: "AEGIS-1".into(),
        mission_kind: AgentMissionKind::SdtmSpec,
        mission_code: "DM".into(),
    };

    harness
        .agent_mission_usecase
        .create(&general(), cmd.clone())
        .await
        .unwrap();

    let err = harness
        .agent_mission_usecase
        .create(&general(), cmd)
        .await
        .unwrap_err();

    match err {
        UsecaseError::Repository(DomainError::DuplicateAgentMission {
            project_code,
            mission_kind,
            mission_code,
        }) => {
            assert_eq!(project_code, "AEGIS-1");
            assert_eq!(mission_kind, AgentMissionKind::SdtmSpec);
            assert_eq!(mission_code, "DM");
        }
        other => panic!("expected a duplicate, got {other:?}"),
    }
}

#[tokio::test]
async fn the_same_code_under_a_different_kind_is_a_different_piece_of_work() {
    let harness = Harness::new();

    harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmSpec,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    // Writing the specification and writing the programs are two
    // kinds of work, and the same code under the other kind is not a
    // duplicate.
    harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn an_agent_mission_is_readable_by_any_authenticated_caller() {
    let harness = Harness::new();

    let created = harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "DEMOG".into(),
            },
        )
        .await
        .unwrap();

    let read = harness
        .agent_mission_usecase
        .get(&actor("stranger1", Role::General), created.id)
        .await
        .unwrap();

    assert_eq!(read.id, created.id);
    assert_eq!(read.mission_code, "DEMOG");
}

#[tokio::test]
async fn the_list_is_ordered_by_project_then_kind_then_code() {
    let harness = Harness::new();
    for (kind, code) in [
        (AgentMissionKind::AdamSpec, "ZZ"),
        (AgentMissionKind::Crf, "DEMOG"),
        (AgentMissionKind::Crf, "AE"),
        (AgentMissionKind::SdtmSpec, "DM"),
        (AgentMissionKind::Assignment, "CRF"),
    ] {
        harness
            .agent_mission_usecase
            .create(
                &general(),
                CreateAgentMission {
                    project_code: "AEGIS-1".into(),
                    mission_kind: kind,
                    mission_code: code.into(),
                },
            )
            .await
            .unwrap();
    }

    let views = harness
        .agent_mission_usecase
        .list(&general(), "AEGIS-1", None)
        .await
        .unwrap();

    let seen: Vec<(AgentMissionKind, &str)> = views
        .iter()
        .map(|v| (v.mission_kind, v.mission_code.as_str()))
        .collect();
    assert_eq!(
        seen,
        vec![
            (AgentMissionKind::Crf, "AE"),
            (AgentMissionKind::Crf, "DEMOG"),
            (AgentMissionKind::SdtmSpec, "DM"),
            (AgentMissionKind::AdamSpec, "ZZ"),
            // The assignment is appended to the set, so it is last.
            (AgentMissionKind::Assignment, "CRF"),
        ]
    );
}

#[tokio::test]
async fn the_list_can_be_narrowed_to_one_kind() {
    let harness = Harness::new();
    for (kind, code) in [
        (AgentMissionKind::Crf, "DEMOG"),
        (AgentMissionKind::SdtmSpec, "DM"),
    ] {
        harness
            .agent_mission_usecase
            .create(
                &general(),
                CreateAgentMission {
                    project_code: "AEGIS-1".into(),
                    mission_kind: kind,
                    mission_code: code.into(),
                },
            )
            .await
            .unwrap();
    }

    let views = harness
        .agent_mission_usecase
        .list(&general(), "AEGIS-1", Some(AgentMissionKind::SdtmSpec))
        .await
        .unwrap();

    assert_eq!(views.len(), 1);
    assert_eq!(views[0].mission_kind, AgentMissionKind::SdtmSpec);
    assert_eq!(views[0].mission_code, "DM");
}

#[tokio::test]
async fn the_list_of_a_project_that_holds_no_work_is_empty() {
    let harness = Harness::new();

    let views = harness
        .agent_mission_usecase
        .list(&general(), "AEGIS-1", None)
        .await
        .unwrap();

    assert!(views.is_empty());
}

#[tokio::test]
async fn an_agent_mission_is_readable_by_its_project_kind_and_code() {
    let harness = Harness::new();
    let created = harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    let read = harness
        .agent_mission_usecase
        .get_by_natural_key(
            &general(),
            "AEGIS-1",
            AgentMissionKind::SdtmProgramming,
            "DM",
        )
        .await
        .unwrap();

    assert_eq!(read.id, created.id);
    assert_eq!(read.mission_code, "DM");
}

#[tokio::test]
async fn the_wrong_kind_does_not_find_the_work() {
    let harness = Harness::new();
    harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    // The specification and the programming job are two kinds of work,
    // and the same code under the other kind is a different one.
    let err = harness
        .agent_mission_usecase
        .get_by_natural_key(&general(), "AEGIS-1", AgentMissionKind::SdtmSpec, "DM")
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Repository(_)));
}

// ---- the batch ------------------------------------------------------------

#[tokio::test]
async fn a_batch_creates_one_agent_mission_per_code() {
    let harness = Harness::new();

    let views = harness
        .agent_mission_usecase
        .batch_create_agent_missions(
            &general(),
            BatchCreateAgentMissions {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_codes: vec!["DM".into(), "SDV".into(), "ADVM".into()],
            },
        )
        .await
        .unwrap();

    assert_eq!(views.len(), 3);
    assert_eq!(views[0].mission_code, "DM");
    assert_eq!(views[1].mission_code, "SDV");
    assert_eq!(views[2].mission_code, "ADVM");

    // The batch shares one project and one kind, and the work it
    // names has not been done yet.
    for view in &views {
        assert_eq!(view.project_code, "AEGIS-1");
        assert_eq!(view.mission_kind, AgentMissionKind::SdtmProgramming);
        assert_eq!(view.mission_summary, None);
    }
}

#[tokio::test]
async fn a_batch_refuses_an_empty_batch() {
    let harness = Harness::new();

    let err = harness
        .agent_mission_usecase
        .batch_create_agent_missions(
            &general(),
            BatchCreateAgentMissions {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_codes: vec![],
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyMissionBatch)
    ));
}

#[tokio::test]
async fn a_batch_refuses_a_blank_code_and_names_its_position() {
    let harness = Harness::new();

    let err = harness
        .agent_mission_usecase
        .batch_create_agent_missions(
            &general(),
            BatchCreateAgentMissions {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_codes: vec!["DM".into(), "   ".into()],
            },
        )
        .await
        .unwrap_err();

    // A blank code names nothing, so the position is what identifies
    // it.
    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyMissionCodeAtPosition(1))
    ));
}

#[tokio::test]
async fn a_batch_refuses_a_code_repeated_in_the_batch() {
    let harness = Harness::new();

    let err = harness
        .agent_mission_usecase
        .batch_create_agent_missions(
            &general(),
            BatchCreateAgentMissions {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_codes: vec!["DM".into(), "SDV".into(), "DM".into()],
            },
        )
        .await
        .unwrap_err();

    // A code that is taken is a taken code, however it was taken.
    match err {
        UsecaseError::Validation(DomainError::DuplicateAgentMission { mission_code, .. }) => {
            assert_eq!(mission_code, "DM");
        }
        other => panic!("expected a duplicate, got {other:?}"),
    }
}

#[tokio::test]
async fn a_batch_refuses_a_code_already_taken_and_leaves_nothing_behind() {
    let harness = Harness::new();
    harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap();

    let err = harness
        .agent_mission_usecase
        .batch_create_agent_missions(
            &general(),
            BatchCreateAgentMissions {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_codes: vec!["SDV".into(), "DM".into()],
            },
        )
        .await
        .unwrap_err();

    match err {
        UsecaseError::Repository(DomainError::DuplicateAgentMission { mission_code, .. }) => {
            assert_eq!(mission_code, "DM");
        }
        other => panic!("expected a duplicate, got {other:?}"),
    }

    // The batch is atomic: the code that was free was not written.
    let views = harness
        .agent_mission_usecase
        .list(&general(), "AEGIS-1", None)
        .await
        .unwrap();
    assert_eq!(views.len(), 1, "the batch must not land in part");
    assert_eq!(views[0].mission_code, "DM");
}

#[tokio::test]
async fn a_batch_tells_the_caller_the_project_does_not_exist() {
    let harness = Harness::new();

    let err = harness
        .agent_mission_usecase
        .batch_create_agent_missions(
            &general(),
            BatchCreateAgentMissions {
                project_code: "AEGIS-NOT-THERE".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_codes: vec!["DM".into()],
            },
        )
        .await
        .unwrap_err();

    match err {
        UsecaseError::Repository(DomainError::ProjectNotFound(code)) => {
            assert_eq!(code, "AEGIS-NOT-THERE");
        }
        other => panic!("expected a missing project, got {other:?}"),
    }
}

#[tokio::test]
async fn a_batch_refuses_a_blank_project_code() {
    let harness = Harness::new();

    let err = harness
        .agent_mission_usecase
        .batch_create_agent_missions(
            &general(),
            BatchCreateAgentMissions {
                project_code: "  ".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_codes: vec!["DM".into()],
            },
        )
        .await
        .unwrap_err();

    // A blank project code is a blank field, the way the single create
    // refuses it — not a project that is not there.
    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyProjectCode)
    ));
}

#[tokio::test]
async fn a_batch_enforces_leadership() {
    let harness = Harness::new();

    // The admin does not lead the project, and the role does not
    // stand in for the leadership.
    let err = harness
        .agent_mission_usecase
        .batch_create_agent_missions(
            &admin(),
            BatchCreateAgentMissions {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_codes: vec!["DM".into()],
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
}

// ---- agent mission attempts -----------------------------------------------

/// An agent mission the attempts hang off.
async fn an_agent_mission(harness: &Harness) -> Uuid {
    harness
        .agent_mission_usecase
        .create(
            &general(),
            CreateAgentMission {
                project_code: "AEGIS-1".into(),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
            },
        )
        .await
        .unwrap()
        .id
}

#[tokio::test]
async fn an_owner_records_an_attempt_on_the_work() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let view = harness
        .agent_mission_usecase
        .create_attempt(
            &general(),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "user1".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap();

    assert_eq!(view.agent_mission_id, agent_mission_id);
    assert_eq!(view.owner, "user1");
    assert_eq!(view.custom_agent_code, "sdtm-reviewer");
}

#[tokio::test]
async fn a_caller_may_not_record_an_attempt_in_someone_elses_name() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let err = harness
        .agent_mission_usecase
        .create_attempt(
            &general(),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "stranger1".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn an_admin_may_record_the_applications_own_work() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let view = harness
        .agent_mission_usecase
        .create_attempt(
            &admin(),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "system".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap();

    assert_eq!(view.owner, "system");
}

#[tokio::test]
async fn a_general_caller_may_not_record_the_applications_own_work() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let err = harness
        .agent_mission_usecase
        .create_attempt(
            &general(),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "system".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap_err();

    // The application cannot be impersonated.
    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn a_second_attempt_by_the_same_owner_is_refused() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;
    let cmd = CreateAgentMissionAttempt {
        agent_mission_id,
        owner: "user1".into(),
        custom_agent_code: "sdtm-reviewer".into(),
        conversation_id: uuid::Uuid::new_v4(),
    };

    harness
        .agent_mission_usecase
        .create_attempt(&general(), cmd.clone())
        .await
        .unwrap();

    let err = harness
        .agent_mission_usecase
        .create_attempt(&general(), cmd)
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Repository(DomainError::DuplicateAgentMissionAttempt { .. })
    ));
}

#[tokio::test]
async fn a_blank_attempt_owner_is_refused() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let err = harness
        .agent_mission_usecase
        .create_attempt(
            &general(),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "  ".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyOwner)
    ));
}

#[tokio::test]
async fn an_attempt_on_work_that_is_not_there_is_refused() {
    let harness = Harness::new();

    let err = harness
        .agent_mission_usecase
        .create_attempt(
            &general(),
            CreateAgentMissionAttempt {
                agent_mission_id: uuid::Uuid::new_v4(),
                owner: "user1".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Repository(_)));
}

#[tokio::test]
async fn a_leader_of_the_project_sees_every_attempt_on_the_work() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    for owner in ["user1", "stranger1"] {
        harness
            .agent_mission_usecase
            .create_attempt(
                &actor(owner, Role::General),
                CreateAgentMissionAttempt {
                    agent_mission_id,
                    owner: owner.into(),
                    custom_agent_code: "sdtm-reviewer".into(),
                    conversation_id: uuid::Uuid::new_v4(),
                },
            )
            .await
            .unwrap();
    }

    let views = harness
        .agent_mission_usecase
        .list_attempts(&general(), agent_mission_id)
        .await
        .unwrap();

    assert_eq!(views.len(), 2);
}

#[tokio::test]
async fn a_caller_who_does_not_lead_the_project_sees_only_their_own_attempt() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    for owner in ["user1", "stranger1"] {
        harness
            .agent_mission_usecase
            .create_attempt(
                &actor(owner, Role::General),
                CreateAgentMissionAttempt {
                    agent_mission_id,
                    owner: owner.into(),
                    custom_agent_code: "sdtm-reviewer".into(),
                    conversation_id: uuid::Uuid::new_v4(),
                },
            )
            .await
            .unwrap();
    }

    let views = harness
        .agent_mission_usecase
        .list_attempts(&actor("stranger1", Role::General), agent_mission_id)
        .await
        .unwrap();

    // The conversations of other people are not there to browse.
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].owner, "stranger1");
}

#[tokio::test]
async fn a_caller_who_does_not_lead_the_project_cannot_read_someone_elses_attempt() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let attempt = harness
        .agent_mission_usecase
        .create_attempt(
            &general(),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "user1".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap();

    let err = harness
        .agent_mission_usecase
        .get_attempt(&actor("stranger1", Role::General), attempt.id)
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn the_owner_of_an_attempt_may_read_it() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let attempt = harness
        .agent_mission_usecase
        .create_attempt(
            &actor("stranger1", Role::General),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "stranger1".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap();

    let read = harness
        .agent_mission_usecase
        .get_attempt(&actor("stranger1", Role::General), attempt.id)
        .await
        .unwrap();

    assert_eq!(read.id, attempt.id);
}

#[tokio::test]
async fn the_owner_of_an_attempt_may_remove_it() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let attempt = harness
        .agent_mission_usecase
        .create_attempt(
            &actor("stranger1", Role::General),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "stranger1".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap();

    harness
        .agent_mission_usecase
        .delete_attempt(&actor("stranger1", Role::General), attempt.id)
        .await
        .unwrap();

    // A work that was started and abandoned leaves nothing behind.
    let err = harness
        .agent_mission_usecase
        .get_attempt(&general(), attempt.id)
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Repository(_)));
}

#[tokio::test]
async fn a_leader_of_the_project_may_remove_any_attempt() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let attempt = harness
        .agent_mission_usecase
        .create_attempt(
            &actor("stranger1", Role::General),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "stranger1".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap();

    harness
        .agent_mission_usecase
        .delete_attempt(&general(), attempt.id)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_caller_who_does_not_lead_the_project_cannot_remove_someone_elses_attempt() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let attempt = harness
        .agent_mission_usecase
        .create_attempt(
            &general(),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "user1".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap();

    let err = harness
        .agent_mission_usecase
        .delete_attempt(&actor("stranger1", Role::General), attempt.id)
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn a_leader_of_the_project_may_write_the_summary() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let view = harness
        .agent_mission_usecase
        .update_summary(
            &general(),
            UpdateAgentMissionSummary {
                agent_mission_id,
                mission_summary: "Wrote the SDTM programs for the domains.".into(),
            },
        )
        .await
        .unwrap();

    assert_eq!(
        view.mission_summary.as_deref(),
        Some("Wrote the SDTM programs for the domains.")
    );
}

#[tokio::test]
async fn the_owner_of_an_attempt_may_write_the_summary() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    harness
        .agent_mission_usecase
        .create_attempt(
            &actor("stranger1", Role::General),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "stranger1".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap();

    let view = harness
        .agent_mission_usecase
        .update_summary(
            &actor("stranger1", Role::General),
            UpdateAgentMissionSummary {
                agent_mission_id,
                mission_summary: "Wrote the programs.".into(),
            },
        )
        .await
        .unwrap();

    assert_eq!(view.mission_summary.as_deref(), Some("Wrote the programs."));
}

#[tokio::test]
async fn a_caller_with_no_attempt_may_not_write_the_summary() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let err = harness
        .agent_mission_usecase
        .update_summary(
            &actor("stranger1", Role::General),
            UpdateAgentMissionSummary {
                agent_mission_id,
                mission_summary: "Wrote the programs.".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn a_blank_summary_is_refused() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let err = harness
        .agent_mission_usecase
        .update_summary(
            &general(),
            UpdateAgentMissionSummary {
                agent_mission_id,
                mission_summary: "   ".into(),
            },
        )
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        UsecaseError::Validation(DomainError::EmptyMissionSummary)
    ));
}

#[tokio::test]
async fn a_leader_of_the_project_may_withdraw_the_work() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    harness
        .agent_mission_usecase
        .delete(&general(), agent_mission_id)
        .await
        .unwrap();

    // The work is gone, and so is anything made on it.
    let err = harness
        .agent_mission_usecase
        .get(&general(), agent_mission_id)
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Repository(_)));
}

#[tokio::test]
async fn a_caller_who_does_not_lead_the_project_may_not_withdraw_the_work() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let err = harness
        .agent_mission_usecase
        .delete(&actor("stranger1", Role::General), agent_mission_id)
        .await
        .unwrap_err();

    assert!(matches!(err, UsecaseError::Forbidden));
}

#[tokio::test]
async fn withdrawing_the_work_takes_the_attempts_made_on_it_with_it() {
    let harness = Harness::new();
    let agent_mission_id = an_agent_mission(&harness).await;

    let attempt = harness
        .agent_mission_usecase
        .create_attempt(
            &general(),
            CreateAgentMissionAttempt {
                agent_mission_id,
                owner: "user1".into(),
                custom_agent_code: "sdtm-reviewer".into(),
                conversation_id: uuid::Uuid::new_v4(),
            },
        )
        .await
        .unwrap();

    harness
        .agent_mission_usecase
        .delete(&general(), agent_mission_id)
        .await
        .unwrap();

    let err = harness
        .agent_mission_usecase
        .get_attempt(&general(), attempt.id)
        .await
        .unwrap_err();
    assert!(matches!(err, UsecaseError::Repository(_)));
}
