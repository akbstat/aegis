# A custom agent links to nothing yet

A custom agent carries no reference to a conversation, and no conversation
carries a reference to a custom agent. The registry stands alone.

This is the same trade ADR 0011 makes for a mission agent note and ADR 0009
makes for a model id, and it is made for the same reason. A fact copied onto
the row is a second, weaker copy of something that lives elsewhere. ADR 0011,
as amended, now shows that trade in its resolved form: a mission agent note
dropped its copy of the conversation's owner and kept a pointer to the
conversation itself. The fact here
is that a conversation was started from a custom agent — and the place it lives
is the conversation's own system turn, which holds the preamble that was applied
and was written at the moment the conversation was created.

Applying a custom agent is a copy, and the copy is the whole design. The caller
reads the custom agent's preamble and hands it to the conversation as the
conversation's own prompt. From that moment the conversation holds its own
prompt, and editing the custom agent does not rewrite it — the same snapshot
shape ADR 0009 gives a turn's model. A conversation started from a custom agent
and a conversation started from the same text by hand are indistinguishable
afterwards, and they are indistinguishable because nothing downstream needs them
to differ.

What is lost is traceability: there is no way to ask which conversations came
from which custom agent, or which custom agent a conversation used. If a
consumer ever needs that — an audit of which configuration produced which
work — the honest place to record it is the conversation, at the moment the
desktop creates it, by naming the custom agent it read. A value written there
has a real producer and a real meaning. A column copied onto every custom agent
row has neither, and on a row that outlives the conversations it produced it
would be a claim about the past that nothing can check.

Reversing the decision is not a column. The conversation's write path changes —
the create operation grows a reference, the turn tree's rules have to say what
a conversation started from a custom agent means for its system turn, and every
conversation created by hand needs an answer for the case where there was no
custom agent. That is worth doing when a real consumer needs the link, not in
anticipation of one.
