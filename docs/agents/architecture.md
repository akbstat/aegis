# Aegis architecture

A map of the modules in this repository: what each one's interface is, where
its seam sits, and what a reader will get wrong if they only read the code.

For conventions — how to add a crate, how to add a feature, naming and
error rules — read
[`docs/guidelines/lib-crate-development.md`](../guidelines/lib-crate-development.md)
and
[`docs/guidelines/aegis-desktop-development.md`](../guidelines/aegis-desktop-development.md).
They are the source of truth for *how* to build here. This file is for *what
is where* and *why it is split that way*. For the vocabulary itself, read
[`CONTEXT.md`](../../CONTEXT.md).

## The runtime hand-off

**The two halves interact at runtime.** The chain is:

```
TypeScript webview
  │  invoke("<command>", { camelCaseArgs })     ← resolved by name, at runtime
  ▼
Desktop Rust commands  ──HTTP/JSON──▶  axum server  ──sqlx──▶  Postgres
  │                                              ▲
  │  POST /api/log-ingest/submit                │  AEGIS_DATABASE_URL
  └──────────────────────────────────────────────┘

Desktop Rust agent module  ──HTTPS──▶  model provider
        │                            (the Anthropic Messages wire)
        └── the reply streams back to the webview over a Tauri channel
```

The second chain is the agent's: the desktop's agent module asks the server
which credential is active, then calls the model provider itself and streams
the reply back over a Tauri channel. The server holds the conversation tree
and the credentials; it never sees the provider's message list. See
[ADR 0010](../adr/0010-the-desktop-calls-the-model.md).

Evidence checked: Tauri v2 resolves each command argument by the
lower-camel-case of the Rust parameter name and looks that key up in the
invoke payload, with no whole-payload fallback — so an argument-name
mismatch is a runtime error, not a compile error. The desktop's Rust layer
holds the token store and decides the Bearer policy; it never opens the
database. The TypeScript side has no Postgres client and no migration
runner; the server's `sqlx::migrate!` calls live in Rust integration tests
only.

Three further facts that no manifest records:

- The desktop's server URL is **read at cargo build time** (`build.rs` →
  `env!("AEGIS_SERVER_URL")`) and baked into the binary, not read at run
  time. Repointing the desktop at another server is a rebuild.
- Exactly two environment variables are shared by the two processes,
  `AEGIS_LOG_DIR` and `AEGIS_LOG_LEVEL`, and both are read through
  `logging-utils`. The TypeScript side reads no `AEGIS_*` variable at all.
- Two Tauri events exist and they do not cross the Rust boundary in the
  same direction. `aegis:settings-changed` is emitted and consumed entirely
  in TypeScript, between windows. `aegis:update-status` is the only
  Rust→TypeScript event, and the desktop's Rust layer never listens for
  anything.

**There is no build-time contract layer between the halves.** No protobuf,
no committed OpenAPI or JSON Schema, no shared `*-types` package, no
codegen: searched for `.proto` files, `openapi.*`, `*schema*.json`,
`ts-rs`, `specta`, `typify`, `wasm-bindgen`, `openapi-typescript`, `orval`
and `*-types` packages across every manifest and source tree. The server
*serves* an OpenAPI document at runtime from its own annotations, and no
TypeScript file reads it. The two JSON Schemas under the desktop's
`src-tauri/gen/` are Tauri's own capability schemas, untracked, read only
by `capabilities/default.json`. The wire is snake_case; the TypeScript
interfaces are camelCase and hand-mirrored from the Rust DTOs, and a wire
change lands on both sides in one commit.

## Rust modules

**`apis`** — the port every backend implements. Its interface is fourteen
traits, spread across the domain areas; its implementation is DTOs and error
enums,
nothing else. It is deliberately the shallowest module in the repository:
it exists to hold a contract, and it depends on no other workspace crate
so that any backend could satisfy it by adapting its own types.

**The business crates** — `user`, `auth`, `project`, `mission`, `crf`,
`terminology`, `domain-model`, `sdtm-project`, `structures`, `agent`. Each
is a deep module: a small interface over a lot of behaviour. The interface
is the usecase, generic over its repository port; the implementation is the
domain rules, the validation, the persistence and the outbound adapters.
Each crate's seam sits at two points: the repository port in its `domain/`
layer, where a Postgres adapter and an in-memory fake both sit, and the
facade adapter that translates the usecase into the `apis` port the server
consumes. Both are real seams — two adapters each.

**`scaffolding`** — a pure module with no I/O. Its interface turns a
structure node and a template context into the ordered filesystem
operations that would materialise it. The desktop owns the filesystem; this
crate only plans.

**`logging-utils`** — infrastructure, shared by both processes. It carries
the tracing bootstrap, the desktop's log submitter, the server's log
ingestor, and its own copy of the trace-id generator.

**`windows-utils`** — infrastructure, Windows-only, and a hard compile
error on other targets.

**`agent-runner`** — a utility crate, and the only crate in the workspace
that depends on `rig`, the LLM framework the model call runs on. Its seam
is rig's type system: it builds a provider model from a credential, turns
a tool specification into a rig tool, runs the agent and streams its
output as the events the Tauri channel carries, so that no caller outside
it ever names a provider type. It holds **no Aegis vocabulary** — the
conversation, the branch and the summary stay in the server's `agent`
crate — and it is not a business crate: the domain/usecase/adapter
layering, the schema and the migrations do not apply to it. The
desktop's agent module is its only consumer.

**`aegis-server`** — the module that wires every `apis` port to a business
crate's usecase, and owns the HTTP transport. Its seam is the `apis` traits
themselves.

**`aegis-desktop/src-tauri`** — a transport-only proxy for the server, with
one exception: its `agent/` module orchestrates a turn rather than proxying
it, and the model call happens there. See
[ADR 0005](../adr/0005-the-desktop-rust-layer-is-a-transport-only-proxy.md)
and [ADR 0010](../adr/0010-the-desktop-calls-the-model.md).

## TypeScript modules

**`@aegis/ui`** — a MUI, theme and i18n shell. Its interface is nine
subpath exports. It carries no domain vocabulary: every type it exports is
a UI-shell type, and it has no data layer.

**`aegis-desktop`** — the application. Its interface is the set of Tauri
command names; the frontend crosses that seam through one `api` object of
`invoke()` wrappers, and the state lives in TanStack Query. The feature
folders under `src/features/` are slices of that application, each with
its own data hooks, components and pages. **There is no domain layer**:
every domain shape is either a hand-written wire mirror in
`src/shared/api/types.ts` or invented ad-hoc inside a feature. A domain
concept therefore has no TypeScript home — its home is the Rust crate, and
the TypeScript type is only its projection onto the wire.

## Conventions that exist but are written down nowhere

- **`apis` must not depend on any other workspace crate.** The archived
  design specs treat this as a hard rule; the live guideline omits it. It
  is why `DomainCategory` and its siblings are declared six times over in
  Rust — twice in `apis`, twice in the business crates, and once in each
  transport layer — rather than once.
- **The desktop's Rust layer** must not depend on the business crates or on
  `apis`. It proxies; it does not hold domain logic.
- **The TypeScript side** must not reach the server or the database
  directly. Everything goes through a Tauri command, so that the token
  store and the Bearer policy stay in one place.

## Historical baggage

- Table prefixes are not a repository-wide convention. Five crates prefix
  their tables — `agent_`, `auth_`, `crf_`, `sdtm_`, `sdtm_project_` — and
  five do not. The `mission` crate is inconsistent with itself:
  `missions` and `mission_issues` are prefixed, `assignees` is not.
- `apis::agent::Actor` carries an account role; `apis::mission::Actor`
  does not. Same name, different shape.
- Rust `ProjectMember` is a team's leader/worker roster, not one person.
  The TypeScript `ProjectMembers` / `ProjectMembersView` mirror that
  roster. The word "member" therefore means two different things in this
  repository, one of which the glossary explicitly rejects.
- `queryKeys.product.*` in the frontend's query-key factory is a dead
  namespace left over from a Product aggregate that was folded into the
  project list.
- The root `Cargo.toml` says `ulid` is pinned "so the `trace-id` crate and
  any downstream consumer resolve the same version". There is no `trace-id`
  crate; it was folded into `logging-utils`, which carries its own
  generator.
- `ImportAlsInput` is declared twice in the frontend — once in the wire
  types and once in the CRF feature — with identical fields.
- Two unrelated components are both named `VersionDropdown`, one in the
  domain-model feature and one in the terminology feature.
- The agent crate used to carry its own glossary; its vocabulary now lives
  in the root `CONTEXT.md` and the crate file points at it.

## Gotchas the environment does not confess

- **`POST /api/auth/user-credential` is unauthenticated.** Its handler's
  doc-comment and its OpenAPI responses advertise an admin-or-root gate
  with 401 and 403 outcomes, and no code implements either — the handler
  takes no claims, the usecase performs no role check, and only
  `AEGIS_AUTH_ALLOW_DOMAINS` gates it. The desktop deliberately sends no
  Bearer header on that path, so both halves agree with the code and
  disagree with the server's documentation.
- **The live-database tests are destructive on purpose.** They read
  `AEGIS_TEST_DATABASE_URL`, never the server's `AEGIS_DATABASE_URL`, and
  drop tables on every run. See
  [ADR 0006](../adr/0006-live-db-tests-read-a-separate-database-url.md).
- `AEGIS_AUTH_ALLOW_DOMAINS` defaults to empty, which rejects every domain
  sign-in.
- The repository's `.env` carries `AEGIS_JWT_SECRET`, which nothing reads;
  the server reads `AEGIS_AUTH_SIGNING_KEY`.
- The server does not apply migrations on start-up. Each crate's
  migrations are applied separately.
- There is no CI. Nothing in this repository runs the test suites
  automatically, and the two halves are not verified together by any
  pipeline.
