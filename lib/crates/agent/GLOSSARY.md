# Agent

The vocabulary of the `agent` crate: the conversation tree the desktop app
renders, and the LLM credentials the server holds on the app's behalf.

The crate stores two things and reasons about neither of them at runtime: the
**conversation** between a user and a model, and the **credential** used to
reach that model. The agent itself runs in the desktop app; the server is
storage plus the rules about who may read and write what.

## Language

**Conversation**:
A named, owned tree of turns. One entry in a sidebar.
_Avoid_: Chat, Thread, Session

**Turn**:
One node in a conversation's tree: the system prompt, one user input, or one
complete agent reply. A turn holds an ordered list of parts.
_Avoid_: Message — a turn is not one message; a single agent turn can hold
several

**Part**:
An ordered component of a turn — reasoning, text, a tool call, a tool result,
or an error. A turn is read as a whole set of parts.
_Avoid_: Message, Chunk

**Branch**:
A root-to-leaf path through a conversation's turn tree.
_Avoid_: Path

**Active branch**:
The branch a conversation points at. New messages continue from it, and it is
the branch the agent is shown.
_Avoid_: Current thread, Selected branch

**Fork**:
Adding a *sibling* turn to an existing user turn, creating a second branch
that shares everything above it. The forked turn and its reply leave the
branch.
_Avoid_: Branch, Edit, Regenerate, Retry

**System turn**:
A conversation's root turn. It holds the system prompt as its single text
part and is never replayed as a message.
_Avoid_: System message, Preamble — the preamble is the prompt *as sent to the
provider*, which is not the same thing as the turn

**Summary**:
The agent's account of the turns below a point on a branch, given to it in
place of those turns. Derived from those turns; not one of them.
_Avoid_: Compaction, Condensation, Digest

**Agent's view**:
The history actually sent to the model. It may be shorter than the
conversation — a summary stands in for the turns it covers. The transcript
and the agent's view can disagree.
_Avoid_: Context — the conversation is not the context; the context is the
agent's view

**Model history**:
The agent's view expressed as the provider's message list: the preamble
outside the messages, a summary standing in for the turns it covers, then one
message per user turn, then the parts of each agent turn folded into assistant
and tool-result messages.
_Avoid_: Payload, Request

## Credential

**Credential**:
One LLM service's name, endpoint, API key and model — the unit the
application stores so that it can call a model. The credential is shared by
the whole application, not owned by a user.
_Avoid_: Endpoint — an endpoint is only the base URL; Model — a model is only
the id

**Context window**:
How many tokens a model holds at once. It belongs to the credential, because
the credential is what names the model. A credential without one has not had
it measured; the application then assumes a conservative window rather than
none.
_Avoid_: Token limit, Max tokens

**Active credential**:
The single credential the application uses. At most one is active at a time;
the application may have none.
_Avoid_: Default credential, Current credential

**Conversation owner**:
The user a conversation belongs to, identified by the user's code. A
conversation belonging to someone else is *not found* — the server does not
confirm that it exists.
_Avoid_: Author, Created by
