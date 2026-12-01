# LLM API keys are stored in plain text

The LLM API key in `agent_credentials.api_key` is stored as plain text.

The reference design this crate was built from stored its credential in plain
text "on purpose (demo)". We kept that, but the reasoning has changed: this is
not a demo any more, it is an app-wide shared secret for a paid service, and
plaintext storage is a decision rather than an oversight.

The reason is that the repository has no key-management story. Encrypting the
column would mean inventing one — a master key's own storage, its rotation, its
failure modes — and a half-built key-management scheme is worse than none,
because it looks like protection without providing it. The key is therefore
stored as plain text, never written to a log, never included in an error body,
and redacted in the aggregate's `Debug` impl.

The key is disclosed on exactly two responses: the single credential and the
active credential. The list response — which every admin can read — leaves it
absent.

When the repository gains key management, this decision should be revisited
rather than assumed: encrypting an existing column means migrating the rows.
