# The agent mission's summary is written by the application

An **Agent mission attempt** the desktop records is owned by the
application, under the reserved owner `system` — not by the person who
pressed start. The attempt is what generates the agent mission's
**Mission summary**: the account is written when that attempt's run ends.

The person who pressed the button asked for the work; the desktop's
**Agent mission controller** did it, on the application's own behalf, and
the record says so. A run that is interrupted leaves nothing behind: the
attempt is removed, and the mission carries no summary and reads as not
started.

**Why.** [ADR 0024](0024-the-agent-mission-is-stored.md) made the attempt
the record of work actually done, and the attempt's owner is who did it.
The desktop's controller is the application: it calls the model, it
resolves the custom agent, it writes the prompt. Nothing about the run is
the pressing person's work, and writing it under their name would say
otherwise.

**What it costs.** The server's authority rules decide who may record a
`system` attempt and who may write the summary, and they are narrow:
`ensure_owner_is_the_caller` lets only an admin or a root record one,
`ensure_may_write_summary` lets only a project leader — or the owner of an
attempt — write the summary, and `system` is nobody's user code, so
recording the attempt does not make its recorder an owner. Running an
agent mission therefore needs an admin or a root user who leads the
project. The desktop checks both before it queues anything and refuses at
the press, rather than letting a run start and then fail to be recorded.

`list_agent_missions_attempts` filters the same way: a project leader
sees every attempt, and anybody else sees only the attempts owned by
their own code. A `system` attempt is therefore invisible to a general
user, and with it the conversation the work happened in. The page that
shows other owners' attempts is a separate feature, and this decision
does not reach it.

**What this does not change.** The controller stays the desktop's, and
[ADR 0022](0022-the-agent-mission-controller-is-the-desktop's.md) stands.
Nothing is scheduled on the server, and no server-side runner is built.
The kinds, the attempt's shape and the summary's field are as
[ADR 0024](0024-the-agent-mission-is-stored.md) left them.

**Considered alternatives.** The attempt could be owned by the person who
pressed start: every user could then run agent missions and read the
conversation, but the summary would be their account rather than the
application's, and it would say the work was theirs when it was not. The
server's authority rules could also be loosened — letting any
authenticated caller record a `system` attempt, letting the recorder
write the summary, and letting `system` attempts be listed for everyone —
which would open the feature to ordinary users. That is a change to the
server's authority model, it is not part of this work, and it is the way
to go if the feature is meant to be open to general users.
