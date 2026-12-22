# A batch create is atomic

A **batch** create lands whole or not at all. Every code in it is written, or
none of them is. This holds for the mission crate's batch of **Mission** rows
and for the agent crate's batch of **Agent mission** rows.

The mission crate's batch came first; the agent crate's follows it, and this
record says why once for both.

**Why.** A half-created set of work is worse than no set. The caller cannot
tell what exists — the create answers with a refusal, and a refusal says
nothing about what landed before it — and cleaning up means finding the rows
that did land, one by one, among the rows that did not. A caller who could
only retry the whole batch would have to guess what was there before, and a
study's worth of work is exactly the case where guessing is expensive.

**How.** The insert does not fail on a code that is already taken. It skips
the conflicting row and returns the rows it did insert, and the adapter
compares what came back against what was asked for: a shortfall means a code
was taken, and the comparison works out which one. The transaction is then
rolled back, so the batch lands whole or not at all.

Letting the constraint fire instead would give a bare key violation with no
indication of which code was taken. For a list of thirty that is the
difference between a two-second fix and a manual diff, so the adapter names
the offending code rather than leaving the caller to find it.

The comparison counts occurrences rather than presence: a code that appears
twice in the batch is inserted once and skipped once, and it is still the
code to report. The first such code in the order the caller asked for is the
one named.

**What a batch is not.** It is not a partial success: there is no report of
which codes landed and which did not, and a failure carries no list of what
was created. It does not span two projects or two kinds — the port states the
project and the kind once, so the port itself cannot vary them from one row
to the next. And it carries no cap on how many codes one request may hold:
the agent crate's duplicate check is one pass against a set rather than a scan
of a growing list, so a long batch there costs time proportional to its length
and not to its square. The mission crate's check scans a growing list, so its
batch is quadratic in the number of codes — a difference between the two
crates, and not a rule. A limit is a policy, and neither crate has made one.

**The naming.** The operation is called a **batch** at every layer above the
repository and a **bulk create** at the repository port. This follows the
terminology crate, where the split was first made, and the mission crate
followed it. The two words are not synonyms chosen at random: the repository
writes a set of rows, and the batch is the operation a caller performs.

**The one place the two ports differ.** The mission crate's port takes the
codes alone, because the database mints a mission's id. The agent crate mints
every id in the usecase, so its port cannot take bare codes; it states the
project and the kind once and takes the prepared rows beside them. The
guarantee the mission crate's port makes survives the translation — the port
itself still cannot vary the project or the kind from one row to the next.

**Why this is recorded.** The reason the mission crate's batch is atomic was
written down in a scratch file that is not part of the repository, so a
reader of this decision had nowhere to find it. It is here now, for both
crates, so that the second reader is not the first.
