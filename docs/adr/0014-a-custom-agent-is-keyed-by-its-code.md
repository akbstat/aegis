# A custom agent is keyed by its code

A custom agent's primary key is its code — a text column. It has no UUID, and no
second identifier of any kind. The code is the only thing that names it: it is
the path segment a caller asks for, the key the uniqueness constraint is written
against, and the argument the repository port takes.

Every other table in this crate is keyed by a UUID. ADR 0011 records that as the
crate's convention, and the reasoning behind it: the client owns the id of the
message it renders optimistically and passes it down, so the rendered message and
the persisted turn are one row, and a UUID column would force a second identity
and a reconciliation step. That reasoning does not reach a custom agent. No
client ever mints an id for one, and no optimistic render depends on it — the
custom agent is read before the conversation it will start, and the caller names
it by the code it already knows.

Keeping a surrogate would have meant threading it through the repository port,
the row mapping, the views and the wire types, and then deciding which of the two
the URL carries. Since the code is the only identifier a caller ever holds, the
surrogate would have been an identity with no user — present in every layer,
consulted by none. The rule ADR 0009 states applies: a value copied onto every
row has no producer and no meaning.

The cost is that the crate's tables are no longer uniformly keyed, and ADR 0011's
statement now carries an exception. This one table is the exception. The
repository port for custom agents is also the first in the crate to take a
`&str` where its siblings take a `Uuid` — a divergence that reads as an accident
unless it is known to be deliberate.

The second cost is that the code cannot be changed once written, because it is
the key. That is a rule rather than a limitation: the code was never meant to
change, and a rename is a delete and a create. Reversing the decision means a
migration that adds a UUID column, backfills it, re-points the primary key and
the uniqueness constraint, and rewrites every query that reads a custom agent —
so the decision is worth writing down rather than leaving to the next reader of
the migration.
