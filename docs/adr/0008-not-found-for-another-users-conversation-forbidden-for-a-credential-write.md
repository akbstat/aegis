# Not found for another user's conversation, forbidden for a credential write

The agent's error surface splits `NotFound` from `Forbidden` on purpose, and
the split follows the secrecy of what was being asked for. A conversation
belonging to someone else is *not found*: the server does not confirm that
it exists. A credential write by a caller without the admin or root role is
*forbidden*: the credential is shared across the application, so its
existence is not a secret, and naming the caller as unauthorised is more
useful than a missing record.

The same rule is stated where a reader will meet it — in
`lib/crates/apis/src/agent.rs`, in the `Conversation owner` entry of the
glossary, and in PR #124 — but not in the API's own documentation, where a
reader looking for the disclosure rule will not find it. It is worth
recording here because the split looks like an inconsistency to anyone
reading the two error variants side by side without the reason.
