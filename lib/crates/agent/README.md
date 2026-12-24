# agent

Stores the conversation between a user and a model, the LLM credentials the
application calls a model with, the custom agents the application
initialises an agent from, the register of the tools the client apps offer,
and the agent missions — the work the agent is set to do, and the attempts
made on it.

The crate is a business lib crate: domain → usecase → adapter, behind five
`apis::agent` ports.

## Layout

```
src/
├── domain/                       pure types, invariants and ports. No I/O.
│   ├── agent_mission.rs          the work the agent is set to do
│   ├── agent_mission_attempt.rs  one attempt at that work
│   ├── agent_mission_kind.rs     the kinds of work an agent mission covers
│   ├── agent_mission_lookup.rs   the agent mission ports, and their input DTOs
│   ├── conversation.rs           the conversation — the root of the turn tree
│   ├── credential.rs             one LLM service the application can call
│   ├── custom_agent.rs           a named, reusable configuration of the agent
│   ├── registered_tool.rs        the record of a tool one client app registered
│   ├── error.rs                  DomainError
│   ├── project_lookup.rs         the narrow port for asking about a project
│   ├── repository.rs             the outbound ports, and their input DTOs
│   ├── summary.rs                the agent's account of the turns below a point
│   ├── tree.rs                   the pure tree rules: paths, previews, summaries
│   └── turn.rs                   turns and parts
├── usecase/                      orchestration of the ports.
│   ├── agent_mission_usecase.rs  the agent mission and attempt rules
│   ├── authority.rs              who may act: the permission policy
│   ├── commands.rs               what the usecases are asked to do
│   ├── conversation_usecase.rs   the conversation rules
│   ├── credential_usecase.rs     the credential rules, incl. the permission policy
│   ├── custom_agent_usecase.rs   the custom agent rules, incl. the permission policy
│   ├── registered_tool_usecase.rs the registered tool rules, incl. the permission policy
│   ├── error.rs                  UsecaseError
│   ├── views.rs                  what the usecases hand back
│   └── test_support.rs           the in-memory fakes (test-only)
└── adapter/                      concrete implementations.
    ├── persistence/postgres/     the *Repo adapters (SQLx runtime API)
    ├── facade/internal/          adapts the usecases to the apis::agent ports
    └── service/project.rs        bridges the shared project port into a domain port
```

The vocabulary of the agent context is in the root
[`CONTEXT.md`](../../../CONTEXT.md), under its **Agent** section.

## The model

A conversation is a **tree of turns**, not a list of messages. Every
conversation is rooted in a single `system` turn that holds the system prompt,
and every other turn hangs off a parent. A conversation points at exactly one
leaf turn, and that pointer names the **active branch** — the root-to-leaf path
that new messages continue from and that the agent is shown.

Forking adds a **sibling** turn: the new turn shares everything above the turn
it forks from, and the forked turn and its reply leave the branch. The first
message of a conversation cannot be forked, because its branch point would be
the system turn and there would be no way back to the branch the user left.

A **summary** is the agent's account of the turns below a point on a branch,
given to it in place of those turns. It is keyed by the turn it covers through,
so it is valid for every branch that passes through that turn and for no other.

A **custom agent** is a named, reusable configuration of the agent: a preamble
— the instructions an agent is started from — and the names of the tools it may
call. It is shared by the whole application, like the credentials: every
authenticated caller may read one, and writing one requires the admin or root
role. Its code is its only identity, and it is what every operation addresses
it by. The tool names are names and nothing more — a tool's description and
argument schema belong to the desktop, where the tool's body lives.

A **registered tool** is the record of a tool one client app registered: the
code the model calls the tool by, the description the model reads, and the
client app that owns it. It is a record of a capability, not the capability:
the tool's body stays in the client app, and the argument schema goes with it.
The register is where the description is kept — the client app that owns the
tool is its producer, so the party that can change the tool is the one that
writes the description here. The desktop carries its own copy of the
description until it reads the register, and that copy is the duplicate. The
register is shared by the whole application, like the credentials: every
authenticated caller may read one, and writing one requires the admin or root
role. Its code is its only identity, and it is what every operation addresses
it by.

An **agent mission** is the work the agent is set to do inside a project. It is
named by its project, its kind and its code, and the three name it together
and are unique together. Its kind is finer than the mission crate's: writing a
specification and writing the programs that follow it are different work, and
the agent is set to one of them at a time. The assignment is the one kind that
is not a family of work — it is the work of changing who is on a mission, and
its code names what the work applies to rather than one piece of work. It
carries the **mission summary** — the agent's own account of what it did —
which is absent while the work is still to be done.

An **agent mission attempt** is the record of work actually done: who did it,
under which custom agent, and in which conversation. It comes into existence
when the work starts, so an agent mission with no attempt is one nobody has
begun. One owner holds one attempt on one agent mission. The attempt lives
here rather than in the mission crate, and that is the point: the conversation
and the custom agent are this crate's own tables, so the attempt's links to
them are real foreign keys — checked by the database, and saying what is
missing when they are refused.

The agent itself runs in the desktop app. This crate stores; it never calls a
model.

## Writing agent missions

An agent mission is written one at a time, or in a batch. The batch names one
project and one kind and differs only in the mission code, so a study's worth
of work is one request rather than thirty.

The batch is atomic: either every code lands or none of them does. A code
that is already taken — against a stored agent mission or against another code
in the same batch — fails the whole batch and names the offending code, and
the codes that were free are not written. A half-created set of work is worse
than none: the caller cannot tell what exists, and cleaning up means finding
what landed. See
[ADR 0025](../../../docs/adr/0025-a-batch-create-is-atomic.md).

## Database setup

The crate owns its schema. Apply it with:

```bash
sqlx migrate run --source lib/crates/agent/migrations --ignore-missing
```

The `--ignore-missing` flag is needed on a database that already carries
another crate's migrations: the sqlx CLI checks the whole `_sqlx_migrations`
table against the resolved set, and the rows belonging to a sibling crate are
not in this directory.

The first migration file has been rewritten in place twice: once when the
crate's tables took the `agent_` prefix, and once when the turns lost their
per-turn model column. sqlx checksums every applied migration and refuses
to run a file whose checksum has changed, so a database that applied an
earlier version of that file fails with a version mismatch. Recreate such
a database, or drop the agent's tables and the migration rows by hand:

```bash
psql "$AEGIS_DATABASE_URL" -c \
  'DROP TABLE IF EXISTS agent_summaries, agent_parts, agent_turns, agent_conversations, agent_credentials,
                           agent_custom_agents, agent_registered_tools,
                           agent_mission_attempts, agent_missions,
                           summaries, parts, turns, conversations, credentials CASCADE;
   DROP FUNCTION IF EXISTS agent_credentials_set_updated_at(), agent_conversations_set_updated_at(),
                          agent_custom_agents_set_updated_at(),
                          agent_registered_tools_set_updated_at(),
                          agent_missions_set_updated_at(),
                          agent_mission_attempts_set_updated_at(),
                          credentials_set_updated_at(), conversations_set_updated_at();
   DELETE FROM _sqlx_migrations WHERE version IN (20261201052142, 20261214063941, 20261214084750,
                                                   20261221034143, 20261221040227);'
```

Every migration row goes, not only the rewritten one: a surviving row tells
sqlx that a migration was applied, so the table it would have created is
never created again.

`DROP TABLE ... CASCADE` takes the triggers with the tables, but the trigger
functions are standalone objects and survive it — hence the explicit
`DROP FUNCTION`.

The live-DB tests read `AEGIS_TEST_DATABASE_URL` and are destructive against
whatever database that points at — use a disposable test database, never the
server's `AEGIS_DATABASE_URL`.

```rust
use agent::{AgentMissionAttemptRepo, AgentMissionRepo, AgentMissionServiceImpl, AgentMissionUsecase,
            ConversationRepo, ConversationServiceImpl, ConversationUsecase, CredentialRepo,
            CredentialServiceImpl, CredentialUsecase, CustomAgentRepo, CustomAgentServiceImpl,
            CustomAgentUsecase, ProjectLookupImpl, RegisteredToolRepo, RegisteredToolServiceImpl,
            RegisteredToolUsecase};

let conversations = ConversationRepo::new(pool.clone());
let credentials = CredentialRepo::new(pool.clone());
let custom_agents = CustomAgentRepo::new(pool.clone());
let registered_tools = RegisteredToolRepo::new(pool.clone());
let agent_missions = AgentMissionRepo::new(pool.clone());
let agent_mission_attempts = AgentMissionAttemptRepo::new(pool);
let conversation_service = ConversationServiceImpl::new(ConversationUsecase::new(
    conversations,
    credentials.clone(),
));
let credential_service = CredentialServiceImpl::new(CredentialUsecase::new(credentials));
let custom_agent_service =
    CustomAgentServiceImpl::new(CustomAgentUsecase::new(custom_agents));
let registered_tool_service =
    RegisteredToolServiceImpl::new(RegisteredToolUsecase::new(registered_tools));
// The agent missions ask whether the project exists and who leads it,
// so they need the shared project port bridged into a domain port.
let agent_mission_service = AgentMissionServiceImpl::new(AgentMissionUsecase::new(
    agent_missions,
    agent_mission_attempts,
    ProjectLookupImpl::new(projects),
));
```

## Adding a migration

Never create a migration file by hand — the file name *is* the migration's
version and the sqlx CLI owns it. Let the CLI create the file, then write the
DDL into the file it created:

```bash
sqlx migrate add --source lib/crates/agent/migrations --timestamp <description>
```

## Running the tests

```bash
cargo test -p agent                              # unit tests
cargo test -p agent -- --ignored --test-threads=1   # live-database round-trips
cargo clippy -p agent --all-targets --all-features -- -D warnings
```

The live-DB tests need `AEGIS_TEST_DATABASE_URL`; they load `.env` from the
workspace root when the variable is not already in the environment.

## Guidelines

See [`docs/guidelines/lib-crate-development.md`](../../../docs/guidelines/lib-crate-development.md)
for the conventions this crate follows.
