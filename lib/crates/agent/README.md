# agent

Stores the conversation between a user and a model, and the LLM credentials the
application calls a model with.

The crate is a business lib crate: domain → usecase → adapter, behind two
`apis::agent` ports.

## Layout

```
src/
├── domain/                       pure types, invariants and ports. No I/O.
│   ├── conversation.rs           the conversation — the root of the turn tree
│   ├── credential.rs             one LLM service the application can call
│   ├── error.rs                  DomainError
│   ├── repository.rs             the outbound ports, and their input DTOs
│   ├── summary.rs                the agent's account of the turns below a point
│   ├── tree.rs                   the pure tree rules: paths, previews, summaries
│   └── turn.rs                   turns and parts
├── usecase/                      orchestration of the ports.
│   ├── commands.rs               what the usecases are asked to do
│   ├── conversation_usecase.rs   the conversation rules
│   ├── credential_usecase.rs     the credential rules, incl. the permission policy
│   ├── error.rs                  UsecaseError
│   ├── views.rs                  what the usecases hand back
│   └── test_support.rs           the in-memory fakes (test-only)
└── adapter/                      concrete implementations.
    ├── persistence/postgres/     the *Repo adapters (SQLx runtime API)
    └── facade/internal/          adapts the usecases to the apis::agent ports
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

The agent itself runs in the desktop app. This crate stores; it never calls a
model.

## Database setup

The crate owns its schema. Apply it with:

```bash
sqlx migrate run --source lib/crates/agent/migrations --ignore-missing
```

The `--ignore-missing` flag is needed on a database that already carries
another crate's migrations: the sqlx CLI checks the whole `_sqlx_migrations`
table against the resolved set, and the rows belonging to a sibling crate are
not in this directory.

The migration file was rewritten in place when the crate's tables took the
`agent_` prefix. sqlx checksums every applied migration and refuses to run a
file whose checksum has changed, so a database that applied the pre-rename
file fails with a version mismatch. Recreate such a database, or drop the
pre-rename tables and the migration row by hand:

```bash
psql "$AEGIS_DATABASE_URL" -c \
  'DROP TABLE IF EXISTS credentials, conversations, turns, parts, summaries CASCADE;
   DROP FUNCTION IF EXISTS credentials_set_updated_at(), conversations_set_updated_at();
   DELETE FROM _sqlx_migrations WHERE version = 20261201052142;'
```

`DROP TABLE ... CASCADE` takes the triggers with the tables, but the trigger
functions are standalone objects and survive it — hence the explicit
`DROP FUNCTION`.

The live-DB tests read `AEGIS_TEST_DATABASE_URL` and are destructive against
whatever database that points at — use a disposable test database, never the
server's `AEGIS_DATABASE_URL`.

```rust
use agent::{ConversationRepo, ConversationServiceImpl, ConversationUsecase, CredentialRepo,
            CredentialServiceImpl, CredentialUsecase};

let conversations = ConversationRepo::new(pool.clone());
let credentials = CredentialRepo::new(pool);
let conversation_service = ConversationServiceImpl::new(ConversationUsecase::new(
    conversations,
    credentials.clone(),
));
let credential_service = CredentialServiceImpl::new(CredentialUsecase::new(credentials));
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
