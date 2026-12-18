# The agent mission controller is the desktop's own

The **Agent mission controller** — the queue of agent missions waiting to
run — lives in the desktop's Rust process, beside the registry of the turns
that are running. One controller serves the whole application: the main shell
and a project's workspace window share it, and the queue survives the user
navigating away from the page that started the work.

The server is where the missions live, so a controller there would be the
obvious place to put this. It is not, for the reason
[ADR 0010](0010-the-desktop-calls-the-model.md) gives: the model is called
from the desktop, so the work cannot be scheduled where the model is not. A
server-side queue would have to ask the desktop to run each mission, which is
the same arrangement with an extra hop and a second failure mode.

What this costs is named: the queue does not survive the desktop being
closed, and it does not span two desktops two people have open. What it buys
is that a mission runs in the process that can actually run it, and that a
reply is produced whether or not anyone is looking — the same bargain
[ADR 0013](0013-a-running-turn-belongs-to-the-desktop.md) struck for a turn.
