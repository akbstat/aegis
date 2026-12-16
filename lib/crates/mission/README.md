# mission

Lifecycle for project-scoped `Mission` aggregates, their
`Assignee` join rows, the `MissionIssue` thread attached to
each mission, and the `MissionAgentNote` an agent leaves on a
mission. Each mission belongs to exactly one project,
carries a `MissionKind` (`crf` | `sdtm` | `adam` | `tfl`), and
names a human-readable `mission_code` (e.g. `CRF-V1`).
Assignees attach users to a mission under a `MissionRole`
(`dev` | `qc`); the `(user_code, role)` pair is unique within a
mission. Each mission has an append-only thread of
`MissionIssue`s, each carrying an `IssueState` (`opened` |
`closed`), an optional `target_item`, an `issuer`, a mutable
`description`, and an ordered `Vec<IssueComment>` thread.

Each mission also carries `MissionAgentNote`s — an agent's
working notes, recording what the agent did on the mission and
why it decided to do it that way. A note names the
`conversation` the agent worked in (by its id, supplied by the
caller) and holds a mutable `content`. It does not record the
invoker: the conversation records its own owner.

Mission write operations (create mission, delete mission, add
assignee, remove assignee) are gated on the caller being a
*leader* of the owning project — checked via the `project`
business crate's `ProjectLookup::is_leader`. There is no
separate role gate; the authorisation is purely
project-membership-based.

Mission-issue write operations use a finer-grained rule:
- **create / close / reopen** — project leader OR a mission QC
  assignee;
- **update description** — project leader OR a mission QC
  assignee (allowed even on closed issues);
- **append comment** — project leader OR any assignee (DEV or
  QC) on the mission.

Mission agent notes use one rule for every write:
- **create / update / delete** — project leader OR any
  assignee (DEV or QC) on the mission.

Reading a note is open to any authenticated user, like
reading a mission or an issue. The note's content can be
large, so listing a mission's notes returns a summary without
the content; the content is fetched one note at a time.

This crate is a business lib crate; see
`docs/guidelines/lib-crate-development.md` for the cross-cutting
conventions (workspace wiring, DDD layout, error chain, the
five-tier test rule) and
`docs/_archive/superpowers/specs/2026-09-01-mission-crate-design.md` for
the data model + port surface.
`docs/_archive/superpowers/specs/2026-09-20-mission-issue-design.md`
covers the issue + comment aggregate.

## Source layout

    src/
    ├── lib.rs                                  # pub mod + re-exports
    ├── domain.rs                               # children, pub use
    ├── domain/
    │   ├── mission_kind.rs                     # Crf | Sdtm | Adam | Tfl
    │   ├── mission_role.rs                     # Dev | Qc
    │   ├── mission.rs                          # aggregate + DTOs
    │   ├── assignee.rs                         # aggregate + DTOs + uniqueness
    │   ├── issue_state.rs                      # Opened | Closed
    │   ├── issue_comment.rs                    # IssueComment (Serialize/Deserialize for jsonb)
    │   ├── issue.rs                            # MissionIssue aggregate
    │   ├── mission_agent_note.rs               # MissionAgentNote aggregate
    │   ├── mission_agent_note_lookup.rs        # MissionAgentNoteRepository port
    │   ├── project_lookup.rs                   # is_leader lookup port
    │   ├── user_lookup.rs                      # get_by_code lookup port
    │   ├── mission_lookup.rs                   # MissionRepository port
    │   ├── assignee_lookup.rs                  # AssigneeRepository port (+ is_assignee)
    │   ├── issue_lookup.rs                     # MissionIssueRepository port
    │   ├── error.rs                            # DomainError
    │   └── tests.rs                            # domain unit tests
    ├── usecase.rs
    ├── usecase/
    │   ├── commands.rs                         # Create*/AssigneeData DTOs
    │   ├── views.rs                            # *View DTOs (MissionView + IssueView)
    │   ├── error.rs                            # UsecaseError + From<DomainError>
    │   ├── mission_usecase.rs                  # MissionUsecase<R, A, P, U>
    │   ├── issue_usecase.rs                    # MissionIssueUsecase<R, A, P, I>
    │   ├── mission_agent_note_usecase.rs       # MissionAgentNoteUsecase<M, A, P, N>
    │   └── tests.rs                            # in-memory wire-up tests
    ├── adapter.rs
    ├── adapter/
    │   ├── facade/
    │   │   ├── facade.rs                       # MissionService facade module
    │   │   └── internal/
    │   │       ├── internal.rs                 # module index
    │   │       ├── service.rs                  # MissionServiceImpl composes both usecases
    │   │       └── issue_service.rs            # InMemoryIssueRepo for the facade
    │   ├── persistence.rs
    │   └── persistence/postgres/
    │       ├── postgres.rs                     # module index, re-exports
    │       ├── mission_repo.rs                 # MissionRepository impl
    │       ├── assignee_repo.rs                # AssigneeRepository impl (+ is_assignee)
    │       ├── issue_repo.rs                   # MissionIssueRepository impl
    │       ├── agent_note_repo.rs              # MissionAgentNoteRepository impl
    │       └── row.rs                          # MissionRow + AssigneeRow + IssueRow + AgentNoteRow
    ├── service/
    │   ├── project.rs                          # MissionProjectLookupImpl
    │   └── user.rs                             # MissionUserLookupImpl
    └── test_support.rs                         # in-memory fixtures for tests

## Database setup

Migrations live under `migrations/` and are applied via
`sqlx migrate run --source lib/crates/mission/migrations`.

Adding a migration: let the sqlx CLI create the file, then write the
DDL into the file it names. Never hand-write the file name — the CLI's
timestamp prefix is the migration's version.

```bash
sqlx migrate add --source lib/crates/mission/migrations --timestamp <description>
```

The migration for the mission agent notes table has been rewritten in
place: the note's `invoker` column became `conversation_id`, and its
check constraint went with it. That table had never been created in
any database, so rewriting the file recorded the schema that actually
exists rather than a history of a shape that never shipped. Should a
database still carry the earlier version of that file, sqlx checksums
every applied migration and refuses to run a file whose checksum has
changed, so it fails with a version mismatch — recreate the database,
or drop the table and the migration rows by hand:

```bash
psql "$AEGIS_DATABASE_URL" -c \
  'DROP TABLE IF EXISTS mission_agent_notes, mission_issues, assignees, missions CASCADE;
   DROP FUNCTION IF EXISTS mission_agent_notes_set_updated_at() CASCADE;
   DELETE FROM _sqlx_migrations WHERE version IN (20261103135404, 20261103135405,
                                                 20261103135406, 20261209125737);'
```

Every migration row goes, not only the rewritten one: a surviving row
tells sqlx that a migration was applied, so the table it would have
created is never created again.

The runtime URL comes from the server's `AEGIS_DATABASE_URL`. The
live-DB integration tests use the disposable `AEGIS_TEST_DATABASE_URL`
(or `.env` at the workspace root).

```rust
use sqlx::postgres::PgPoolOptions;
use mission::{
    AgentNoteRepo, AssigneeRepo, IssueRepo, MissionRepo, MissionServiceImpl,
};
use mission::service::project::ProjectLookupImpl;
use mission::service::user::UserLookupImpl;
use std::sync::Arc;

let pool = PgPoolOptions::new()
    .connect(&std::env::var("AEGIS_DATABASE_URL")?)
    .await?;

// All five repos share the same pool; `from_repos` builds both
// usecases from these and returns a single `MissionServiceImpl`.
// `ProjectLookupImpl` + `UserLookupImpl` adapt the already-wired
// apis `ProjectService` + `UserService` to the mission domain
// ports.
let mission_repo = Arc::new(MissionRepo::new(pool.clone()));
let assignee_repo = Arc::new(AssigneeRepo::new(pool.clone()));
let issue_repo = Arc::new(IssueRepo::new(pool.clone()));
let agent_note_repo = Arc::new(AgentNoteRepo::new(pool));
let projects = Arc::new(ProjectLookupImpl::new(project_service));
let users = Arc::new(UserLookupImpl::new(user_service));

let service: Arc<dyn apis::mission::MissionService> =
    Arc::new(MissionServiceImpl::from_repos(
        mission_repo,
        assignee_repo,
        projects,
        users,
        issue_repo,
        agent_note_repo,
    ));
```

## Mission issues

Each `MissionIssue` is the append-only thread attached to a
mission. The aggregate is hydrated from a single Postgres row:
the comment thread is stored as a `JSONB` column and read back
on every fetch. Issue state changes (`close` / `reopen`) and
description updates are individual row-level writes; comments
are appended via read-modify-write on the JSONB column.

The six new `apis::mission::MissionService` methods are:

- `list_issues_by_mission(mission_id, state: Option<IssueState>)`
- `create_issue(actor, { mission_id, target_item, description })`
- `close_issue(actor, issue_id)`
- `reopen_issue(actor, issue_id)`
- `update_issue_description(actor, issue_id, description)`
- `append_comment(actor, issue_id, content)`

Authorisation is enforced inside
`MissionIssueUsecase::ensure_can_create_or_close` /
`ensure_can_comment` (see `usecase/issue_usecase.rs`). The
state-change and description-update methods require the caller
to be either a project leader or a mission QC assignee; the
comment-append method additionally accepts a mission DEV
assignee.

## Mission agent notes

Each `MissionAgentNote` is an agent's working note on a mission:
what it did on the mission, and why it decided to do it that
way. The aggregate is hydrated from a single Postgres row; the
`conversation_id` names the conversation the agent worked in,
written once at insert and never rewritten. Editing a note
changes its `content` only.

The five `apis::mission::MissionService` methods are:

- `list_agent_notes_by_mission({ mission_id })` — the notes on a
  mission, as summaries **without** their content
- `get_agent_note_by_id(note_id)` — one note, with its content
- `create_agent_note(actor, { mission_id, conversation_id, content })`
- `update_agent_note(actor, note_id, { content })`
- `delete_agent_note(actor, note_id)` — hard delete

They are served at these routes, mounted under `/api/mission`:

| Method | Path | Body | Response |
|---|---|---|---|
| `GET` | `/by-mission/{mission_id}/agent-notes` | — | 200, the notes as summaries |
| `GET` | `/agent-notes/{note_id}` | — | 200, one note with its content |
| `POST` | `/by-mission/{mission_id}/agent-notes` | `{ conversation_id, content }` | 201, the note |
| `PATCH` | `/agent-notes/{note_id}` | `{ content }` | 200, the updated note |
| `DELETE` | `/agent-notes/{note_id}` | — | 204, no body |

The create body carries the conversation the note names. It does not
carry a user: the note records no invoker, because the conversation
records its own owner.

Authorisation is enforced inside
`MissionAgentNoteUsecase::ensure_can_manage` (see
`usecase/mission_agent_note_usecase.rs`): every write requires
the caller to be a project leader or an assignee of the mission
in either mission role. Reads are open to any authenticated
caller.

The `conversation_id` is **opaque** to this crate. The mission
crate does not check that the conversation exists, and it does
not resolve the conversation's owner back onto the note; the
`agent` crate's `owner_code` is the one record of who the
conversation belongs to, and the note does not keep a second
copy of it. The column carries no foreign key — every foreign
key in this codebase points inside its own crate. See
`docs/adr/0018-a-mission-agent-note-names-its-conversation.md`,
which amends
`docs/adr/0011-a-mission-agent-note-links-to-nothing.md`.

## Tests

```bash
cargo test -p mission                                  # unit + public_api
cargo test -p mission -- --ignored --test-threads=1    # when AEGIS_TEST_DATABASE_URL is set
```

The live-DB integration tests are destructive on purpose: they
drop the live `missions`, `assignees`, `mission_issues`,
`mission_agent_notes`, and `_sqlx_migrations` tables before each
run.

## HTTP surface (aegis-server)

The mission crate ships only the business lib; HTTP routes live
in `apps/server/aegis-server/src/transport/http/mission/` and
are mounted at `/api/mission`. See that module for the URL map.

## Guideline

See `docs/guidelines/lib-crate-development.md` for the
cross-cutting conventions every lib crate in this workspace
follows.