# An agent mission is not stored

An **agent mission** — a **Mission**, the **Custom agent** that runs it, and
the prompt that starts it — is the desktop's own work item. Nothing stores
it: the desktop assembles it when it enqueues the work and lets it go when
the mission is done. What survives is the **Mission** row and the **Mission
agent note** that names the **Conversation** the agent worked in.

The reason is the seam the feature sits on. The requirement that asked for
it scoped the work to the desktop application, and the domain had no place to
put the thing anyway: a mission's identity is already its project, its kind
and its code, and [ADR 0018](0018-a-mission-agent-note-names-its-conversation.md)
had already given the mission side the one link the feature needed — the
conversation the agent worked in. A table of agent missions would have been a
third place where "what happened to this mission" is written, and it would
have had to be kept in step with the note.

A mission that was started is told by its **conversation** existing, not by a
row of its own: the desktop creates the conversation when the turn begins, and
the note is written when the turn ends. A mission that failed leaves a note
that says so; a mission the user interrupted leaves a conversation and no
note, and is not finished.

Reversing this means a table in the mission crate, a usecase to write it, and
a rule for which of two records wins when they disagree. That is worth doing
when something needs the agent mission itself — a schedule that outlives the
desktop, an audit of what was asked of the agent — and not in anticipation of
one.
