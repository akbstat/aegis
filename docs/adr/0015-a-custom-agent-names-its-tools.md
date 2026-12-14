# A custom agent names its tools; it does not carry them

A custom agent stores the names of the tools it may call, and nothing else about
them. The column is a list of text. There is no description, no argument schema
and no handler stored beside them, and no separate table of tools hanging off the
custom agent.

A tool already has a home. In the desktop, a tool is a `ToolSpec`: the name the
model calls it by, the description the model reads to decide whether to call it,
the JSON schema of its arguments, and the closure that is its body. The body is
the part that settles the question — it is a Rust closure, and a closure cannot
be stored in a database or sent over a wire. A custom agent could therefore
never carry a working tool, only a description of one.

Storing the description and the schema anyway would make a second copy of a
fact that already has an owner, and a copy of a tool definition drifts the moment
the tool changes. The argument ADR 0011 makes about a mission agent note and
ADR 0009 makes about a model id applies exactly: a value copied onto every row
has no producer and no meaning, and the version on the row is the one that goes
stale. The desktop's `ToolSpec` is the producer; the registry is not.

The consequence is that the server cannot check the names. The catalogue of
tools is built in the desktop, at the call site, from the handlers that live
there, and the server has no way to know which names exist. Inventing a
server-side list of valid tool names would be a second catalogue — one that
could disagree with the first, and that would have to be updated by hand every
time a tool is added. So a custom agent may name a tool that does not exist, and
the write is not refused for it. What happens to an unresolvable name is the
desktop's business, and is later work; the registry neither defines nor
enforces it.

An empty list is therefore a meaningful value, not a missing one. A custom agent
that names no tools is a prompt with no capabilities, and it is a legitimate
thing to record.

Reversing the decision means migrating every row to carry descriptions and
schemas — and it would still not make a tool runnable, because the body stays in
the desktop either way. What it would buy is a registry that describes tools it
cannot run, which is a worse thing to have.

**Amended by [ADR 0017](0017-a-registered-tool-is-of-record-about-a-tools-description.md): a
registered tool is of record about a tool's description.** This record said a
tool's description has an owner — the desktop — and warned that a server-side
list of tool names would be a second catalogue, one that could disagree with
the first. The application now holds a register of the tools the client apps
offer, and the client app that owns a tool is the producer of the description it
registers there, so the register is that description's home rather than a copy
of one. What this record still says is that a custom agent may name a tool
that is not registered, and that the write is not refused for it.
