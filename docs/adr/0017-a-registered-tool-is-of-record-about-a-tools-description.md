# A registered tool is of record about a tool's description

A **registered tool** is a row the server holds: the code the model calls
the tool by, the description the model reads, and the client app that owns
it. The description on that row is the description of record — the one
copy of it that the application treats as the truth about what the model
will be told.

This amends [ADR 0015](0015-a-custom-agent-names-its-tools.md), and it
displaces one of that decision's two arguments.

ADR 0015 held that a custom agent stores the names of the tools it may
call and nothing more, because a tool's description and argument schema
already have an owner — the desktop, where the tool's body lives — and a
copy of them on a row would drift the moment the tool changed. That first
argument stands. A tool's body is a Rust closure, and a closure cannot be
stored in a database or sent over a wire, so the desktop must keep it, and
so the desktop must keep the argument schema that describes the body's
arguments. The register holds neither, and it will not hold either.

ADR 0015's second argument does not stand. It warned that a server-side
list of valid tool names "would be a second catalogue — one that could
disagree with the first, and that would have to be updated by hand every
time a tool is added", and concluded that the server had no way to know
which tool names exist. The application now has such a catalogue, and it is
not a second one.

The difference is who produces the description. When the desktop was the
only place a tool existed, its description had exactly one producer and
one home, and any copy made elsewhere was a copy of a fact that lived
somewhere else. A registered tool changes that. The client app that owns
the tool is the producer of the description it runs the tool under, and it
registers that description here. The row is therefore not a copy of a fact
that lives elsewhere — it is the fact's home, and the client app's own
copy is the one that may be read as the duplicate. The register's copy
cannot drift away from the tool it describes, because the thing that would
have to change for it to drift is the same thing that writes it. The
desktop's copy can, until the desktop reads the register.

What still stands from ADR 0015 is the rule about what a custom agent may
name. A custom agent's tool list is free text, the server checks no name
against the register, and a custom agent may name a tool that is not
registered — and the write is not refused for it. The register is not yet
the referent for a custom agent's tool list, and nothing links the two in
either direction. That is deliberate, and it is the same shape ADR 0016
gave the custom agent registry: a catalogue that stands on its own, whose
link to a consumer is later work.

The cost of this decision is that the register is a catalogue the
application does not yet read. The desktop still builds its tool specs
from its own code, so the description the model actually reads today is
the desktop's copy, and the register's copy is a description of a tool
rather than the description the model saw. The register becomes the first
catalogue rather than the second only when the desktop reads it — when the
desktop asks the server what a tool's description is, instead of carrying
one in code. That work is blocked on the desktop, and it is not this
decision's to make.

**Amended by the agent configurations work.** The application now has a
surface that reads the register: an administrator opens the agent's
tools and sees what the application says it has, records a tool, or
corrects one. So the register is no longer a catalogue nobody reads — it
is the catalogue an administrator maintains.

What that work did *not* do is write to the register or read a
description out of it. The desktop still does not register a tool with
the server: the register is filled in by hand, because the server
refuses a write from a general user and a desktop that registered its
own tools at start-up would succeed for an administrator and fail for
everyone else. And the desktop still builds its tool specs from its own
code, so the description the model reads is still the desktop's copy and
the register's copy is still a description of a tool rather than the
description the model saw. The register is the application's catalogue;
it is not yet the description the model is given.

The work also did not link the register to a custom agent's tool list.
A custom agent's tool names are still free text, the server still checks
no name against the register, and the write is still not refused for
one. What the work added is that an administrator can now *see* the
register while choosing those names — so the choice can at least be made
against what the application says it has, even though nothing enforces
it.

Reversing the decision means deleting the register's description column
and returning to a server that knows nothing about the tools it hosts —
which leaves the application unable to answer what tools it has, and
unable to tell an administrator that a tool's description differs from the
one the model will read. That is worth doing when a real consumer needs
the register to be advisory, and not before.
