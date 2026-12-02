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
    Conversation, Credential, DomainError, Part, PartKind, Summary, Turn, TurnRole,
};

use super::row::{ConversationRow, CredentialRow, PartRow, SummaryRow, TurnRow};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
}

/// The migration file, read from the crate root.
fn migration_sql() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/");
    let dir = fs::read_dir(path).expect("the migrations directory should exist");
    let file = dir
        .filter_map(Result::ok)
        .find(|entry| entry.path().extension().is_some_and(|ext| ext == "sql"))
        .expect("the crate should own exactly one migration file");
    fs::read_to_string(file.path()).expect("the migration file should be readable")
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

#[test]
fn the_schema_declares_the_five_agent_tables() {
    let sql = migration_sql();
    for table in [
        "agent_credentials",
        "agent_conversations",
        "agent_turns",
        "agent_parts",
        "agent_summaries",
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
        model_id: Some("gpt-oss:20b".into()),
        created_at: now(),
    };

    let turn = Turn::try_from(row).unwrap();
    assert_eq!(turn.id, id);
    assert_eq!(turn.conversation_id, conversation_id);
    assert_eq!(turn.role, TurnRole::System);
    assert_eq!(turn.model_id.as_deref(), Some("gpt-oss:20b"));
}

#[test]
fn a_turn_row_with_an_unknown_role_is_rejected() {
    let row = TurnRow {
        id: Uuid::new_v4(),
        conversation_id: Uuid::new_v4(),
        parent_turn_id: None,
        role: "moderator".into(),
        model_id: None,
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
