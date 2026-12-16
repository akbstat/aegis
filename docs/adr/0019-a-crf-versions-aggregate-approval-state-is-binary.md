# A CRF version's aggregate approval state is binary

A **CRF version**'s approval state is read off its forms and has exactly two
readings: every form is approved, or not every form is approved. A version
with two approved forms out of three is pending — not mostly approved.

**Approval is per form; the aggregate is a reading of those forms.** Each
**CRF form** carries its own approval state, set by a mission's QC through
the dedicated approve endpoint and gated on that mission carrying no open
**mission issue**. No version-level approval is stored anywhere. The pie
card in the project workspace and the status header of the CRF list page are
two readings of one concept, not two pieces of state.

**There is no third reading.** A granular aggregate — all approved, none
approved, some approved — would say more than the binary one, and it was
rejected. The domain stores a boolean, so a third state would have to be
inferred from a count that no component holds; the list page's status filter
would need an option for a state no form is ever in; and the approval gate
is a property of a single form and its mission, so it cannot produce a
mixed version in the first place.

**The consequence is that a nearly-approved version reads as pending.** A
version two thirds approved shows a pending indicator in the CRF list page's
status header, and a pie chart two thirds green in the project workspace.
Both are right, and they are right in the same way: the version is not
finished being approved. This is recorded because the two surfaces are far
apart on screen, and a reader who has seen only one of them can reasonably
expect the other to say something different.
