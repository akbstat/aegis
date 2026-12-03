# The desktop's Rust layer is a transport-only proxy

The Rust side of the desktop application owns no domain logic. Its
`commands/` modules are one-line shims over its `http/` modules, and its
`http/` modules are proxies to the server; every domain rule lives in a
business crate behind `apis`, and the server is what holds the database.
The desktop's Rust layer therefore does not depend on `apis` at all — it
depends only on `logging-utils`, `scaffolding` and `windows-utils` — and
carries its own hand-written copies of the wire DTOs.

The point of the split is that the code path is not tied to Tauri. PR #95
introduced the `SharedAppState` / `RequestContext` / `Caller` triple
precisely so that a future LLM-agent integration could drive the same code
path without Tauri's runtime. The Tauri-specific parts are the command
signatures and the event emission; everything between the command and the
server is ordinary Rust that a different host could call.

The rule is stated in `docs/guidelines/aegis-desktop-development.md`; what
that guideline does not say is why the rule exists, which is what this
record is for. It also has a consequence worth naming: the desktop is a
Rust program that looks like it owns the application, and a reader looking
for a rule will find none there.
