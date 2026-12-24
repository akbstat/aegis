//! Adapter unit tests for the PostgreSQL storage adapters.
//!
//! These cover the row-to-domain conversions and the schema the
//! adapter depends on. The schema assertions read the migration file
//! as a string, so the column / constraint / trigger set cannot
//! regress silently.

use std::fs;

use uuid::Uuid;

use chrono::{DateTime, TimeZone, Utc};

use crate::domain::{
    AgentMission, AgentMissionAttempt, AgentMissionKind, Conversation, Credential, CustomAgent,
    DomainError, NewBatchedAgentMission, Part, PartKind, RegisteredTool, Summary, Turn, TurnRole,
};

use super::agent_mission_repo::first_skipped_code;
use super::row::{
    AgentMissionAttemptRow, AgentMissionRow, ConversationRow, CredentialRow, CustomAgentRow,
    PartRow, RegisteredToolRow, SummaryRow, TurnRow,
};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
}

/// The crate's migrations, read from the crate root and joined.
///
/// The crate owns more than one migration file, and the sqlx CLI names
/// them — so the whole directory is read, rather than one file by
/// name.
fn migration_sql() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/");
    let dir = fs::read_dir(path).expect("the migrations directory should exist");
    let mut files: Vec<_> = dir
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "sql"))
        .collect();
    files.sort_by_key(|entry| entry.file_name());
    assert!(
        !files.is_empty(),
        "the crate should own at least one migration file"
    );
    files
        .iter()
        .map(|entry| {
            fs::read_to_string(entry.path()).expect("the migration file should be readable")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// ---- schema ---------------------------------------------------------------

/// The body of one `CREATE TABLE` block, from its opening parenthesis
/// to the matching close.
fn table_block(sql: &str, table: &str) -> String {
    let start = sql
        .find(&format!("CREATE TABLE {table} ("))
        .unwrap_or_else(|| panic!("the schema should declare {table}"));
    let rest = &sql[start..];
    let end = rest.find(");").expect("the table block should be closed");
    rest[..end].to_string()
}

/// The statement that declares the check constraint in force.
///
/// The constraint is written when the table is created, and a later
/// migration may write it again — dropping the old one first. The one
/// in force is the *last* one named across the migration files.
fn declaring_statement(sql: &str) -> &str {
    let name = "agent_missions_kind_check";
    let start = sql
        .rfind(name)
        .unwrap_or_else(|| panic!("the schema should check the agent mission's kind"));
    let before = &sql[..start];
    let statement_start = before.rfind(';').map(|end| end + 1).unwrap_or(0);
    &sql[statement_start..]
}

/// The kinds the check constraint in force allows, as they are spelled
/// in the schema.
fn allowed_kinds(sql: &str) -> Vec<&str> {
    let statement = declaring_statement(sql);
    let list_start = statement
        .find("IN (")
        .expect("the kind check should list the kinds it allows");
    let after = &statement[list_start + "IN (".len()..];
    let list_end = after.find(')').expect("the kind list should be closed");
    after[..list_end]
        .split(',')
        .map(|literal| literal.trim().trim_matches('\''))
        .filter(|literal| !literal.is_empty())
        .collect()
}

#[test]
fn the_schema_declares_the_agent_tables() {
    let sql = migration_sql();
    for table in [
        "agent_credentials",
        "agent_conversations",
        "agent_turns",
        "agent_parts",
        "agent_summaries",
        "agent_custom_agents",
        "agent_registered_tools",
        "agent_missions",
    ] {
        assert!(
            sql.contains(&format!("CREATE TABLE {table} (")),
            "the schema should declare {table}"
        );
    }
}

#[test]
fn the_schema_uses_uuid_primary_keys() {
    let sql = migration_sql();
    for table in [
        "agent_credentials",
        "agent_conversations",
        "agent_turns",
        "agent_parts",
        "agent_summaries",
        "agent_missions",
    ] {
        let block = table_block(&sql, table);
        assert!(
            block.contains("UUID PRIMARY KEY"),
            "{table} should key on a UUID"
        );
        // The id column is the primary key, and it is the first one
        // declared inside the block.
        let first_column = block
            .lines()
            .skip(1)
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with("--"))
            .unwrap_or_default();
        assert!(
            first_column.starts_with("id "),
            "{table} should declare its id first, found {first_column:?}"
        );
    }
}

#[test]
fn the_schema_makes_at_most_one_credential_active() {
    let sql = migration_sql();
    assert!(
        sql.contains("CREATE UNIQUE INDEX agent_credentials_one_active_idx"),
        "the partial unique index is what makes 'at most one active' a fact of the data"
    );
    assert!(
        sql.contains("ON agent_credentials ((TRUE))"),
        "the index must cover only the active rows"
    );
    assert!(sql.contains("WHERE is_active"));
}

#[test]
fn the_schema_constrains_a_parts_payload_to_exactly_one_of_text_and_data() {
    let sql = migration_sql();
    assert!(sql.contains("CONSTRAINT agent_parts_text_or_data_check CHECK ("));
    assert!(sql.contains("kind IN ('text', 'reasoning') AND text IS NOT NULL AND data IS NULL"));
    assert!(sql.contains(
        "kind IN ('tool_call', 'tool_result', 'error') AND data IS NOT NULL AND text IS NULL"
    ));
}

#[test]
fn the_schema_constrains_the_turn_roles_and_the_part_kinds() {
    let sql = migration_sql();
    assert!(
        sql.contains("role            TEXT NOT NULL CHECK (role IN ('user', 'agent', 'system'))")
    );
    assert!(sql.contains(
        "kind      TEXT NOT NULL CHECK (kind IN ('text','reasoning','tool_call','tool_result','error'))"
    ));
}

#[test]
fn the_schema_cascades_a_conversation_to_its_turns_parts_and_summaries() {
    let sql = migration_sql();
    assert!(sql.contains(
        "conversation_id UUID NOT NULL REFERENCES agent_conversations(id) ON DELETE CASCADE"
    ));
    assert!(sql.contains("turn_id   UUID NOT NULL REFERENCES agent_turns(id) ON DELETE CASCADE"));
    assert!(sql.contains(
        "conversation_id UUID NOT NULL REFERENCES agent_conversations(id) ON DELETE CASCADE"
    ));
    // The turn tree itself is not cascaded: deleting a turn that has
    // children is refused rather than silently orphaning the branch.
    assert!(sql.contains("parent_turn_id  UUID REFERENCES agent_turns(id),"));
}

#[test]
fn the_schema_keeps_the_conversation_owner_free_of_a_foreign_key() {
    let sql = migration_sql();
    assert!(sql.contains("owner_code           TEXT NOT NULL,"));
    assert!(
        !sql.contains("owner_code TEXT NOT NULL REFERENCES"),
        "the owner is identified by the user's code, not by a foreign key"
    );
}

#[test]
fn the_schema_refreshes_updated_at_with_a_trigger() {
    let sql = migration_sql();
    assert!(sql.contains("CREATE OR REPLACE FUNCTION agent_credentials_set_updated_at()"));
    assert!(sql.contains("CREATE TRIGGER agent_credentials_set_updated_at"));
    assert!(sql.contains("CREATE OR REPLACE FUNCTION agent_conversations_set_updated_at()"));
    assert!(sql.contains("CREATE TRIGGER agent_conversations_set_updated_at"));
}

#[test]
fn the_schema_keys_a_custom_agent_by_its_code() {
    let sql = migration_sql();
    let block = table_block(&sql, "agent_custom_agents");
    assert!(
        block.contains("code        TEXT PRIMARY KEY"),
        "the code is the custom agent's only identity: {block}"
    );
    assert!(
        block.contains("description TEXT NOT NULL"),
        "a custom agent says what it is: {block}"
    );
    assert!(
        block.contains("preamble    TEXT NOT NULL"),
        "a custom agent says how it should behave: {block}"
    );
    assert!(
        block.contains("tools       TEXT[] NOT NULL DEFAULT '{}'"),
        "the tool names are a list, and an empty one is meaningful: {block}"
    );
    assert!(
        block.contains("created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()"),
        "a custom agent is stamped when it is written: {block}"
    );
    assert!(
        block.contains("updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()"),
        "a custom agent is stamped when it changes: {block}"
    );
}

#[test]
fn the_schema_refreshes_a_custom_agents_updated_at_with_a_trigger() {
    let sql = migration_sql();
    assert!(sql.contains("CREATE OR REPLACE FUNCTION agent_custom_agents_set_updated_at()"));
    assert!(sql.contains("CREATE TRIGGER agent_custom_agents_set_updated_at"));
}

#[test]
fn the_schema_keys_a_registered_tool_by_its_code() {
    let sql = migration_sql();
    let block = table_block(&sql, "agent_registered_tools");
    assert!(
        block.contains("code        TEXT PRIMARY KEY"),
        "the code is the registered tool's only identity: {block}"
    );
    assert!(
        block.contains("description TEXT NOT NULL"),
        "a registered tool says what the model reads about it: {block}"
    );
    assert!(
        block.contains("client      TEXT NOT NULL"),
        "a registered tool names the client app that owns it: {block}"
    );
    assert!(
        block.contains("created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()"),
        "a registered tool is stamped when it is written: {block}"
    );
    assert!(
        block.contains("updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()"),
        "a registered tool is stamped when it changes: {block}"
    );
    // The register holds no argument schema: a schema without its body
    // is half a tool.
    assert!(
        !block.contains("parameters") && !block.contains("schema"),
        "the register holds the name and the description only: {block}"
    );
}

#[test]
fn the_schema_refreshes_a_registered_tools_updated_at_with_a_trigger() {
    let sql = migration_sql();
    assert!(sql.contains("CREATE OR REPLACE FUNCTION agent_registered_tools_set_updated_at()"));
    assert!(sql.contains("CREATE TRIGGER agent_registered_tools_set_updated_at"));
}

// ---- row conversions ------------------------------------------------------

#[test]
fn a_conversation_row_becomes_a_conversation() {
    let id = Uuid::new_v4();
    let leaf = Uuid::new_v4();
    let row = ConversationRow {
        id,
        owner_code: "user1".into(),
        title: "New conversation".into(),
        current_leaf_turn_id: Some(leaf),
        created_at: now(),
        updated_at: now(),
    };

    let conversation = Conversation::try_from(row).unwrap();
    assert_eq!(conversation.id, id);
    assert_eq!(conversation.owner_code, "user1");
    assert_eq!(conversation.current_leaf_turn_id, Some(leaf));
}

#[test]
fn a_turn_row_becomes_a_turn() {
    let id = Uuid::new_v4();
    let conversation_id = Uuid::new_v4();
    let row = TurnRow {
        id,
        conversation_id,
        parent_turn_id: None,
        role: "system".into(),
        created_at: now(),
    };

    let turn = Turn::try_from(row).unwrap();
    assert_eq!(turn.id, id);
    assert_eq!(turn.conversation_id, conversation_id);
    assert_eq!(turn.role, TurnRole::System);
}

#[test]
fn a_turn_row_with_an_unknown_role_is_rejected() {
    let row = TurnRow {
        id: Uuid::new_v4(),
        conversation_id: Uuid::new_v4(),
        parent_turn_id: None,
        role: "moderator".into(),
        created_at: now(),
    };

    assert!(Turn::try_from(row).is_err());
}

#[test]
fn a_part_row_becomes_a_part() {
    let row = PartRow {
        id: Uuid::new_v4(),
        turn_id: Uuid::new_v4(),
        ordinal: 0,
        kind: "text".into(),
        text: Some("hello".into()),
        data: None,
    };

    let part = Part::try_from(row).unwrap();
    assert_eq!(part.kind, PartKind::Text);
    assert_eq!(part.text.as_deref(), Some("hello"));
}

#[test]
fn a_part_row_with_an_unknown_kind_is_rejected() {
    let row = PartRow {
        id: Uuid::new_v4(),
        turn_id: Uuid::new_v4(),
        ordinal: 0,
        kind: "sparkle".into(),
        text: Some("hello".into()),
        data: None,
    };

    assert!(Part::try_from(row).is_err());
}

#[test]
fn a_summary_row_becomes_a_summary() {
    let id = Uuid::new_v4();
    let row = SummaryRow {
        id,
        conversation_id: Uuid::new_v4(),
        upto_turn_id: Uuid::new_v4(),
        text: "the gist".into(),
        created_at: now(),
    };

    let summary = Summary::try_from(row).unwrap();
    assert_eq!(summary.id, id);
    assert_eq!(summary.text, "the gist");
}

#[test]
fn a_credential_row_becomes_a_credential() {
    let id = Uuid::new_v4();
    let row = CredentialRow {
        id,
        name: "local".into(),
        base_url: "http://localhost:11434".into(),
        api_key: "super-secret".into(),
        model_id: "gpt-oss:20b".into(),
        context_window: Some(4096),
        is_active: true,
        created_at: now(),
        updated_at: now(),
    };

    let credential = Credential::try_from(row).unwrap();
    assert_eq!(credential.id, id);
    assert_eq!(credential.model_id, "gpt-oss:20b");
    assert_eq!(credential.context_window, Some(4096));
    assert!(credential.is_active);
    // The key never reaches a log line.
    assert!(!format!("{credential:?}").contains("super-secret"));
}

// ---- domain error mapping -------------------------------------------------

#[test]
fn the_domain_error_carries_the_not_found_and_forbidden_cases_apart() {
    // A conversation of someone else is not found, not forbidden.
    assert!(matches!(
        DomainError::ConversationNotFound.to_string().as_str(),
        "conversation not found"
    ));
    assert!(matches!(
        DomainError::CannotForkFirstMessage.to_string().as_str(),
        "the first message of a conversation cannot be forked"
    ));
}

#[test]
fn a_custom_agent_row_becomes_a_custom_agent() {
    let row = CustomAgentRow {
        code: "sdtm-reviewer".into(),
        description: "Reviews a CRF form against the SDTM variables.".into(),
        preamble: "You review CRF forms against SDTM variables.".into(),
        tools: vec!["list_projects".into()],
        created_at: now(),
        updated_at: now(),
    };

    let custom_agent = CustomAgent::try_from(row).unwrap();

    assert_eq!(custom_agent.code, "sdtm-reviewer");
    assert_eq!(
        custom_agent.description,
        "Reviews a CRF form against the SDTM variables."
    );
    assert_eq!(
        custom_agent.preamble,
        "You review CRF forms against SDTM variables."
    );
    assert_eq!(custom_agent.tools, vec!["list_projects".to_string()]);
}

#[test]
fn a_registered_tool_row_becomes_a_registered_tool() {
    let row = RegisteredToolRow {
        code: "list_projects".into(),
        description: "List the projects in the workspace.".into(),
        client: "aegis-desktop".into(),
        created_at: now(),
        updated_at: now(),
    };

    let registered_tool = RegisteredTool::try_from(row).unwrap();

    assert_eq!(registered_tool.code, "list_projects");
    assert_eq!(
        registered_tool.description,
        "List the projects in the workspace."
    );
    assert_eq!(registered_tool.client, "aegis-desktop");
}

// ---- agent missions -------------------------------------------------------

#[test]
fn first_skipped_code_names_the_code_the_insert_did_not_make() {
    let row = |code: &str| AgentMissionRow {
        id: Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap(),
        project_code: "AEGIS-1".into(),
        mission_kind: "crf".into(),
        mission_code: code.into(),
        mission_summary: None,
        created_at: now(),
        updated_at: now(),
    };
    let asked = |code: &str| NewBatchedAgentMission {
        id: Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap(),
        mission_code: code.into(),
        created_at: now(),
    };

    // A code that was already taken was made fewer times than it was
    // asked for.
    let requested = vec![asked("c1"), asked("c2")];
    let inserted = vec![row("c2")];
    assert_eq!(first_skipped_code(&requested, &inserted), Some("c1"));

    // The same, with the taken code last: the code that was NOT taken
    // is not the one named.
    let requested = vec![asked("c1"), asked("c2")];
    let inserted = vec![row("c1")];
    assert_eq!(first_skipped_code(&requested, &inserted), Some("c2"));

    // A code that appears twice in the batch is made once and skipped
    // once — it is still the code to report.
    let requested = vec![asked("c1"), asked("c2"), asked("c1")];
    let inserted = vec![row("c1"), row("c2")];
    assert_eq!(first_skipped_code(&requested, &inserted), Some("c1"));

    // Every requested code was made: nothing was skipped.
    let requested = vec![asked("c1"), asked("c2")];
    let inserted = vec![row("c1"), row("c2")];
    assert_eq!(first_skipped_code(&requested, &inserted), None);
}

#[test]
fn an_agent_mission_row_becomes_an_agent_mission() {
    let row = AgentMissionRow {
        id: Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap(),
        project_code: "AEGIS-1".into(),
        mission_kind: "sdtm_programming".into(),
        mission_code: "DM".into(),
        mission_summary: Some("Wrote the programs.".into()),
        created_at: now(),
        updated_at: now(),
    };

    let agent_mission = AgentMission::try_from(row).unwrap();

    assert_eq!(agent_mission.project_code, "AEGIS-1");
    assert_eq!(
        agent_mission.mission_kind,
        AgentMissionKind::SdtmProgramming
    );
    assert_eq!(agent_mission.mission_code, "DM");
    assert_eq!(
        agent_mission.mission_summary.as_deref(),
        Some("Wrote the programs.")
    );
}

#[test]
fn an_agent_mission_row_with_an_unknown_kind_is_rejected() {
    let row = AgentMissionRow {
        id: Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap(),
        project_code: "AEGIS-1".into(),
        // There is no plain "sdtm" agent mission, only a specification
        // or a programming job.
        mission_kind: "sdtm".into(),
        mission_code: "DM".into(),
        mission_summary: None,
        created_at: now(),
        updated_at: now(),
    };

    assert!(matches!(
        AgentMission::try_from(row),
        Err(DomainError::UnknownAgentMissionKind(_))
    ));
}

#[test]
fn an_agent_mission_attempt_row_becomes_an_agent_mission_attempt() {
    let row = AgentMissionAttemptRow {
        id: Uuid::parse_str("66666666-7777-8888-9999-000000000000").unwrap(),
        agent_mission_id: Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap(),
        owner: "user1".into(),
        custom_agent_code: "sdtm-reviewer".into(),
        conversation_id: Uuid::parse_str("99999999-8888-7777-6666-555555555555").unwrap(),
        created_at: now(),
        updated_at: now(),
    };

    let attempt = AgentMissionAttempt::try_from(row).unwrap();

    assert_eq!(
        attempt.agent_mission_id,
        Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap()
    );
    assert_eq!(attempt.owner, "user1");
    assert_eq!(attempt.custom_agent_code, "sdtm-reviewer");
    assert_eq!(
        attempt.conversation_id,
        Uuid::parse_str("99999999-8888-7777-6666-555555555555").unwrap()
    );
}

#[test]
fn the_schema_names_an_agent_mission_by_its_project_kind_and_code() {
    let sql = migration_sql();
    let block = table_block(&sql, "agent_missions");

    assert!(
        block.contains("UNIQUE (project_code, mission_kind, mission_code)"),
        "the project, the kind and the code name the work, and name it together"
    );
}

#[test]
fn the_schema_keeps_the_agent_mission_project_free_of_a_foreign_key() {
    let sql = migration_sql();
    let block = table_block(&sql, "agent_missions");

    assert!(
        block.contains("project_code    TEXT NOT NULL"),
        "the project is a bare value"
    );
    assert!(
        !block.contains("project_code    TEXT NOT NULL REFERENCES"),
        "the projects belong to another crate, and every foreign key points inside its own crate"
    );
}

#[test]
fn the_schema_checks_an_agent_mission_kind_against_the_kinds_the_domain_knows() {
    let sql = migration_sql();

    // The check is the agent mission table's own, not another table's
    // constraint that happens to carry the same name.
    assert!(
        declaring_statement(&sql).contains("TABLE agent_missions"),
        "the kind check should be declared on the agent missions table"
    );

    // The schema and the domain have to agree: a kind the domain knows
    // and the database refuses cannot be written, and a kind the
    // database allows and the domain does not know cannot be read back.
    let mut allowed = allowed_kinds(&sql);
    allowed.sort_unstable();
    let mut known: Vec<&str> = AgentMissionKind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .collect();
    known.sort_unstable();

    assert_eq!(
        allowed, known,
        "the database should allow exactly the kinds the domain knows"
    );
}

#[test]
fn the_schema_keeps_a_blank_agent_mission_summary_out() {
    let sql = migration_sql();
    let block = table_block(&sql, "agent_missions");

    assert!(
        block.contains("CHECK (mission_summary IS NULL OR length(btrim(mission_summary)) > 0)"),
        "an empty summary is not a summary, and 'not done yet' is not 'said nothing'"
    );
}

#[test]
fn the_schema_keeps_a_blank_agent_mission_code_out() {
    let sql = migration_sql();
    let block = table_block(&sql, "agent_missions");

    assert!(
        block.contains("CHECK (length(btrim(mission_code)) > 0)"),
        "a blank code names nothing"
    );
    assert!(
        block.contains("CHECK (length(btrim(project_code)) > 0)"),
        "a blank project code names nothing"
    );
}

#[test]
fn the_schema_refreshes_an_agent_missions_updated_at_with_a_trigger() {
    let sql = migration_sql();

    assert!(
        sql.contains("CREATE TRIGGER agent_missions_set_updated_at"),
        "the trigger is what keeps the timestamp honest on every write path"
    );
    assert!(
        sql.contains("FUNCTION agent_missions_set_updated_at()"),
        "the trigger needs its function"
    );
}

// ---- agent mission attempts -----------------------------------------------

#[test]
fn the_schema_names_an_attempt_by_its_owner_and_its_work() {
    let sql = migration_sql();
    let block = table_block(&sql, "agent_mission_attempts");

    assert!(
        block.contains("UNIQUE (agent_mission_id, owner)"),
        "one owner holds one attempt on one agent mission"
    );
}

#[test]
fn the_schema_points_the_attempt_at_the_conversation_and_the_custom_agent() {
    let sql = migration_sql();
    let block = table_block(&sql, "agent_mission_attempts");

    // The attempt lives in the same crate as the conversation and the
    // custom agent, so both links are real references.
    assert!(
        block.contains("REFERENCES agent_missions(id) ON DELETE CASCADE"),
        "the attempt goes when the work goes"
    );
    assert!(
        block.contains("REFERENCES agent_custom_agents(code) ON DELETE CASCADE"),
        "an attempt names the agent it ran under, and without the agent it says nothing"
    );
    assert!(
        block.contains("REFERENCES agent_conversations(id) ON DELETE CASCADE"),
        "the attempt goes when the conversation it happened in goes"
    );
}

#[test]
fn the_schema_keeps_a_blank_attempt_owner_out() {
    let sql = migration_sql();
    let block = table_block(&sql, "agent_mission_attempts");

    assert!(
        block.contains("CHECK (length(btrim(owner)) > 0)"),
        "an attempt always names who did the work"
    );
    assert!(
        block.contains("CHECK (length(btrim(custom_agent_code)) > 0)"),
        "an attempt always names the agent it ran under"
    );
}

#[test]
fn the_schema_refreshes_an_attempts_updated_at_with_a_trigger() {
    let sql = migration_sql();

    assert!(
        sql.contains("CREATE TRIGGER agent_mission_attempts_set_updated_at"),
        "the trigger is what keeps the timestamp honest on every write path"
    );
}
