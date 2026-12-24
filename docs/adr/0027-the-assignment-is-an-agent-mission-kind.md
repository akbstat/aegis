# The assignment is an agent mission kind

An **Agent mission kind** gains a seventh value: the assignment. It is the work
of changing who is on a **Mission**. An agent mission whose kind is the
assignment says, in its project and in its mission code, which missions are to
have their **Assignee**s changed.

This amends the enumeration of the kinds in [ADR 0024](0024-the-agent-mission-is-stored.md),
which names six.

The assignment is not a family of work the way the other six kinds are. CRF, an
SDTM specification, an SDTM programming job, an ADaM specification, an ADaM
programming job and TFL each name a body of work with a shape of its own, and
[ADR 0024](0024-the-agent-mission-is-stored.md) made them finer than a
**Mission kind** because writing a specification and writing the programs that
follow it are different work. The assignment names none of those things. It
names an operation *on* a family of work: the people doing the CRF missions of
a project are changed as a group, and so are the people doing its SDTM
missions. What it applies to is named by the thing it applies to.

It sits in the same set anyway, because it is the same kind of thing — the work
the agent is set to do. An agent mission is stored, named by its project, its
kind and its code, owned by a **Leader** of the project, given an **Agent
mission attempt** and a **Mission summary** on exactly the same terms as every
other piece of work. The one thing that is different about the assignment is
what its code names.

**Why.** The set of agent mission kinds is the agent's vocabulary of work, and
work that the agent is to be set to do has to be sayable. The work of changing
who is on a project's missions is such work, and there was nowhere to say it:
the kind was refused by the domain, by the wire and by the database. An agent
mission is the record of an instruction — of the work, and of what the agent
said about it once the work was done — and an instruction nobody can record is
an instruction nobody can give.

**The mission code is free text.** For the other six kinds the code names one
piece of work. For the assignment it names what the work applies to: the group
of missions whose assignees are to be changed. The code is free text, and
nothing interprets it, checks it against the mission crate's kinds, or refuses
a code it does not recognise.

The reason is that the thing that reads the code — the **Custom agent** that
will carry out the work — is not written yet. A value whose meaning has no
producer must not be constrained by a guess about what it will be, and
checking the code against the mission crate's kinds would be exactly such a
guess. It would also give the agent crate a second mapping onto the mission
crate's vocabulary, and [ADR 0024](0024-the-agent-mission-is-stored.md) keeps
the two apart: there is no mapping between the two kinds, and a mission does
not say which half the agent is working on. It would be wrong the moment the
assignment is given a scope the mission crate does not have a kind for.

**The kind is appended, not inserted.** The kind's ordering is the listing
order — the agent missions of a project are sorted by project, then kind, then
code — so inserting the assignment in the middle would have moved existing rows
in every list response. It goes last, and the six kinds that were there before
keep exactly the positions they have always had.

**Why a new migration.** The database's check constraint lists the kinds the
domain knows, and it had to learn the seventh. The constraint is written by a
new migration rather than edited into the migration that created the table: the
migration tool checksums every applied migration and refuses one whose checksum
has changed, so a table that was created before this one has to be altered
rather than rewritten. The database learns the assignment in the same change as
the domain, because the row-to-domain conversion refuses a kind the domain does
not know — a database that accepted the assignment before the domain did would
make the project's list fail on that row.

**What this does not change.** The assignment is a value like the other six.
The usecase gains no branch that only it reaches, and the write, the attempt
and the summary rules are unchanged. The mission crate's own operations for
adding and removing an assignee are untouched: this records the instruction,
it does not carry it out. The custom agent that would carry it out is a
separate piece of work, and nothing in this decision anticipates it.

The desktop application keeps its own copy of the kind, and it does not learn
the assignment here. The desktop's copy is changed when the desktop is
migrated, on the platform the desktop is built for. The shared UI package's
labels for the kinds are left alone as well: it is a package the desktop and
the server's clients share, and its label for the assignment is added together
with the desktop that shows it. The repository's rule is
that a wire shape changes on both halves in the same commit, and this is a
deliberate exception of the kind [ADR 0024](0024-the-agent-mission-is-stored.md)
records: the desktop side of that feature was not part of that change either,
and the half that was broken was the half whose concept was being retired. The
break here is bounded — a response carrying the assignment is not understood by
the desktop until it is migrated — and the desktop's agent mission surface has
to learn the kind before the desktop is used against a project that holds one.

**"Assignment" is two senses, and the glossary separates them.** A **Mission**
is a unit of assignment: it is the assignment of people to work, which is why
the glossary lists "assignment" among the words to avoid for a mission. The
assignment agent mission kind is the work of *doing* the assigning. They are
different things in different entries, and the one the agent context talks
about is defined under **Agent mission kind**.

**Considered alternatives.**

- A separate concept with its own table — an "assignment" the agent was set to
  do, with its own attempts and its own record of what the agent said. That
  would have left the work of changing assignees outside the agent mission
  altogether: no kind, no natural key, no attempt, no summary, and a second
  place where "what the agent was asked to do" is written.
- A typed column naming the kind of mission the work applies to, so that the
  assignment's scope is a mission kind rather than free text. It would have
  had to be carried by every kind rather than by one, and it would have made
  the agent crate depend on the mission crate's vocabulary.
- Validating the code against the mission crate's kinds, for the same reason
  being wrong as above.
- Naming the kind something else — "reassignment", "staffing", "assignee" — to
  keep the word "assignment" for the mission crate. The word is wanted on the
  wire: it is what the requirement asked for and what the custom agent that
  will carry out the work will speak. The glossary is settled by defining the
  new sense, not by renaming the kind.
