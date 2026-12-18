# The mission page shows the chat surface

The agent mission page's panel is the chat surface itself — the same
component the home page mounts — with the list of the user's conversations
withheld and the composer removed.

This reverses an earlier decision. The mission-manager specification had
said the panel is "its own component over the same transcript shapes the
chat surface already renders, rather than the chat surface itself", on the
ground that the chat surface brings a conversation list of its own and a
composer, and that neither belongs on the page. The conversation-list half
of that reasoning holds: the mission list is the sidebar on this page. The
composer half holds too: the mission's **Conversation** is the agent's
record of what it did on the mission, and the **Mission agent note** that
names it is the summary of that record — so a message the user wrote into
that conversation would land inside the record the agent keeps, and the
note would not cover it. It would also race the desktop's own **Agent
mission controller**, which runs that conversation's turn in the same
process.

What is left of the original reasoning — that the panel must not be a
second reader with a second look — is why the panel is now the chat
surface rather than something built to look like it. The mission's
conversation is already a server conversation, read by the same command
and mapped by the same mapper the chat surface uses; the panel was
re-rendering shapes it already had.

**The composer is removed rather than offered.** The runtime renders its
composer unconditionally, and it has no feature flag for it and no
read-only mode. But the slot that holds the composer's root takes a
component, and a component that renders nothing is a component that
renders nothing: so the panel replaces the composer's root with one that
renders null, and the composer is not in the page at all.

Passing *nothing* to that slot would not have done it. The slot falls
back to the default root when it is given nothing, and the composer
stands; only the send button and the attach button accept nothing, and
each of those hides one button and leaves the composer standing. That the
removal takes a component rather than an absence is the runtime's own
design, and it is worth knowing: a reader who finds the replacement will
wonder why the composer was hidden rather than simply switched off.

The chat surface grows two flags to say all this: whether the list of the
user's conversations is shown, and whether the composer is offered. Both
are on by default, so the home page's chat is unchanged. The list is not
merely hidden when it is off — the user's conversations are not fetched at
all, because that list belongs to the home page and this one has a
sidebar of its own.
