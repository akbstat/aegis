# A mission agent note links to nothing

A **mission agent note** records what an agent did on a mission and why it
decided to do it that way. It carries the note's text and the **invoker** —
the user who called the agent. It carries no identifier for the agent run,
conversation or turn that produced it.

The omission is deliberate.

The two crates cannot be joined by a foreign key. The `agent` crate keys its
conversations, turns and credentials with UUIDs; the `mission` crate keys
its missions, assignees and issues with `BIGINT` identities. There is no
cross-crate foreign key anywhere in this codebase — the `agent` crate
deliberately stores `owner_code` as a bare `TEXT` with no reference to the
`users` table, and the `mission` crate resolves its own cross-crate
referential integrity at the usecase, through `ProjectLookup` for project
membership and `UserLookup` for the user codes it accepts. Joining the two
would have meant either a UUID column on the mission side, or a new port in
`apis` for the `mission` crate to reach the `agent` crate by — and `apis` is
the crate that depends on no other workspace crate, precisely so that any
backend could satisfy it.

The note answers the question a reader of the mission actually has: who
asked for this work, and what did the agent make of it. It does not answer
"which model said this", which is a question about the agent's own
conversation tree, and that tree already knows the answer. A note that
duplicated the link would carry a second, weaker copy of a fact that lives
somewhere else — and a copy of a fact is exactly what ADR 0009 removed from
the turn tree for the same reason.

What is lost is the ability to click through from a note to the conversation
that produced it. That is a real cost, and if a future feature needs it — a
traceability report, a cost attribution, a replay — the honest place to
record it is the agent conversation, at the moment the desktop calls the
model. A value written there has a real producer and a real meaning. A value
copied onto every note row has neither.

Reversing this decision means more than adding a column. It means the
`mission` crate gains a dependency on the `agent` crate, which means a new
outbound port in `apis`, which means the crate that every other crate
consumes stops being dependency-free. That is worth doing only if a real
consumer needs the link, not in anticipation of one.

**Amended by [ADR 0018](0018-a-mission-agent-note-names-its-conversation.md): a
mission agent note names the conversation that produced it.** A real consumer
turned up — a reader of a mission needs to see what the agent actually
thought and did, and the note alone cannot tell them. The amendment takes a
UUID column on the mission side and leaves the crates as siblings: the
identifier is opaque, there is still no foreign key, and the mission crate
asks nothing about conversations. The reasoning about foreign keys and crate
boundaries above stands; only the conclusion about the link changes.
