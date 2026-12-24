//! Domain-layer unit tests.
//!
//! Covers the value-object conversions, the invariant enforcement on
//! the constructors, and the pure tree logic — the paths, previews
//! and summary validity that the rest of the crate reads off a
//! conversation's turns.

use chrono::{DateTime, TimeZone, Utc};
use uuid::Uuid;

use crate::domain::{
    AgentMission, AgentMissionAttempt, AgentMissionKind, Conversation, Credential, CustomAgent,
    DomainError, Part, PartKind, RegisteredTool, Summary, Turn, TurnRole, tree,
};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap()
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// A turn with no parts.
fn bare_turn(turn_id: u128, parent: Option<u128>, role: TurnRole) -> Turn {
    Turn::for_repository(id(turn_id), id(1), parent.map(id), role, now(), Vec::new())
}

/// A turn carrying a single text part.
fn text_turn(turn_id: u128, parent: Option<u128>, role: TurnRole, text: &str) -> Turn {
    let mut turn = bare_turn(turn_id, parent, role);
    turn.parts.push(Part::for_repository(
        id(1000 + turn_id),
        0,
        PartKind::Text,
        Some(text.to_string()),
        None,
    ));
    turn
}

// ---- turn roles ----

#[test]
fn turn_role_round_trips_through_its_wire_code() {
    for role in [TurnRole::User, TurnRole::Agent, TurnRole::System] {
        assert_eq!(TurnRole::try_from(role.as_str()).unwrap(), role);
    }
}

#[test]
fn turn_role_rejects_an_unknown_code() {
    assert!(TurnRole::try_from("moderator").is_err());
}

// ---- part kinds ----

#[test]
fn part_kind_round_trips_through_its_wire_code() {
    for kind in [
        PartKind::Text,
        PartKind::Reasoning,
        PartKind::ToolCall,
        PartKind::ToolResult,
        PartKind::Error,
    ] {
        assert_eq!(PartKind::try_from(kind.as_str()).unwrap(), kind);
    }
}

#[test]
fn only_the_prose_kinds_carry_text() {
    assert!(PartKind::Text.is_prose());
    assert!(PartKind::Reasoning.is_prose());
    assert!(!PartKind::ToolCall.is_prose());
    assert!(!PartKind::ToolResult.is_prose());
    assert!(!PartKind::Error.is_prose());
}

// ---- turn invariants ----

#[test]
fn the_system_turn_may_be_a_root_but_may_not_have_a_parent() {
    assert!(Turn::new(id(1), id(1), None, TurnRole::System, now(), Vec::new()).is_ok());

    let err = Turn::new(
        id(1),
        id(1),
        Some(id(2)),
        TurnRole::System,
        now(),
        Vec::new(),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::Repository(_)));
}

#[test]
fn only_the_system_turn_may_be_a_root() {
    let err = Turn::new(id(1), id(1), None, TurnRole::User, now(), Vec::new()).unwrap_err();
    assert!(matches!(err, DomainError::Repository(_)));
}

// ---- part invariants ----

#[test]
fn a_prose_part_carries_text_and_no_data() {
    let part = Part::new(id(1), 0, PartKind::Text, Some("hello".into()), None).unwrap();
    assert_eq!(part.text.as_deref(), Some("hello"));

    let err = Part::new(id(1), 0, PartKind::Text, None, None).unwrap_err();
    assert!(matches!(err, DomainError::EmptyText));

    let err = Part::new(
        id(1),
        0,
        PartKind::Text,
        Some("hello".into()),
        Some(serde_json::json!({})),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::Repository(_)));
}

#[test]
fn a_structured_part_carries_data_and_no_text() {
    let part = Part::new(
        id(1),
        0,
        PartKind::ToolCall,
        None,
        Some(serde_json::json!({"name": "search"})),
    )
    .unwrap();
    assert!(part.data.is_some());

    let err = Part::new(id(1), 0, PartKind::ToolCall, None, None).unwrap_err();
    assert!(matches!(err, DomainError::Repository(_)));

    let err = Part::new(
        id(1),
        0,
        PartKind::ToolCall,
        Some("nope".into()),
        Some(serde_json::json!({})),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::Repository(_)));
}

// ---- conversation ----

#[test]
fn a_conversation_rejects_a_blank_owner_or_title() {
    let err =
        Conversation::new(id(1), "  ".into(), "Title".into(), None, now(), now()).unwrap_err();
    assert!(matches!(err, DomainError::EmptyText));

    let err = Conversation::new(id(1), "u1".into(), " ".into(), None, now(), now()).unwrap_err();
    assert!(matches!(err, DomainError::EmptyName));
}

// ---- custom agent ----

#[test]
fn a_custom_agent_rejects_a_blank_code_description_or_preamble() {
    let err = CustomAgent::new(
        " ".into(),
        "Description".into(),
        "Preamble".into(),
        Vec::new(),
        now(),
        now(),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::EmptyCode));

    let err = CustomAgent::new(
        "code".into(),
        " ".into(),
        "Preamble".into(),
        Vec::new(),
        now(),
        now(),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::EmptyDescription));

    let err = CustomAgent::new(
        "code".into(),
        "Description".into(),
        " ".into(),
        Vec::new(),
        now(),
        now(),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::EmptyPreamble));
}

#[test]
fn a_custom_agent_may_name_no_tools() {
    let custom_agent = CustomAgent::new(
        "code".into(),
        "Description".into(),
        "Preamble".into(),
        Vec::new(),
        now(),
        now(),
    )
    .unwrap();
    assert!(custom_agent.tools.is_empty());
}

#[test]
fn the_persistence_side_constructor_accepts_a_blank_field() {
    let custom_agent =
        CustomAgent::for_repository(" ".into(), " ".into(), " ".into(), Vec::new(), now(), now());
    assert_eq!(custom_agent.code, " ");
}

// ---- registered tool ----

#[test]
fn a_registered_tool_rejects_a_blank_code_description_or_client() {
    let err = RegisteredTool::new(
        " ".into(),
        "Description".into(),
        "aegis-desktop".into(),
        now(),
        now(),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::EmptyRegisteredToolCode));

    let err = RegisteredTool::new(
        "code".into(),
        " ".into(),
        "aegis-desktop".into(),
        now(),
        now(),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::EmptyRegisteredToolDescription));

    let err = RegisteredTool::new(
        "code".into(),
        "Description".into(),
        " ".into(),
        now(),
        now(),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::EmptyRegisteredToolClient));
}

#[test]
fn a_registered_tool_keeps_the_code_the_model_calls_it_by() {
    let registered_tool = RegisteredTool::new(
        "list_projects".into(),
        "List the projects in the workspace.".into(),
        "aegis-desktop".into(),
        now(),
        now(),
    )
    .unwrap();
    assert_eq!(registered_tool.code, "list_projects");
    assert_eq!(registered_tool.client, "aegis-desktop");
}

#[test]
fn the_registered_tool_persistence_side_constructor_accepts_a_blank_field() {
    let registered_tool =
        RegisteredTool::for_repository(" ".into(), " ".into(), " ".into(), now(), now());
    assert_eq!(registered_tool.code, " ");
}

// ---- credential ----

#[test]
fn a_credential_rejects_blank_fields() {
    let err = Credential::new(
        id(1),
        " ".into(),
        "http://localhost".into(),
        "key".into(),
        "model".into(),
        None,
        false,
        now(),
        now(),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::EmptyName));

    let err = Credential::new(
        id(1),
        "name".into(),
        " ".into(),
        "key".into(),
        "model".into(),
        None,
        false,
        now(),
        now(),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::EmptyBaseUrl));

    let err = Credential::new(
        id(1),
        "name".into(),
        "http://localhost".into(),
        " ".into(),
        "model".into(),
        None,
        false,
        now(),
        now(),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::EmptyApiKey));

    let err = Credential::new(
        id(1),
        "name".into(),
        "http://localhost".into(),
        "key".into(),
        " ".into(),
        None,
        false,
        now(),
        now(),
    )
    .unwrap_err();
    assert!(matches!(err, DomainError::EmptyModelId));
}

#[test]
fn the_credential_debug_impl_redacts_the_api_key() {
    let credential = Credential::new(
        id(1),
        "name".into(),
        "http://localhost".into(),
        "super-secret".into(),
        "model".into(),
        None,
        false,
        now(),
        now(),
    )
    .unwrap();

    let rendered = format!("{credential:?}");
    assert!(!rendered.contains("super-secret"), "{rendered}");
    assert!(rendered.contains("[redacted]"), "{rendered}");
}

// ---- the tree ----

#[test]
fn the_active_path_runs_from_the_root_to_the_leaf() {
    // system → user → agent
    let turns = vec![
        bare_turn(1, None, TurnRole::System),
        bare_turn(2, Some(1), TurnRole::User),
        bare_turn(3, Some(2), TurnRole::Agent),
    ];

    assert_eq!(
        tree::active_path(&turns, Some(id(3))),
        vec![id(1), id(2), id(3)]
    );
}

#[test]
fn a_forked_branch_stops_at_its_own_leaf() {
    // system → user → agent
    //            └── user (a fork, its own branch)
    let turns = vec![
        bare_turn(1, None, TurnRole::System),
        bare_turn(2, Some(1), TurnRole::User),
        bare_turn(3, Some(2), TurnRole::Agent),
        bare_turn(4, Some(1), TurnRole::User),
    ];

    assert_eq!(tree::active_path(&turns, Some(id(4))), vec![id(1), id(4)]);
    assert_eq!(
        tree::active_path(&turns, Some(id(3))),
        vec![id(1), id(2), id(3)]
    );
}

#[test]
fn a_conversation_with_no_leaf_has_no_active_path() {
    let turns = vec![bare_turn(1, None, TurnRole::System)];
    assert!(tree::active_path(&turns, None).is_empty());
}

#[test]
fn the_preview_is_the_most_recent_thing_that_was_said() {
    let turns = vec![
        text_turn(1, None, TurnRole::System, "You are a helpful assistant."),
        text_turn(2, Some(1), TurnRole::User, "first question"),
        text_turn(3, Some(2), TurnRole::Agent, "first answer"),
    ];

    assert_eq!(
        tree::preview(&turns, Some(id(3))).as_deref(),
        Some("first answer")
    );
}

#[test]
fn the_preview_never_shows_the_system_turn() {
    // A conversation whose only non-system turn has no text at all:
    // the preview is None rather than the system prompt.
    let turns = vec![
        text_turn(1, None, TurnRole::System, "You are a helpful assistant."),
        bare_turn(2, Some(1), TurnRole::User),
    ];

    assert_eq!(tree::preview(&turns, Some(id(2))), None);
}

#[test]
fn the_preview_walks_past_a_turn_that_says_nothing() {
    // The leaf is an agent turn carrying only a tool call, so the
    // preview comes from the user turn below it.
    let mut agent = bare_turn(3, Some(2), TurnRole::Agent);
    agent.parts.push(Part::for_repository(
        id(1003),
        0,
        PartKind::ToolCall,
        None,
        Some(serde_json::json!({"name": "search"})),
    ));
    let turns = vec![
        bare_turn(1, None, TurnRole::System),
        text_turn(2, Some(1), TurnRole::User, "a question"),
        agent,
    ];

    assert_eq!(
        tree::preview(&turns, Some(id(3))).as_deref(),
        Some("a question")
    );
}

#[test]
fn the_preview_is_truncated_to_eighty_characters() {
    let long = "x".repeat(200);
    let turns = vec![
        bare_turn(1, None, TurnRole::System),
        text_turn(2, Some(1), TurnRole::User, &long),
    ];

    let preview = tree::preview(&turns, Some(id(2))).unwrap();
    assert_eq!(preview.chars().count(), 80);
    assert!(preview.ends_with('…'));
}

#[test]
fn a_short_preview_is_left_alone() {
    let turns = vec![
        bare_turn(1, None, TurnRole::System),
        text_turn(2, Some(1), TurnRole::User, "short"),
    ];

    assert_eq!(tree::preview(&turns, Some(id(2))).as_deref(), Some("short"));
}

// ---- summaries ----

fn summary(summary_id: u128, upto: u128) -> Summary {
    Summary::for_repository(id(summary_id), id(1), id(upto), "text".to_string(), now())
}

#[test]
fn only_the_summaries_whose_cut_is_on_the_path_are_valid() {
    let path = vec![id(1), id(2), id(3)];
    let summaries = vec![
        summary(10, 2), // on the path
        summary(11, 3), // on the path
        summary(12, 9), // on another branch
    ];

    let valid = tree::summaries_for_path(&summaries, &path);
    let ids: Vec<Uuid> = valid.iter().map(|s| s.id).collect();
    assert_eq!(ids, vec![id(10), id(11)]);
}

#[test]
fn the_valid_summaries_are_ordered_shallowest_cut_first() {
    let path = vec![id(1), id(2), id(3)];
    let summaries = vec![summary(11, 3), summary(10, 2)];

    let valid = tree::summaries_for_path(&summaries, &path);
    let ids: Vec<Uuid> = valid.iter().map(|s| s.id).collect();
    assert_eq!(ids, vec![id(10), id(11)]);
}

#[test]
fn a_summary_covers_a_branch_that_passes_through_its_cut() {
    // The cut is on the shared part of two branches, so it is valid
    // for both.
    let path = vec![id(1), id(2), id(4)];
    let summaries = vec![summary(10, 2)];

    assert_eq!(tree::summaries_for_path(&summaries, &path).len(), 1);
}

// ---- agent mission kinds ----

#[test]
fn agent_mission_kind_round_trips_through_its_wire_code() {
    for kind in AgentMissionKind::ALL {
        assert_eq!(AgentMissionKind::try_from(kind.as_str()).unwrap(), *kind);
    }
}

#[test]
fn the_agent_mission_kinds_are_listed_in_their_order() {
    let mut sorted = AgentMissionKind::ALL.to_vec();
    sorted.sort();
    assert_eq!(
        sorted,
        AgentMissionKind::ALL,
        "the list is the order the kinds are listed in, and that order is the listing order"
    );
}

#[test]
fn the_assignment_round_trips_through_its_wire_code() {
    let kind = AgentMissionKind::Assignment;
    assert_eq!(kind.as_str(), "assignment");
    assert_eq!(AgentMissionKind::try_from("assignment").unwrap(), kind);
}

#[test]
fn agent_mission_kind_rejects_an_unknown_code() {
    assert!(AgentMissionKind::try_from("sdtm").is_err());
}

#[test]
fn there_is_no_plain_sdtm_or_adam_agent_mission_kind() {
    // There is no plain "sdtm" and no plain "adam": writing the
    // specification and writing the programs are two kinds of work.
    // The assignment is not one of the families, and it does not turn a
    // family into a plain one.
    assert!(AgentMissionKind::try_from("sdtm").is_err());
    assert!(AgentMissionKind::try_from("adam").is_err());
}

// ---- agent missions ----

/// An agent mission with no summary yet.
fn bare_agent_mission() -> AgentMission {
    AgentMission::for_repository(
        id(1),
        "AEGIS-1".to_string(),
        AgentMissionKind::Crf,
        "DEMOG".to_string(),
        None,
        now(),
        now(),
    )
}

#[test]
fn agent_mission_keeps_its_project_kind_and_code() {
    let mission = bare_agent_mission();

    assert_eq!(mission.project_code, "AEGIS-1");
    assert_eq!(mission.mission_kind, AgentMissionKind::Crf);
    assert_eq!(mission.mission_code, "DEMOG");
}

#[test]
fn an_agent_mission_with_no_summary_is_not_one_with_an_empty_summary() {
    let mission = bare_agent_mission();

    assert_eq!(mission.mission_summary, None);
}

#[test]
fn agent_mission_rejects_a_blank_project_code() {
    let err = AgentMission::new(
        id(1),
        "   ".to_string(),
        AgentMissionKind::Crf,
        "DEMOG".to_string(),
        None,
        now(),
        now(),
    )
    .unwrap_err();

    assert!(matches!(err, DomainError::EmptyProjectCode));
}

#[test]
fn agent_mission_rejects_a_blank_mission_code() {
    let err = AgentMission::new(
        id(1),
        "AEGIS-1".to_string(),
        AgentMissionKind::Crf,
        "  ".to_string(),
        None,
        now(),
        now(),
    )
    .unwrap_err();

    assert!(matches!(err, DomainError::EmptyMissionCode));
}

#[test]
fn agent_mission_rejects_a_blank_summary() {
    // An empty summary is not a summary: "not done yet" and "done, and
    // said nothing" are different things.
    let err = AgentMission::new(
        id(1),
        "AEGIS-1".to_string(),
        AgentMissionKind::Crf,
        "DEMOG".to_string(),
        Some("   ".to_string()),
        now(),
        now(),
    )
    .unwrap_err();

    assert!(matches!(err, DomainError::EmptyMissionSummary));
}

#[test]
fn agent_mission_accepts_a_well_formed_summary() {
    let mission = AgentMission::new(
        id(1),
        "AEGIS-1".to_string(),
        AgentMissionKind::Crf,
        "DEMOG".to_string(),
        Some("Annotated the demographics form.".to_string()),
        now(),
        now(),
    )
    .unwrap();

    assert_eq!(
        mission.mission_summary.as_deref(),
        Some("Annotated the demographics form.")
    );
}

// ---- agent mission attempts ----

/// An attempt with no summary and a plain owner.
fn bare_attempt() -> AgentMissionAttempt {
    AgentMissionAttempt::for_repository(
        id(1),
        id(2),
        "user1".to_string(),
        "sdtm-reviewer".to_string(),
        id(3),
        now(),
        now(),
    )
}

#[test]
fn an_attempt_keeps_its_work_its_owner_its_agent_and_its_conversation() {
    let attempt = bare_attempt();

    assert_eq!(attempt.agent_mission_id, id(2));
    assert_eq!(attempt.owner, "user1");
    assert_eq!(attempt.custom_agent_code, "sdtm-reviewer");
    assert_eq!(attempt.conversation_id, id(3));
}

#[test]
fn an_attempt_is_the_applications_own_only_when_it_is_the_reserved_word() {
    assert!(!AgentMissionAttempt::is_system_owner("user1"));

    let system = AgentMissionAttempt::for_repository(
        id(1),
        id(2),
        "system".to_string(),
        "sdtm-reviewer".to_string(),
        id(3),
        now(),
        now(),
    );
    assert!(AgentMissionAttempt::is_system_owner(&system.owner));
}

#[test]
fn a_batch_with_no_codes_is_refused() {
    // The domain owns the failure, and the refusal says the batch was
    // empty rather than naming a code — there is no code to name.
    let err = DomainError::EmptyMissionBatch;
    assert_eq!(err.to_string(), "agent mission batch must not be empty");
}

#[test]
fn a_blank_code_in_a_batch_names_its_position() {
    // A blank code names nothing, so the position is what identifies
    // it.
    let err = DomainError::EmptyMissionCodeAtPosition(2);
    assert_eq!(
        err.to_string(),
        "mission code at position 2 must not be empty"
    );
}

#[test]
fn an_attempt_knows_whether_it_is_its_owners() {
    let attempt = bare_attempt();

    assert!(attempt.is_owned_by("user1"));
    assert!(!attempt.is_owned_by("user2"));
}

#[test]
fn agent_mission_attempt_rejects_a_blank_owner() {
    let err = AgentMissionAttempt::new(
        id(1),
        id(2),
        "   ".to_string(),
        "sdtm-reviewer".to_string(),
        id(3),
        now(),
        now(),
    )
    .unwrap_err();

    assert!(matches!(err, DomainError::EmptyOwner));
}

#[test]
fn agent_mission_attempt_rejects_a_blank_custom_agent_code() {
    let err = AgentMissionAttempt::new(
        id(1),
        id(2),
        "user1".to_string(),
        "  ".to_string(),
        id(3),
        now(),
        now(),
    )
    .unwrap_err();

    assert!(matches!(err, DomainError::EmptyCode));
}
