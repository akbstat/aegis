# The agent mission is stored

This supersedes [ADR 0020](0020-an-agent-mission-is-not-stored.md).

An **agent mission** is now a stored thing. It lives in the `agent` crate,
beside the **Conversation** the work happens in, and it is written down in
the same way a **mission** is: named by its project, its kind and its code,
with the three naming it together and unique together.

It is not the mission crate's mission, and it does not replace it. A mission
is the assignment of people to work, and it carries the assignees and the
review findings. An agent mission is the work the agent is set to do, and it
carries what the agent said about it. The two answer different questions, so
nothing is written twice and there is never a question of which record wins.

Beside it sits the **agent mission attempt**: the record of work actually
done. It names the agent mission it attempts, the owner who did the work, the
**Custom agent** it ran under, and the Conversation it happened in. One owner
holds one attempt on one agent mission.

**Why now.** ADR 0020 argued that a table of agent missions would be "a third
place where 'what happened to this mission' is written", and named the cost
of reversing itself: "a rule for which of two records wins when they disagree".
The cost is paid, and the answer is that the records do not overlap. The
mission says what work the project has and who is on it. The agent mission
says what the agent was asked to do and what it did. Neither states the
other's facts, so there is nothing to disagree about — and retiring the
**mission agent note** leaves two places rather than three.

**The link to the conversation is now a real foreign key.** This is the
change that was not possible before, and it is why the work moved crates.
ADR 0018 refused a foreign key from `mission_agent_notes.conversation_id` to
`agent_conversations(id)` because the mission crate's live-database test
applies only the mission crate's migrations — the table would fail to create
unless the agent crate's migrations had also been applied. The attempt has no
such problem, because it is in the agent crate: the conversation and the
custom agent are its own tables. The link is checked by the database, and a
refused one says what is missing rather than failing as a broken database.

**The kinds are finer than the mission crate's.** A **mission kind** is CRF,
SDTM, ADaM or TFL. An **agent mission kind** is CRF, an SDTM specification,
an SDTM programming job, an ADaM specification, an ADaM programming job or
TFL: writing a specification and writing the programs that follow it are
different work, done from different prompts, and the agent is set to one of
them at a time. There is no plain "sdtm" agent mission, and there is no
mapping between the two kinds — a mission does not say which half the agent
is working on.

**The attempt is not called a worker.** "Worker" is already a **project team**
role, and the glossary tells the reader to avoid it for the running side of an
agent mission; the agent mission controller's own entry lists it among the
words not to use. A second, unrelated "worker" in the same glossary would
have to be disambiguated forever. The attempt is the record of one try at the
work, by one owner, in one conversation, and that is what it is called.

**What this does not change.** The **agent mission controller** stays the
desktop's, and [ADR 0022](0022-the-agent-mission-controller-is-the-desktop's.md)
stands: the model is called from the desktop, so the work cannot be scheduled
where the model is not. Nothing here schedules anything, and no server-side
runner is built. The reserved `system` owner is recorded, and an admin or a
root may record an attempt under it, but nothing in this change runs the work
on the application's own initiative.

**What it costs.** The desktop reads the note's endpoints, and they are gone,
so the desktop's agent mission page breaks until it is migrated to the new
surface. The repository's rule is that a wire shape changes on both halves in
the same commit; that rule is broken here on purpose, because the desktop side
of this feature is not part of this change, and the half that is broken is
the half whose concept — the note — is being retired. The rule resumes when
the desktop side is built.

**The note's table stays.** `mission_agent_notes` is left in the database,
unowned. Dropping it is irreversible, and the desktop still reads it until
the desktop side of this feature is built. No migration drops it.

**The break named above is over.** The desktop side of this feature has
since been built: the desktop's agent mission page reads the agent crate's
surface, and the mission agent note — its endpoints and the desktop's code
for them — is gone. The repository's rule holds again: a wire shape changes
on both halves in the same commit. The reasoning above still stands — the
agent mission is a stored thing in the agent crate, beside the conversation,
with the work done on it recorded as attempts — and the note's table stays
where it is, with nothing reading it.

**The kinds have grown.** [ADR 0027](0027-the-assignment-is-an-agent-mission-kind.md)
adds a seventh kind: the assignment, the work of changing who is on a mission.
It is not a family of work the way the other six are — it is an operation on
one — so the enumeration above is no longer the whole list. The reasoning
above still stands: an agent mission kind is the work the agent is set to do,
and the assignment is such work.

**The rule is broken again.** The desktop's own copies of the kind do not
learn the assignment, so the wire shape changes on one side of the boundary
first. That is deliberate, and ADR 0027 says why and what it costs: the
desktop's agent mission surface has to learn the kind before the desktop is
used against a project that holds an assignment.
