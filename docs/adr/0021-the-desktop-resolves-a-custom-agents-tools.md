# The desktop resolves a custom agent's tools against its own tool repository

A **Custom agent** names the tools it may call, and the desktop resolves
those names against its own **Tool repository** — the map of the tools the
build implements, keyed by the code the model calls a tool by. A name the
repository holds is a tool the agent may call; a name it does not hold is
**ignored**, and the miss is logged. The run goes on with the tools that do
exist.

This is the work [ADR 0015](0015-a-custom-agent-names-its-tools.md) left
open — "what happens to an unresolvable name is the desktop's business, and
is later work" — and it is what
[ADR 0017](0017-a-registered-tool-is-of-record-about-a-tools-description.md)
left open with it: the register is the server's record of a tool's
*description*, and the repository is the client app's record of the tool
itself.

The repository also replaces the list of tools the desktop used to build by
hand. The ordinary chat's tools and the catalogue the application shows an
administrator come from one map now, so the two cannot drift.

The trade-off is deliberate: a custom agent may quietly get fewer tools than
it asked for. The alternative — refusing the run — makes one unknown name
cost the whole mission, and the custom agent's names are not the server's to
validate: the server holds no catalogue it could check them against.
