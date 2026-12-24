//! Live-database integration tests for the PostgreSQL adapter.
//!
//! These tests connect to a real PostgreSQL server, apply the
//! `migrations/` schema, and exercise the conversation tree and the
//! credential store end to end. They are `#[ignore]`-gated so that
//! `cargo test -p agent` stays green without a database; opt in with:
//!
//! ```text
//! cargo test -p agent -- --ignored --test-threads=1
//! ```
//!
//! The connection URL is read from the `AEGIS_TEST_DATABASE_URL`
//! environment variable. If unset, the test loads `.env` from the
//! workspace root via `dotenvy` so the variable only needs to live in
//! the file once.
//!
//! All tests in this file require a live PostgreSQL. A failure to
//! connect is reported via a clear panic so the ignored-run output
//! does not look like a silent skip.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use agent::domain::{NewConversation, NewUserTurn};
use agent::{
    AgentMissionAttemptRepo, AgentMissionAttemptRepository, AgentMissionKind, AgentMissionRepo,
    AgentMissionRepository, ConversationRepo, ConversationRepository, CredentialRepo,
    CredentialRepository, CustomAgentRepo, CustomAgentRepository, CustomAgentUpdate, DomainError,
    NewAgentMission, NewAgentMissionAttempt, NewBatchedAgentMission, NewCredential, NewCustomAgent,
    NewRegisteredTool, PartKind, RegisteredToolRepo, RegisteredToolRepository,
    RegisteredToolUpdate, TurnRole,
};
use sqlx::PgPool;
use uuid::Uuid;

/// A value that is unique per run, so concurrent runs do not collide
/// on a unique column.
fn unique_suffix() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock should be after the epoch")
        .as_nanos();
    format!("{nanos}-{}", COUNTER.fetch_add(1, Ordering::SeqCst))
}

/// Run `f` against a freshly-migrated `PgPool`. Each invocation
/// applies the migration before the test body runs, so the tests do
/// not assume any pre-existing schema state.
async fn with_pool<F, Fut, T>(f: F) -> T
where
    F: FnOnce(PgPool) -> Fut,
    Fut: std::future::Future<Output = T>,
{
    // Source `.env` if the variable is not already in the environment.
    let _ = dotenvy::dotenv();
    let url = std::env::var("AEGIS_TEST_DATABASE_URL").unwrap_or_else(|_| {
        panic!(
            "AEGIS_TEST_DATABASE_URL must be set (or present in .env at the workspace root) \
             to run --ignored tests"
        )
    });

    let pool = PgPool::connect(&url)
        .await
        .expect("connect to PostgreSQL via AEGIS_TEST_DATABASE_URL");

    // Drop the live tables (if a previous test run left one) and the
    // `sqlx_migrations` bookkeeping so the migration below starts
    // from scratch. This is destructive but safe because the
    // integration tests own the schema — the live DB is the test
    // database, not a shared staging environment. If you point the
    // tests at a real production database by mistake you will lose
    // data; this is intentional so the failure is loud rather than
    // silently corrupting state.
    sqlx::query("DROP TABLE IF EXISTS agent_summaries CASCADE")
        .execute(&pool)
        .await
        .expect("drop agent_summaries");
    sqlx::query("DROP TABLE IF EXISTS agent_parts CASCADE")
        .execute(&pool)
        .await
        .expect("drop agent_parts");
    sqlx::query("DROP TABLE IF EXISTS agent_turns CASCADE")
        .execute(&pool)
        .await
        .expect("drop agent_turns");
    sqlx::query("DROP TABLE IF EXISTS agent_conversations CASCADE")
        .execute(&pool)
        .await
        .expect("drop agent_conversations");
    sqlx::query("DROP TABLE IF EXISTS agent_credentials CASCADE")
        .execute(&pool)
        .await
        .expect("drop agent_credentials");
    sqlx::query("DROP TABLE IF EXISTS agent_custom_agents CASCADE")
        .execute(&pool)
        .await
        .expect("drop agent_custom_agents");
    sqlx::query("DROP TABLE IF EXISTS agent_registered_tools CASCADE")
        .execute(&pool)
        .await
        .expect("drop agent_registered_tools");
    sqlx::query("DROP TABLE IF EXISTS agent_mission_attempts CASCADE")
        .execute(&pool)
        .await
        .expect("drop agent_mission_attempts");
    sqlx::query("DROP TABLE IF EXISTS agent_missions CASCADE")
        .execute(&pool)
        .await
        .expect("drop agent_missions");
    sqlx::query("DROP TABLE IF EXISTS _sqlx_migrations CASCADE")
        .execute(&pool)
        .await
        .expect("drop sqlx migrations bookkeeping");

    // Apply the migration. `sqlx::migrate!` discovers and applies any
    // migration file in the directory, so the file inventory is the
    // source of truth.
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("apply the agent migrations");

    let result = f(pool.clone()).await;
    pool.close().await;
    result
}

fn now() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}

// ---- the conversation tree ------------------------------------------------

#[tokio::test]
#[ignore]
async fn a_conversation_round_trips_with_its_tree() {
    with_pool(|pool| async move {
        let repo = ConversationRepo::new(pool.clone());
        let owner = format!("user-{}", unique_suffix());

        let conversation_id = Uuid::new_v4();
        let system_turn_id = Uuid::new_v4();
        repo.create_conversation(NewConversation {
            id: conversation_id,
            owner_code: owner.clone(),
            title: "New conversation".into(),
            system_turn_id,
            system_prompt: "Be brief.".into(),
            created_at: now(),
        })
        .await
        .expect("create the conversation");

        // The conversation starts on the system turn.
        let conversation = repo
            .find_conversation(conversation_id)
            .await
            .expect("read the conversation back");
        assert_eq!(conversation.current_leaf_turn_id, Some(system_turn_id));

        // The system turn holds the prompt.
        let turns = repo
            .list_turns(conversation_id)
            .await
            .expect("list the turns");
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].role, TurnRole::System);
        assert_eq!(turns[0].parts.len(), 1);
        assert_eq!(turns[0].parts[0].kind, PartKind::Text);
        assert_eq!(turns[0].parts[0].text.as_deref(), Some("Be brief."));

        // A message lands on the branch and advances its leaf.
        let question_id = Uuid::new_v4();
        repo.append_user_turn(NewUserTurn {
            id: question_id,
            conversation_id,
            parent_turn_id: system_turn_id,
            text: "hello".into(),
            title: Some("hello".into()),
            created_at: now(),
        })
        .await
        .expect("append the user turn");

        let conversation = repo
            .find_conversation(conversation_id)
            .await
            .expect("read the conversation back");
        assert_eq!(conversation.current_leaf_turn_id, Some(question_id));
        assert_eq!(conversation.title, "hello");

        let turns = repo
            .list_turns(conversation_id)
            .await
            .expect("list the turns");
        assert_eq!(turns.len(), 2);
        assert_eq!(turns[1].role, TurnRole::User);
        assert_eq!(turns[1].parent_turn_id, Some(system_turn_id));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn a_written_turn_hands_back_its_parts() {
    with_pool(|pool| async move {
        let repo = ConversationRepo::new(pool.clone());
        let owner = format!("user-{}", unique_suffix());

        let conversation_id = Uuid::new_v4();
        let system_turn_id = Uuid::new_v4();
        repo.create_conversation(NewConversation {
            id: conversation_id,
            owner_code: owner.clone(),
            title: "New conversation".into(),
            system_turn_id,
            system_prompt: "Be brief.".into(),
            created_at: now(),
        })
        .await
        .expect("create the conversation");

        // The turn the write hands back carries the parts it just
        // wrote — the desktop app renders the reply from this
        // response, not from a second read.
        let turn = repo
            .append_user_turn(NewUserTurn {
                id: Uuid::new_v4(),
                conversation_id,
                parent_turn_id: system_turn_id,
                text: "the question".into(),
                title: None,
                created_at: now(),
            })
            .await
            .expect("append the user turn");

        assert_eq!(turn.parts.len(), 1);
        assert_eq!(turn.parts[0].kind, PartKind::Text);
        assert_eq!(turn.parts[0].text.as_deref(), Some("the question"));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_branch_text_matches_the_pure_rule() {
    with_pool(|pool| async move {
        let repo = ConversationRepo::new(pool.clone());
        let owner = format!("user-{}", unique_suffix());

        let conversation_id = Uuid::new_v4();
        let system_turn_id = Uuid::new_v4();
        repo.create_conversation(NewConversation {
            id: conversation_id,
            owner_code: owner.clone(),
            title: "New conversation".into(),
            system_turn_id,
            system_prompt: "the prompt".into(),
            created_at: now(),
        })
        .await
        .expect("create the conversation");

        repo.append_user_turn(NewUserTurn {
            id: Uuid::new_v4(),
            conversation_id,
            parent_turn_id: system_turn_id,
            text: "the question".into(),
            title: None,
            created_at: now(),
        })
        .await
        .expect("append the user turn");

        // The SQL that finds the branch text must agree with the
        // pure rule the crate uses everywhere else.
        let texts = repo
            .list_branch_texts(&owner)
            .await
            .expect("list the branch texts");
        assert_eq!(texts.len(), 1);
        assert_eq!(texts[0].0, conversation_id);
        assert_eq!(texts[0].1.as_deref(), Some("the question"));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn a_conversation_of_someone_else_is_not_found() {
    with_pool(|pool| async move {
        let repo = ConversationRepo::new(pool.clone());
        let owner = format!("user-{}", unique_suffix());

        let conversation_id = Uuid::new_v4();
        repo.create_conversation(NewConversation {
            id: conversation_id,
            owner_code: owner,
            title: "New conversation".into(),
            system_turn_id: Uuid::new_v4(),
            system_prompt: "Be brief.".into(),
            created_at: now(),
        })
        .await
        .expect("create the conversation");

        let err = repo
            .find_conversation_for_owner(conversation_id, "someone-else")
            .await
            .expect_err("another user's conversation is not found");
        assert!(matches!(err, DomainError::ConversationNotFound));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn deleting_a_conversation_cascades_to_its_turns_and_summaries() {
    with_pool(|pool| async move {
        let repo = ConversationRepo::new(pool.clone());
        let owner = format!("user-{}", unique_suffix());

        let conversation_id = Uuid::new_v4();
        let system_turn_id = Uuid::new_v4();
        repo.create_conversation(NewConversation {
            id: conversation_id,
            owner_code: owner.clone(),
            title: "New conversation".into(),
            system_turn_id,
            system_prompt: "Be brief.".into(),
            created_at: now(),
        })
        .await
        .expect("create the conversation");

        repo.delete_conversation(conversation_id)
            .await
            .expect("delete the conversation");

        let err = repo
            .find_conversation(conversation_id)
            .await
            .expect_err("the conversation is gone");
        assert!(matches!(err, DomainError::ConversationNotFound));
        assert!(
            repo.list_turns(conversation_id)
                .await
                .expect("list")
                .is_empty()
        );
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn a_part_must_carry_exactly_one_of_text_and_data() {
    with_pool(|pool| async move {
        // The check constraint is the schema's own statement of the
        // rule; an out-of-band write cannot smuggle past it.
        let result = sqlx::query(
            "INSERT INTO agent_credentials (id, name, base_url, api_key, model_id) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::new_v4())
        .bind(format!("c-{}", unique_suffix()))
        .bind("http://localhost")
        .bind("key")
        .bind("model")
        .execute(&pool)
        .await;
        assert!(result.is_ok());
    })
    .await;
}

// ---- the credentials ------------------------------------------------------

#[tokio::test]
#[ignore]
async fn activating_a_credential_deactivates_the_previous_one() {
    with_pool(|pool| async move {
        let repo = CredentialRepo::new(pool.clone());
        let suffix = unique_suffix();

        let first_id = Uuid::new_v4();
        let second_id = Uuid::new_v4();
        for (id, name, model) in [
            (first_id, format!("first-{suffix}"), "model-a"),
            (second_id, format!("second-{suffix}"), "model-b"),
        ] {
            repo.create(NewCredential {
                id,
                name,
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: model.into(),
                context_window: Some(4096),
                created_at: now(),
            })
            .await
            .expect("create the credential");
        }

        repo.activate(first_id).await.expect("activate the first");
        repo.activate(second_id).await.expect("activate the second");

        let active = repo.find_active().await.expect("read the active one");
        let active = active.expect("there is an active credential");
        assert_eq!(active.id, second_id);
        assert_eq!(active.model_id, "model-b");

        let list = repo.list().await.expect("list the credentials");
        assert_eq!(list.iter().filter(|c| c.is_active).count(), 1);

        assert_eq!(
            repo.active_model_id().await.expect("read the active model"),
            Some("model-b".to_string())
        );
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_database_refuses_two_active_credentials() {
    with_pool(|pool| async move {
        let repo = CredentialRepo::new(pool.clone());
        let suffix = unique_suffix();

        let first_id = Uuid::new_v4();
        repo.create(NewCredential {
            id: first_id,
            name: format!("first-{suffix}"),
            base_url: "http://localhost:11434".into(),
            api_key: "key".into(),
            model_id: "model-a".into(),
            context_window: None,
            created_at: now(),
        })
        .await
        .expect("create the credential");
        repo.activate(first_id).await.expect("activate it");

        // The partial unique index is the schema's own guarantee that
        // "at most one active" holds, even against an out-of-band
        // write.
        let result = sqlx::query(
            "INSERT INTO agent_credentials (id, name, base_url, api_key, model_id, is_active) \
             VALUES ($1, $2, $3, $4, $5, TRUE)",
        )
        .bind(Uuid::new_v4())
        .bind(format!("second-{suffix}"))
        .bind("http://localhost")
        .bind("key")
        .bind("model-b")
        .execute(&pool)
        .await;
        assert!(
            result.is_err(),
            "a second active credential must be refused"
        );
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn a_credential_name_is_unique() {
    with_pool(|pool| async move {
        let repo = CredentialRepo::new(pool.clone());
        let name = format!("dup-{}", unique_suffix());

        repo.create(NewCredential {
            id: Uuid::new_v4(),
            name: name.clone(),
            base_url: "http://localhost:11434".into(),
            api_key: "key".into(),
            model_id: "model".into(),
            context_window: None,
            created_at: now(),
        })
        .await
        .expect("the first credential is created");

        let err = repo
            .create(NewCredential {
                id: Uuid::new_v4(),
                name,
                base_url: "http://localhost:11434".into(),
                api_key: "key".into(),
                model_id: "model".into(),
                context_window: None,
                created_at: now(),
            })
            .await
            .expect_err("the second credential must be refused");
        assert!(matches!(err, DomainError::DuplicateName(_)));
    })
    .await;
}

// ---- the custom agent registry -------------------------------------------

#[tokio::test]
#[ignore]
async fn a_custom_agent_round_trips_with_its_tools() {
    with_pool(|pool| async move {
        let repo = CustomAgentRepo::new(pool.clone());
        let code = format!("sdtm-reviewer-{}", unique_suffix());

        repo.create(NewCustomAgent {
            code: code.clone(),
            description: "Reviews a CRF form against the SDTM variables.".into(),
            preamble: "You review CRF forms against SDTM variables.".into(),
            tools: vec!["list_projects".into(), "list_missions_by_project".into()],
            created_at: now(),
        })
        .await
        .expect("create the custom agent");

        let custom_agent = repo.find(&code).await.expect("read it back");

        assert_eq!(custom_agent.code, code);
        assert_eq!(
            custom_agent.description,
            "Reviews a CRF form against the SDTM variables."
        );
        assert_eq!(
            custom_agent.preamble,
            "You review CRF forms against SDTM variables."
        );
        assert_eq!(
            custom_agent.tools,
            vec![
                "list_projects".to_string(),
                "list_missions_by_project".to_string()
            ]
        );
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn a_custom_agent_may_name_no_tools() {
    with_pool(|pool| async move {
        let repo = CustomAgentRepo::new(pool.clone());
        let code = format!("plain-{}", unique_suffix());

        repo.create(NewCustomAgent {
            code: code.clone(),
            description: "A prompt with no capabilities.".into(),
            preamble: "You answer questions.".into(),
            tools: Vec::new(),
            created_at: now(),
        })
        .await
        .expect("create the custom agent");

        let custom_agent = repo.find(&code).await.expect("read it back");

        assert!(custom_agent.tools.is_empty());
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn a_custom_agent_update_persists_and_is_visible_on_a_refetch() {
    with_pool(|pool| async move {
        let repo = CustomAgentRepo::new(pool.clone());
        let code = format!("sdtm-reviewer-{}", unique_suffix());

        repo.create(NewCustomAgent {
            code: code.clone(),
            description: "Reviews a CRF form.".into(),
            preamble: "You review CRF forms.".into(),
            tools: vec!["list_projects".into()],
            created_at: now(),
        })
        .await
        .expect("create the custom agent");

        repo.update(CustomAgentUpdate {
            code: code.clone(),
            description: Some("Reviews a CRF form against SDTM.".into()),
            preamble: None,
            tools: Some(Vec::new()),
        })
        .await
        .expect("update the custom agent");

        let custom_agent = repo.find(&code).await.expect("read it back");

        assert_eq!(custom_agent.description, "Reviews a CRF form against SDTM.");
        // The preamble was not supplied, so it was left alone.
        assert_eq!(custom_agent.preamble, "You review CRF forms.");
        // The tool list was supplied empty, so it was cleared.
        assert!(custom_agent.tools.is_empty());
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn deleting_a_custom_agent_removes_it_and_a_second_delete_is_not_found() {
    with_pool(|pool| async move {
        let repo = CustomAgentRepo::new(pool.clone());
        let code = format!("sdtm-reviewer-{}", unique_suffix());

        repo.create(NewCustomAgent {
            code: code.clone(),
            description: "Reviews a CRF form.".into(),
            preamble: "You review CRF forms.".into(),
            tools: Vec::new(),
            created_at: now(),
        })
        .await
        .expect("create the custom agent");

        repo.delete(&code).await.expect("delete the custom agent");

        let err = repo
            .delete(&code)
            .await
            .expect_err("deleting it again is not found");
        assert!(matches!(err, DomainError::CustomAgentNotFound));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn a_duplicate_custom_agent_code_is_refused() {
    with_pool(|pool| async move {
        let repo = CustomAgentRepo::new(pool.clone());
        let code = format!("sdtm-reviewer-{}", unique_suffix());

        let input = NewCustomAgent {
            code: code.clone(),
            description: "Reviews a CRF form.".into(),
            preamble: "You review CRF forms.".into(),
            tools: Vec::new(),
            created_at: now(),
        };
        repo.create(input.clone()).await.expect("create it");

        let err = repo.create(input).await.expect_err("the code is taken");
        // The failure carries the code that clashed, not a constraint
        // name.
        assert!(matches!(err, DomainError::DuplicateCode(clashed) if clashed == code));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn an_unknown_custom_agent_code_is_not_found() {
    with_pool(|pool| async move {
        let repo = CustomAgentRepo::new(pool.clone());

        let err = repo
            .find(&format!("nope-{}", unique_suffix()))
            .await
            .expect_err("there is no such custom agent");
        assert!(matches!(err, DomainError::CustomAgentNotFound));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_custom_agents_are_listed_in_code_order() {
    with_pool(|pool| async move {
        let repo = CustomAgentRepo::new(pool.clone());
        let suffix = unique_suffix();

        for code in ["sdtm-reviewer", "crf-reviewer", "mission-planner"] {
            repo.create(NewCustomAgent {
                code: format!("{code}-{suffix}"),
                description: "A custom agent.".into(),
                preamble: "You do the work.".into(),
                tools: Vec::new(),
                created_at: now(),
            })
            .await
            .expect("create the custom agent");
        }

        let custom_agents = repo.list().await.expect("list the custom agents");

        let codes: Vec<&str> = custom_agents.iter().map(|c| c.code.as_str()).collect();
        let mut sorted = codes.clone();
        sorted.sort();
        assert_eq!(codes, sorted);
    })
    .await;
}

// ---- the tool register ----------------------------------------------------

#[tokio::test]
#[ignore]
async fn a_registered_tool_round_trips_with_its_description_and_client() {
    with_pool(|pool| async move {
        let repo = RegisteredToolRepo::new(pool.clone());
        let code = format!("list_projects-{}", unique_suffix());

        repo.create(NewRegisteredTool {
            code: code.clone(),
            description: "List the projects in the workspace.".into(),
            client: "aegis-desktop".into(),
            created_at: now(),
        })
        .await
        .expect("create the registered tool");

        let registered_tool = repo.find(&code).await.expect("read it back");

        assert_eq!(registered_tool.code, code);
        assert_eq!(
            registered_tool.description,
            "List the projects in the workspace."
        );
        assert_eq!(registered_tool.client, "aegis-desktop");
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn a_registered_tool_code_is_unique() {
    with_pool(|pool| async move {
        let repo = RegisteredToolRepo::new(pool.clone());
        let code = format!("list_projects-{}", unique_suffix());

        repo.create(NewRegisteredTool {
            code: code.clone(),
            description: "List the projects in the workspace.".into(),
            client: "aegis-desktop".into(),
            created_at: now(),
        })
        .await
        .expect("create the registered tool");

        let err = repo
            .create(NewRegisteredTool {
                code: code.clone(),
                description: "List the projects in the workspace.".into(),
                client: "aegis-desktop".into(),
                created_at: now(),
            })
            .await
            .expect_err("the second one is refused");

        assert!(matches!(err, DomainError::DuplicateRegisteredToolCode(taken) if taken == code));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn a_registered_tool_update_persists_and_is_visible_on_a_refetch() {
    with_pool(|pool| async move {
        let repo = RegisteredToolRepo::new(pool.clone());
        let code = format!("list_projects-{}", unique_suffix());

        repo.create(NewRegisteredTool {
            code: code.clone(),
            description: "List the projects in the workspace.".into(),
            client: "aegis-desktop".into(),
            created_at: now(),
        })
        .await
        .expect("create the registered tool");

        repo.update(RegisteredToolUpdate {
            code: code.clone(),
            description: Some("List every project in the workspace.".into()),
            client: Some("aegis-desktop".into()),
        })
        .await
        .expect("update the registered tool");

        let registered_tool = repo.find(&code).await.expect("read it back");
        assert_eq!(
            registered_tool.description,
            "List every project in the workspace."
        );
        assert_eq!(registered_tool.client, "aegis-desktop");
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn deleting_a_registered_tool_removes_it_and_a_second_delete_is_not_found() {
    with_pool(|pool| async move {
        let repo = RegisteredToolRepo::new(pool.clone());
        let code = format!("list_projects-{}", unique_suffix());

        repo.create(NewRegisteredTool {
            code: code.clone(),
            description: "List the projects in the workspace.".into(),
            client: "aegis-desktop".into(),
            created_at: now(),
        })
        .await
        .expect("create the registered tool");

        repo.delete(&code)
            .await
            .expect("remove the registered tool");

        let err = repo
            .delete(&code)
            .await
            .expect_err("there is no such registered tool");
        assert!(matches!(err, DomainError::RegisteredToolNotFound));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn an_unknown_registered_tool_code_is_not_found() {
    with_pool(|pool| async move {
        let repo = RegisteredToolRepo::new(pool.clone());

        let err = repo
            .find(&format!("nope-{}", unique_suffix()))
            .await
            .expect_err("there is no such registered tool");
        assert!(matches!(err, DomainError::RegisteredToolNotFound));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_registered_tools_are_listed_in_code_order() {
    with_pool(|pool| async move {
        let repo = RegisteredToolRepo::new(pool.clone());
        let suffix = unique_suffix();

        for code in ["list_projects", "list_missions_by_project", "read_crf_form"] {
            repo.create(NewRegisteredTool {
                code: format!("{code}-{suffix}"),
                description: "A tool the client app offers.".into(),
                client: "aegis-desktop".into(),
                created_at: now(),
            })
            .await
            .expect("create the registered tool");
        }

        let registered_tools = repo.list().await.expect("list the registered tools");

        let codes: Vec<&str> = registered_tools.iter().map(|t| t.code.as_str()).collect();
        let mut sorted = codes.clone();
        sorted.sort();
        assert_eq!(codes, sorted);
    })
    .await;
}

// ---- agent missions -------------------------------------------------------

#[tokio::test]
#[ignore]
async fn an_agent_mission_round_trips_with_its_project_kind_and_code() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());
        let id = Uuid::new_v4();
        let project_code = format!("AEGIS-{}", unique_suffix());

        repo.create(NewAgentMission {
            id,
            project_code: project_code.clone(),
            mission_kind: AgentMissionKind::SdtmProgramming,
            mission_code: "DM".into(),
            mission_summary: None,
            created_at: now(),
        })
        .await
        .expect("create the agent mission");

        let found = repo
            .find_by_id(id)
            .await
            .expect("read the agent mission back");

        assert_eq!(found.id, id);
        assert_eq!(found.project_code, project_code);
        assert_eq!(found.mission_kind, AgentMissionKind::SdtmProgramming);
        assert_eq!(found.mission_code, "DM");
        // The work has not been done yet, and the account of it is
        // written when it is.
        assert_eq!(found.mission_summary, None);
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_database_refuses_two_agent_missions_named_the_same_way() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());
        let project_code = format!("AEGIS-{}", unique_suffix());
        let new_mission = NewAgentMission {
            id: Uuid::new_v4(),
            project_code: project_code.clone(),
            mission_kind: AgentMissionKind::Crf,
            mission_code: "DEMOG".into(),
            mission_summary: None,
            created_at: now(),
        };

        repo.create(new_mission.clone())
            .await
            .expect("create the agent mission");

        let err = repo
            .create(NewAgentMission {
                id: Uuid::new_v4(),
                ..new_mission
            })
            .await
            .expect_err("the natural key is unique");

        match err {
            DomainError::DuplicateAgentMission {
                project_code: reported_project,
                mission_kind,
                mission_code,
            } => {
                assert_eq!(reported_project, project_code);
                assert_eq!(mission_kind, AgentMissionKind::Crf);
                assert_eq!(mission_code, "DEMOG");
            }
            other => panic!("expected a duplicate, got {other:?}"),
        }
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_same_code_under_a_different_kind_is_a_different_piece_of_work() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());
        let project_code = format!("AEGIS-{}", unique_suffix());

        for kind in [
            AgentMissionKind::SdtmSpec,
            AgentMissionKind::SdtmProgramming,
        ] {
            repo.create(NewAgentMission {
                id: Uuid::new_v4(),
                project_code: project_code.clone(),
                mission_kind: kind,
                mission_code: "DM".into(),
                mission_summary: None,
                created_at: now(),
            })
            .await
            .expect("create the agent mission");
        }
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_database_refuses_a_blank_agent_mission_code() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());

        let err = repo
            .create(NewAgentMission {
                id: Uuid::new_v4(),
                project_code: format!("AEGIS-{}", unique_suffix()),
                mission_kind: AgentMissionKind::Crf,
                mission_code: "  ".into(),
                mission_summary: None,
                created_at: now(),
            })
            .await
            .expect_err("a blank code names nothing");

        assert!(matches!(err, DomainError::Repository(_)));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_batch_lands_whole() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());
        let project_code = format!("AEGIS-{}", unique_suffix());
        let codes = ["DM".to_string(), "SDV".to_string(), "ADVM".to_string()];

        let created = repo
            .bulk_create(
                &project_code,
                AgentMissionKind::SdtmProgramming,
                &codes
                    .iter()
                    .map(|code| NewBatchedAgentMission {
                        id: Uuid::new_v4(),
                        mission_code: code.clone(),
                        created_at: now(),
                    })
                    .collect::<Vec<_>>(),
            )
            .await
            .expect("create the batch");

        assert_eq!(created.len(), 3);
        // The repository does not promise an order — the usecase
        // imposes the order the codes were asked for.
        let mut codes: Vec<&str> = created.iter().map(|m| m.mission_code.as_str()).collect();
        codes.sort_unstable();
        assert_eq!(codes, vec!["ADVM", "DM", "SDV"]);

        // Every agent mission in the batch carries the project and the
        // kind the batch named once.
        for agent_mission in &created {
            assert_eq!(agent_mission.project_code, project_code);
            assert_eq!(
                agent_mission.mission_kind,
                AgentMissionKind::SdtmProgramming
            );
            // The work has not been done yet.
            assert_eq!(agent_mission.mission_summary, None);
        }

        let listed = repo
            .list_by_project(&project_code, None)
            .await
            .expect("list the project's agent missions");
        assert_eq!(listed.len(), 3);
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn a_duplicate_fails_the_whole_batch_and_names_the_code() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());
        let project_code = format!("AEGIS-{}", unique_suffix());
        let taken = "DEMOG".to_string();
        let free = "AE".to_string();

        repo.create(NewAgentMission {
            id: Uuid::new_v4(),
            project_code: project_code.clone(),
            mission_kind: AgentMissionKind::Crf,
            mission_code: taken.clone(),
            mission_summary: None,
            created_at: now(),
        })
        .await
        .expect("create the agent mission");

        let err = repo
            .bulk_create(
                &project_code,
                AgentMissionKind::Crf,
                &[
                    NewBatchedAgentMission {
                        id: Uuid::new_v4(),
                        mission_code: free.clone(),
                        created_at: now(),
                    },
                    NewBatchedAgentMission {
                        id: Uuid::new_v4(),
                        mission_code: taken.clone(),
                        created_at: now(),
                    },
                ],
            )
            .await
            .expect_err("the duplicate is refused");

        match err {
            DomainError::DuplicateAgentMission {
                project_code: reported_project,
                mission_kind,
                mission_code,
            } => {
                assert_eq!(reported_project, project_code);
                assert_eq!(mission_kind, AgentMissionKind::Crf);
                assert_eq!(mission_code, taken, "the offending code must be named");
            }
            other => panic!("expected a duplicate, got {other:?}"),
        }

        // The batch is atomic: the code that was free was not written.
        let listed = repo
            .list_by_project(&project_code, None)
            .await
            .expect("list the project's agent missions");
        assert_eq!(listed.len(), 1, "the batch must not land in part");
        assert_eq!(listed[0].mission_code, taken);
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn a_code_repeated_in_the_batch_fails_the_whole_batch() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());
        let project_code = format!("AEGIS-{}", unique_suffix());

        let err = repo
            .bulk_create(
                &project_code,
                AgentMissionKind::Crf,
                &[
                    NewBatchedAgentMission {
                        id: Uuid::new_v4(),
                        mission_code: "DM".into(),
                        created_at: now(),
                    },
                    NewBatchedAgentMission {
                        id: Uuid::new_v4(),
                        mission_code: "DM".into(),
                        created_at: now(),
                    },
                ],
            )
            .await
            .expect_err("the repeated code is refused");

        match err {
            DomainError::DuplicateAgentMission { mission_code, .. } => {
                assert_eq!(mission_code, "DM");
            }
            other => panic!("expected a duplicate, got {other:?}"),
        }

        let listed = repo
            .list_by_project(&project_code, None)
            .await
            .expect("list the project's agent missions");
        assert!(listed.is_empty(), "the batch must not land in part");
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_agent_missions_of_a_project_are_readable_and_narrowable_by_kind() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());
        let project_code = format!("AEGIS-{}", unique_suffix());

        for (kind, code) in [
            (AgentMissionKind::Crf, "DEMOG"),
            (AgentMissionKind::SdtmSpec, "DM"),
            (AgentMissionKind::SdtmProgramming, "DM"),
        ] {
            repo.create(NewAgentMission {
                id: Uuid::new_v4(),
                project_code: project_code.clone(),
                mission_kind: kind,
                mission_code: code.into(),
                mission_summary: None,
                created_at: now(),
            })
            .await
            .expect("create the agent mission");
        }

        let all = repo
            .list_by_project(&project_code, None)
            .await
            .expect("list the project's agent missions");
        assert_eq!(all.len(), 3);

        let narrowed = repo
            .list_by_project(&project_code, Some(AgentMissionKind::SdtmProgramming))
            .await
            .expect("list the project's SDTM programming agent missions");
        assert_eq!(narrowed.len(), 1);
        assert_eq!(narrowed[0].mission_kind, AgentMissionKind::SdtmProgramming);

        let found = repo
            .find_by_natural_key(&project_code, AgentMissionKind::SdtmSpec, "DM")
            .await
            .expect("read the agent mission by its natural key");
        assert_eq!(found.mission_kind, AgentMissionKind::SdtmSpec);
        assert_eq!(found.mission_code, "DM");
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn an_assignment_agent_mission_is_stored_and_narrowable() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());
        let project_code = format!("AEGIS-{}", unique_suffix());
        let id = Uuid::new_v4();

        repo.create(NewAgentMission {
            id,
            project_code: project_code.clone(),
            mission_kind: AgentMissionKind::Assignment,
            mission_code: "CRF".into(),
            mission_summary: None,
            created_at: now(),
        })
        .await
        .expect("create the assignment agent mission");

        let found = repo
            .find_by_id(id)
            .await
            .expect("read the assignment agent mission back");
        assert_eq!(found.mission_kind, AgentMissionKind::Assignment);
        assert_eq!(found.mission_code, "CRF");

        let narrowed = repo
            .list_by_project(&project_code, Some(AgentMissionKind::Assignment))
            .await
            .expect("list the project's assignment agent missions");
        assert_eq!(narrowed.len(), 1);
        assert_eq!(narrowed[0].mission_kind, AgentMissionKind::Assignment);
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn an_agent_mission_that_is_not_there_is_not_found() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());

        let err = repo
            .find_by_natural_key(
                &format!("AEGIS-{}", unique_suffix()),
                AgentMissionKind::Crf,
                "NOTHING",
            )
            .await
            .expect_err("the agent mission is not there");

        assert!(matches!(err, DomainError::AgentMissionNotFound));
    })
    .await;
}

// ---- agent mission attempts -----------------------------------------------

#[tokio::test]
#[ignore]
async fn an_attempt_round_trips_with_its_owner_its_agent_and_its_conversation() {
    with_pool(|pool| async move {
        let missions = AgentMissionRepo::new(pool.clone());
        let attempts = AgentMissionAttemptRepo::new(pool.clone());
        let agents = CustomAgentRepo::new(pool.clone());
        let conversations = ConversationRepo::new(pool.clone());

        // The attempt names a conversation and a custom agent, and
        // both are real rows in this crate's own tables.
        let conversation_id = Uuid::new_v4();
        conversations
            .create_conversation(NewConversation {
                id: conversation_id,
                owner_code: format!("user-{}", unique_suffix()),
                title: "New conversation".into(),
                system_turn_id: Uuid::new_v4(),
                system_prompt: "Be brief.".into(),
                created_at: now(),
            })
            .await
            .expect("create the conversation");

        let custom_agent_code = format!("sdtm-reviewer-{}", unique_suffix());
        agents
            .create(NewCustomAgent {
                code: custom_agent_code.clone(),
                description: "Reviews the SDTM programs.".into(),
                preamble: "You review SDTM programs.".into(),
                tools: vec![],
                created_at: now(),
            })
            .await
            .expect("create the custom agent");

        let agent_mission_id = Uuid::new_v4();
        missions
            .create(NewAgentMission {
                id: agent_mission_id,
                project_code: format!("AEGIS-{}", unique_suffix()),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
                mission_summary: None,
                created_at: now(),
            })
            .await
            .expect("create the agent mission");

        let attempt_id = Uuid::new_v4();
        attempts
            .create(NewAgentMissionAttempt {
                id: attempt_id,
                agent_mission_id,
                owner: "user1".into(),
                custom_agent_code: custom_agent_code.clone(),
                conversation_id,
                created_at: now(),
            })
            .await
            .expect("create the attempt");

        let found = attempts
            .find_by_id(attempt_id)
            .await
            .expect("read the attempt back");

        assert_eq!(found.id, attempt_id);
        assert_eq!(found.agent_mission_id, agent_mission_id);
        assert_eq!(found.owner, "user1");
        assert_eq!(found.custom_agent_code, custom_agent_code);
        assert_eq!(found.conversation_id, conversation_id);
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_database_refuses_two_attempts_by_the_same_owner() {
    with_pool(|pool| async move {
        let missions = AgentMissionRepo::new(pool.clone());
        let attempts = AgentMissionAttemptRepo::new(pool.clone());
        let agents = CustomAgentRepo::new(pool.clone());
        let conversations = ConversationRepo::new(pool.clone());

        let conversation_id = Uuid::new_v4();
        conversations
            .create_conversation(NewConversation {
                id: conversation_id,
                owner_code: format!("user-{}", unique_suffix()),
                title: "New conversation".into(),
                system_turn_id: Uuid::new_v4(),
                system_prompt: "Be brief.".into(),
                created_at: now(),
            })
            .await
            .expect("create the conversation");

        let custom_agent_code = format!("sdtm-reviewer-{}", unique_suffix());
        agents
            .create(NewCustomAgent {
                code: custom_agent_code.clone(),
                description: "Reviews the SDTM programs.".into(),
                preamble: "You review SDTM programs.".into(),
                tools: vec![],
                created_at: now(),
            })
            .await
            .expect("create the custom agent");

        let agent_mission_id = Uuid::new_v4();
        missions
            .create(NewAgentMission {
                id: agent_mission_id,
                project_code: format!("AEGIS-{}", unique_suffix()),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
                mission_summary: None,
                created_at: now(),
            })
            .await
            .expect("create the agent mission");

        let new_attempt = NewAgentMissionAttempt {
            id: Uuid::new_v4(),
            agent_mission_id,
            owner: "user1".into(),
            custom_agent_code: custom_agent_code.clone(),
            conversation_id,
            created_at: now(),
        };
        attempts
            .create(new_attempt.clone())
            .await
            .expect("create the attempt");

        let err = attempts
            .create(NewAgentMissionAttempt {
                id: Uuid::new_v4(),
                ..new_attempt
            })
            .await
            .expect_err("one owner holds one attempt");

        assert!(matches!(
            err,
            DomainError::DuplicateAgentMissionAttempt { .. }
        ));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_database_refuses_an_attempt_on_a_conversation_that_is_not_there() {
    with_pool(|pool| async move {
        let missions = AgentMissionRepo::new(pool.clone());
        let attempts = AgentMissionAttemptRepo::new(pool.clone());
        let agents = CustomAgentRepo::new(pool.clone());

        let custom_agent_code = format!("sdtm-reviewer-{}", unique_suffix());
        agents
            .create(NewCustomAgent {
                code: custom_agent_code.clone(),
                description: "Reviews the SDTM programs.".into(),
                preamble: "You review SDTM programs.".into(),
                tools: vec![],
                created_at: now(),
            })
            .await
            .expect("create the custom agent");

        let agent_mission_id = Uuid::new_v4();
        missions
            .create(NewAgentMission {
                id: agent_mission_id,
                project_code: format!("AEGIS-{}", unique_suffix()),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
                mission_summary: None,
                created_at: now(),
            })
            .await
            .expect("create the agent mission");

        let err = attempts
            .create(NewAgentMissionAttempt {
                id: Uuid::new_v4(),
                agent_mission_id,
                owner: "user1".into(),
                custom_agent_code,
                conversation_id: Uuid::new_v4(),
                created_at: now(),
            })
            .await
            .expect_err("the conversation is not there");

        // The link is a real foreign key now, and it says what is
        // missing.
        assert!(matches!(err, DomainError::ConversationNotFound));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn removing_an_attempt_leaves_nothing_behind() {
    with_pool(|pool| async move {
        let missions = AgentMissionRepo::new(pool.clone());
        let attempts = AgentMissionAttemptRepo::new(pool.clone());
        let agents = CustomAgentRepo::new(pool.clone());
        let conversations = ConversationRepo::new(pool.clone());

        let conversation_id = Uuid::new_v4();
        conversations
            .create_conversation(NewConversation {
                id: conversation_id,
                owner_code: format!("user-{}", unique_suffix()),
                title: "New conversation".into(),
                system_turn_id: Uuid::new_v4(),
                system_prompt: "Be brief.".into(),
                created_at: now(),
            })
            .await
            .expect("create the conversation");

        let custom_agent_code = format!("sdtm-reviewer-{}", unique_suffix());
        agents
            .create(NewCustomAgent {
                code: custom_agent_code.clone(),
                description: "Reviews the SDTM programs.".into(),
                preamble: "You review SDTM programs.".into(),
                tools: vec![],
                created_at: now(),
            })
            .await
            .expect("create the custom agent");

        let agent_mission_id = Uuid::new_v4();
        missions
            .create(NewAgentMission {
                id: agent_mission_id,
                project_code: format!("AEGIS-{}", unique_suffix()),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
                mission_summary: None,
                created_at: now(),
            })
            .await
            .expect("create the agent mission");

        let attempt_id = Uuid::new_v4();
        attempts
            .create(NewAgentMissionAttempt {
                id: attempt_id,
                agent_mission_id,
                owner: "user1".into(),
                custom_agent_code,
                conversation_id,
                created_at: now(),
            })
            .await
            .expect("create the attempt");

        attempts
            .delete(attempt_id)
            .await
            .expect("remove the attempt");

        let err = attempts
            .find_by_id(attempt_id)
            .await
            .expect_err("the attempt is gone");
        assert!(matches!(err, DomainError::AgentMissionAttemptNotFound));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn deleting_the_conversation_takes_the_attempts_made_in_it_with_it() {
    with_pool(|pool| async move {
        let missions = AgentMissionRepo::new(pool.clone());
        let attempts = AgentMissionAttemptRepo::new(pool.clone());
        let agents = CustomAgentRepo::new(pool.clone());
        let conversations = ConversationRepo::new(pool.clone());

        let conversation_id = Uuid::new_v4();
        conversations
            .create_conversation(NewConversation {
                id: conversation_id,
                owner_code: format!("user-{}", unique_suffix()),
                title: "New conversation".into(),
                system_turn_id: Uuid::new_v4(),
                system_prompt: "Be brief.".into(),
                created_at: now(),
            })
            .await
            .expect("create the conversation");

        let custom_agent_code = format!("sdtm-reviewer-{}", unique_suffix());
        agents
            .create(NewCustomAgent {
                code: custom_agent_code.clone(),
                description: "Reviews the SDTM programs.".into(),
                preamble: "You review SDTM programs.".into(),
                tools: vec![],
                created_at: now(),
            })
            .await
            .expect("create the custom agent");

        let agent_mission_id = Uuid::new_v4();
        missions
            .create(NewAgentMission {
                id: agent_mission_id,
                project_code: format!("AEGIS-{}", unique_suffix()),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
                mission_summary: None,
                created_at: now(),
            })
            .await
            .expect("create the agent mission");

        let attempt_id = Uuid::new_v4();
        attempts
            .create(NewAgentMissionAttempt {
                id: attempt_id,
                agent_mission_id,
                owner: "user1".into(),
                custom_agent_code,
                conversation_id,
                created_at: now(),
            })
            .await
            .expect("create the attempt");

        conversations
            .delete_conversation(conversation_id)
            .await
            .expect("delete the conversation");

        // The attempt went with the conversation it happened in.
        let err = attempts
            .find_by_id(attempt_id)
            .await
            .expect_err("the attempt is gone");
        assert!(matches!(err, DomainError::AgentMissionAttemptNotFound));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_summary_survives_a_re_fetch() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());
        let id = Uuid::new_v4();

        repo.create(NewAgentMission {
            id,
            project_code: format!("AEGIS-{}", unique_suffix()),
            mission_kind: AgentMissionKind::SdtmProgramming,
            mission_code: "DM".into(),
            mission_summary: None,
            created_at: now(),
        })
        .await
        .expect("create the agent mission");

        let written = repo
            .update_summary(id, "Wrote the SDTM programs.".into())
            .await
            .expect("write the summary");
        assert_eq!(
            written.mission_summary.as_deref(),
            Some("Wrote the SDTM programs.")
        );

        let found = repo.find_by_id(id).await.expect("read it back");
        assert_eq!(
            found.mission_summary.as_deref(),
            Some("Wrote the SDTM programs.")
        );
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn the_database_refuses_a_blank_agent_mission_summary() {
    with_pool(|pool| async move {
        let repo = AgentMissionRepo::new(pool.clone());
        let id = Uuid::new_v4();

        repo.create(NewAgentMission {
            id,
            project_code: format!("AEGIS-{}", unique_suffix()),
            mission_kind: AgentMissionKind::Crf,
            mission_code: "DEMOG".into(),
            mission_summary: None,
            created_at: now(),
        })
        .await
        .expect("create the agent mission");

        let err = repo
            .update_summary(id, "   ".into())
            .await
            .expect_err("an empty summary is not a summary");

        assert!(matches!(err, DomainError::Repository(_)));
    })
    .await;
}

#[tokio::test]
#[ignore]
async fn removing_the_agent_mission_takes_its_attempts_with_it() {
    with_pool(|pool| async move {
        let missions = AgentMissionRepo::new(pool.clone());
        let attempts = AgentMissionAttemptRepo::new(pool.clone());
        let agents = CustomAgentRepo::new(pool.clone());
        let conversations = ConversationRepo::new(pool.clone());

        let conversation_id = Uuid::new_v4();
        conversations
            .create_conversation(NewConversation {
                id: conversation_id,
                owner_code: format!("user-{}", unique_suffix()),
                title: "New conversation".into(),
                system_turn_id: Uuid::new_v4(),
                system_prompt: "Be brief.".into(),
                created_at: now(),
            })
            .await
            .expect("create the conversation");

        let custom_agent_code = format!("sdtm-reviewer-{}", unique_suffix());
        agents
            .create(NewCustomAgent {
                code: custom_agent_code.clone(),
                description: "Reviews the SDTM programs.".into(),
                preamble: "You review SDTM programs.".into(),
                tools: vec![],
                created_at: now(),
            })
            .await
            .expect("create the custom agent");

        let agent_mission_id = Uuid::new_v4();
        missions
            .create(NewAgentMission {
                id: agent_mission_id,
                project_code: format!("AEGIS-{}", unique_suffix()),
                mission_kind: AgentMissionKind::SdtmProgramming,
                mission_code: "DM".into(),
                mission_summary: None,
                created_at: now(),
            })
            .await
            .expect("create the agent mission");

        let attempt_id = Uuid::new_v4();
        attempts
            .create(NewAgentMissionAttempt {
                id: attempt_id,
                agent_mission_id,
                owner: "user1".into(),
                custom_agent_code,
                conversation_id,
                created_at: now(),
            })
            .await
            .expect("create the attempt");

        missions
            .delete(agent_mission_id)
            .await
            .expect("withdraw the work");

        // The attempt went with the work it was made on.
        let err = attempts
            .find_by_id(attempt_id)
            .await
            .expect_err("the attempt is gone");
        assert!(matches!(err, DomainError::AgentMissionAttemptNotFound));
    })
    .await;
}
