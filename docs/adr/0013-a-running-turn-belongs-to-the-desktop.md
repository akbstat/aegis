# A running turn belongs to the desktop

A reply that is still being written belongs to the desktop, not to the
view that happens to be showing it. The desktop's Rust process holds
each running turn — what the model has produced, how to stop it, and
who is watching — and the webview subscribes to that. The chat runtime
keeps the transcript, the composer, the conversation list and the send
flow; it does not own the streaming state of the reply.

The chat runtime is a headless library, and three of its properties
rule it out as the owner of a reply that survives navigation. Its store
is created when the chat mounts and dies with it. It holds one stream
at a time, and it tears that stream down when the user selects another
conversation. And it has no notion of a turn: it can stop *reading* a
reply, but nothing about it can stop the work. The desktop already
answers that last point with a command of its own, recorded in
[ADR 0012](0012-stopping-a-turn-is-a-command.md); what it did not have
was anywhere to put a reply that is on its way while the user is away.

So the desktop grew one. The running-turn registry holds the turns
that are running, what each has produced, and the subscribers watching
them. A subscriber that goes away is dropped rather than failing the
turn — losing a viewer never costs the user the answer. A subscriber
that arrives late is handed what the turn has produced so far, so a
reply that was already on its way is picked up rather than missed.

The subscribers belong to the **registry**, not to a turn: one
subscription carries the events of every turn that is running. That
matters because the order is the ordinary one — the subscription is
opened when the chat is shown, and the turn starts later, when the user
writes. A subscriber that was only told about the turns that happened
to be running when it arrived would never hear about that turn at all,
and the reply would never be shown.

What this buys is that the user can look away. Switching conversations,
navigating to another page and closing the window all leave the model
working, and the reply is in the transcript when it ends. More than one
conversation can be answered at once, because each running turn is the
desktop's own and the runtime's single stream no longer holds them all
back. And a view that comes back to a conversation it left is shown the
reply as it stands, in the same shape a recorded reply has — the same
bubble, the same tool cards, the same reasoning.

What it gives up is the runtime's streaming machinery for the reply
that is arriving. The desktop keeps its own account of what the model
has produced, built from the events the turn already produces, and that
account is a **preview**: the reply that is persisted is still the
runner's own transcript of what the model said, and that is the
record. The two are expected to agree, and where they might not — the
runner prefers the transcript when a run ends with an answer — the
persisted reply is the one that counts.

The chat surface owns the message list to make the folding work: the
runtime's messages, with the reply that is arriving put in place of
whatever the runtime is showing for it. That makes the thread a
controlled value, and it is the one part of the chat that the desktop
now has to keep correct. It is also what lets the reply that is
arriving and the reply the runtime is streaming be one reply rather
than two.
