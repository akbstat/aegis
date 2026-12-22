# A mission agent note names its conversation

This amends [ADR 0011](0011-a-mission-agent-note-links-to-nothing.md).

A **mission agent note** names the conversation the agent worked in. The
note carries that conversation's identifier and nothing else about the run
that produced it: it does not repeat the invoker, it does not check that the
conversation exists, and it does not read the conversation's owner back onto
the note.

ADR 0011 decided the opposite, and set the bar for its own reversal: the link
is worth adding when a real consumer needs it, not in anticipation of one.
There is one now. A note is the agent's short account of what it did on a
mission, and after the session that ran it is closed, the note is all that
survives of the agent's reasoning — its turns, the tools it called, the
results it got, and the answer it gave. A reader of a mission asking "what
did the agent actually think and do?" had the note and nothing to check it
against. Now they have a pointer to the conversation, and the conversation is
the record of what the agent said.

The invoker goes with it, and not as a casualty. The invoker was a copy: the
person whose session ran the agent is the person who owns the conversation it
ran in, so the note was storing a fact that lived somewhere else and would
have drifted. The conversation records its own owner. One copy, in the place
that produces it.

**The identifier is opaque.** The mission crate stores a UUID and treats it
as opaque. It does not verify that the conversation exists, and it does not
resolve who owns it. This is the codebase's existing idiom for a reference
across a crate boundary: the project crate stores another crate's version
identifier in its own configuration, documents that the domain does not
verify the referenced row exists, and leaves the stale case to the client.
The mission crate follows that precedent rather than inventing a second one.

Two consequences are accepted knowingly. A caller who learns another user's
conversation identifier can pin a note to that conversation, and nothing
notices — but the note's authority rule does not depend on the conversation,
only on the caller's place on the mission, and the caller could already write
arbitrary prose onto a mission they lead. And a consumer that wants to show
who called the agent must ask the conversation, using the identifier the note
carries; the note does not carry the answer a second time.

**There is still no foreign key.** ADR 0011's reasoning about foreign keys
holds, and more so now that a key would have somewhere to point. Every
foreign key in this codebase points inside its own crate. A key from
`mission_agent_notes.conversation_id` to `agent_conversations(id)` would make
the mission crate's schema depend on the agent crate's tables having been
deployed first, and would break the mission crate's own live-database test,
which applies only the mission crate's migrations — its table would fail to
create unless the agent crate's migrations had also been applied to the same
database. The identifier is stored the way the agent crate stores
`owner_code`: as a bare value, with no reference to another crate's tables.

**The two crates stay siblings.** The mission crate asks nothing about
conversations. It gains no dependency on the agent crate, and the agent crate
is untouched: no new port, no new method on its conversation usecase, and no
back-link from a conversation to a mission. The link runs one way, from the
note to the conversation. This is what makes the opaque identifier an honest
description rather than a euphemism — the mission crate is not deferring the
lookup, it has no way to make one.

What would change if verification is wanted later: the mission crate would
need a narrow port on its side, and the agent crate would need a way to
answer it that is not scoped to the caller — its `ConversationService` is
scoped, so a conversation belonging to someone else is *not found* rather
than forbidden, and the mission crate's actor carries no account role to
build one. That is the shape of the work, and it is deliberately not done
here: the desktop does not write mission agent notes yet, so nothing today
depends on the answer.

**The note this governs is retired by
[ADR 0024](0024-the-agent-mission-is-stored.md).** The mission agent note no
longer exists: the agent's account of what it did is the **mission summary**
on the agent mission, and the conversation it happened in is named by the
**agent mission attempt**, which lives in the agent crate and can therefore
link to the conversation with a real foreign key — the thing this decision
recorded as impossible. The reasoning above about opaque identifiers across a
crate boundary still stands for every other cross-crate reference; it is the
conclusion about this one link that has been overtaken.
