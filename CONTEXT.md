# Aegis

Aegis is a clinical-programming workbench. A **project** is one study; the
clinical content of a study is authored inside it — the CRF forms that
capture data, the SDTM model that describes the data, and the missions
that assign the people who build it.

Every term below is defined once, here. The `_Defined in_` line names where
the concept lives in code; the code and this file are two views of the same
thing, and the code is where a term is *implemented*, not where it is
*defined*.

## Project

**Project**:
One study. The unit that owns a clinical programme, its people, and its
authored content.
_Avoid_: Study, Trial, Product
_Defined in_: `lib/crates/project/src/domain/project.rs`

**Project branch**:
A named line of work inside a project. At most one branch is active at a
time — activating one deactivates the other in a single transaction — and a
branch is never removed, only deactivated.
_Avoid_: Environment, Sandbox, Stream
_Defined in_: `lib/crates/project/src/domain/project_branch.rs`

**Project configuration**:
A project's settings: its working **project language**, its **project tag**
list, and the **SDTM-IG version** and **SDTM terminology version** it
targets. A configuration is replaced whole, never merged field by field.
_Avoid_: Project settings, Preferences
_Defined in_: `lib/crates/project/src/domain/project_configuration.rs`

**Project tag**:
A key/value label carried by a project.
_Avoid_: Label, Category
_Defined in_: `lib/crates/project/src/domain/project_tag.rs`

**Project language**:
The language a project's content is authored in — English or Simplified
Chinese. It selects which language variant of a description applies.
_Avoid_: Locale, Language tag
_Defined in_: `lib/crates/project/src/domain/project_language.rs`

**Project team**:
The people on a project, split into **leader** and **worker** roles. A
person may be both. The team is one thing with two role buckets, not a list
of per-person memberships.
_Avoid_: Member, Participant, ProjectMember
_Defined in_: `lib/crates/project/src/domain/project_member.rs`

**Unblinded team**:
The second, parallel **project team** whose people may see unblinded data.
A project carries two teams; they are independent of one another.
_Avoid_: Blind team, Second team, Unblind members
_Defined in_: `lib/crates/project/src/domain/project.rs`

**Leader**:
A person on a **project team** who may change the project's content.
_Avoid_: Owner, Manager, Admin
_Defined in_: `lib/crates/project/src/domain/team_role.rs`

**Worker**:
A person on a **project team** who may work on the project but not change
its content.
_Avoid_: Member, Staff
_Defined in_: `lib/crates/project/src/domain/team_role.rs`

## Mission

**Mission**:
A unit of assignment within a project, scoped to one **mission kind** and
one piece of that work. It is what carries the people doing the work.
_Avoid_: Task, Assignment, Job — an assignment is an **Agent mission kind**,
the work of changing who is on a mission
_Defined in_: `lib/crates/mission/src/domain/mission.rs`

**Mission kind**:
The kind of work a **mission** covers: CRF, SDTM, ADaM, or TFL. A mission
is identified by its project, its kind, and its code.
_Avoid_: Mission type, Work type
_Defined in_: `lib/crates/mission/src/domain/mission_kind.rs`

**Mission role**:
The role an **assignee** holds on a **mission**: Dev or QC. It is a role in
the work, not an **account role**.
_Avoid_: Role, Assignee role
_Defined in_: `lib/crates/mission/src/domain/mission_role.rs`

**Assignee**:
A person on a **mission**, in one **mission role**. A mission may hold the
same person twice under different roles.
_Avoid_: Taker, Member, Participant
_Defined in_: `lib/crates/mission/src/domain/assignee.rs`

**Mission issue**:
A review finding raised against a **mission**, optionally against a
**target item** within it. Its description is editable; its state and its
comments are not.
_Avoid_: Issue, Defect, Ticket, Bug
_Defined in_: `lib/crates/mission/src/domain/issue.rs`

**Issue comment**:
An append-only comment on a **mission issue**. Comments are never edited
or removed.
_Avoid_: Comment, Note, Reply
_Defined in_: `lib/crates/mission/src/domain/issue_comment.rs`

**Issue state**:
Whether a **mission issue** is opened or closed. Reopening is allowed.
_Avoid_: Status
_Defined in_: `lib/crates/mission/src/domain/issue_state.rs`

**Target item**:
The thing a **mission issue** is raised against inside its mission.
_Avoid_: Subject, Target
_Defined in_: `lib/crates/mission/src/domain/issue.rs`

**Agent mission**:
A unit of work the agent is set to do inside a project. It is named by its
project, its **Agent mission kind** and its code, and it carries the
**Mission summary** of what the agent did on it. It is stored, in the agent
crate — beside the **Conversation** the work happens in, because the two are
one area of the domain.
_Avoid_: Agent task, Agent job, Queue item
_Defined in_: `lib/crates/agent/src/domain/agent_mission.rs`

**Agent mission attempt**:
One try at an **Agent mission**: who did it, under which **Custom agent**, and
in which **Conversation**. It comes into existence when the work starts, so an
agent mission with no attempt is one nobody has begun. One owner holds one
attempt on one agent mission. The owner is a person's code, or the reserved
word `system` for the work the application does on its own — the desktop's
**Agent mission controller** is the application, so the work it runs is the
application's.
_Avoid_: Worker, Runner — a worker is a person on a project team, and a
runner is the thing that runs a turn
_Defined in_: `lib/crates/agent/src/domain/agent_mission_attempt.rs`

**Agent mission kind**:
The kind of work an **Agent mission** covers: CRF, an SDTM specification, an
SDTM programming job, an ADaM specification, an ADaM programming job, TFL, or
an assignment. It is finer than a **Mission kind**: writing a specification
and writing the programs that follow it are different work, and the agent is
set to one of them at a time.
An assignment is the one kind that is not a family of work: it is the work of
changing who is on missions, and its mission code names the missions whose
**Assignee**s are to be changed — free text, naming a group rather than one
piece of work.
_Avoid_: Mission kind — the two are different vocabularies
_Defined in_: `lib/crates/agent/src/domain/agent_mission_kind.rs`

**Mission summary**:
The agent's own account of what it did on an **Agent mission**. It is absent
while the work is still to be done, and it is written — by the application,
on its own behalf — when the **Agent mission attempt** that recorded the work
ends.
_Avoid_: Summary — that is the agent's account of the turns below a point on
a branch; this one is the agent's account of what it did
_Defined in_: `lib/crates/agent/src/domain/agent_mission.rs`

**Agent mission controller**:
The desktop's queue of **Agent mission**s: it holds the ones waiting to run,
runs them one at a time by default, in the order they were enqueued, and
drops the one the user interrupts.
_Avoid_: Scheduler, Worker, Runner
_Defined in_: `apps/desktop/aegis-desktop/src-tauri/src/agent/mission.rs`

**Batch**:
Several things created in one request, sharing what they share and differing
only in what differs. A batch of agent missions shares one project and one
kind, and differs only in its mission code. A batch lands whole or not at
all: it is either all there or none of it.
_Avoid_: Bulk — a bulk is what the storage writes, and a batch is what a
caller asks for
_Defined in_: `lib/crates/agent/src/usecase/agent_mission_usecase.rs`

## CRF

**CRF version**:
A named set of **CRF forms** for a project — the unit a version of the
data-capture design belongs to.
_Avoid_: CRF, Form version
_Defined in_: `lib/crates/crf/src/domain/crf_version.rs`

**CRF form**:
One page of a **CRF version** — the unit a form is designed and approved
in. A form carries its own **approval** and its own reference state.
_Avoid_: Form, Page, Case report form
_Defined in_: `lib/crates/crf/src/domain/crf_form.rs`

**Approval**:
Whether a **CRF form** has been signed off. Approval is binary — a form is
approved or it is not, and a form that is not approved is pending. Not
submitted is a separate submission flag, not a form of approval. A
mission's QC may approve a form, and only while that mission carries no
open **mission issue**.
_Avoid_: Approval state, Review status, Sign-off, Not submitted
_Defined in_: `lib/crates/crf/src/domain/crf_form.rs`

**Not submitted**:
Whether a **CRF form**, **CRF item**, **CRF option** or **CRF unit** was
submitted for review. It is a submission flag, not an **approval** — a form
can be approved and not submitted, or submitted and not approved. Marking an
owner not submitted clears the annotations written against it and everything
under it, and while the flag stands no annotation is written there.
_Avoid_: Not approved, Pending, Unsubmitted
_Defined in_: `lib/crates/crf/src/domain/crf_form.rs`

**Reference**:
Material kept to be offered to the user or the AI that maps **CRF** contents
onto **project SDTM variables**. A reference comes in kinds; the kind defined
here is the **CRF reference form**. Not to be confused with **Study
Reference**, an **SDTM domain category**.
_Avoid_: Reference CRF, Template
_Defined in_: `apps/desktop/aegis-desktop/src/features/reference`

**CRF reference form**:
A **CRF form** kept as a **reference**: it is offered to the user or the AI
mapping CRF contents onto **project SDTM variables**. A form is a CRF
reference form once its reference state is set.
_Avoid_: Reference CRF, Template form, Reference form
_Defined in_: `lib/crates/crf/src/domain/crf_form.rs`

**CRF item**:
One field of a **CRF form**, of one **CRF item kind**.
_Avoid_: Field, Item, Question
_Defined in_: `lib/crates/crf/src/domain/crf_item.rs`

**CRF item kind**:
What a **CRF item** is: text, selection, checkbox, datetime, or label. The
kind decides which fields the item may carry.
_Avoid_: Item type, Data type
_Defined in_: `lib/crates/crf/src/domain/crf_item_kind.rs`

**CRF option**:
One allowed value of a selection **CRF item**.
_Avoid_: Choice, Value, Answer
_Defined in_: `lib/crates/crf/src/domain/crf_option.rs`

**CRF unit**:
The unit a numeric **CRF item** is captured in.
_Avoid_: Unit type, Measure
_Defined in_: `lib/crates/crf/src/domain/crf_unit.rs`

**EDC type**:
The capture system a **CRF version** is built for: Rave, eCollect V6, or
eCollect Legacy.
_Avoid_: EDC, Capture system, Platform
_Defined in_: `apps/desktop/aegis-desktop/src-tauri/src/http/crf/version.rs`

**Annotation**:
A note attached to a **CRF form**, **CRF item**, **CRF option** or
**CRF unit** — whichever its **annotation owner** names.
_Avoid_: Comment, Note, Remark
_Defined in_: `lib/crates/crf/src/domain/annotation.rs`

**Annotation owner**:
The kind of CRF entity an **annotation** is attached to: a form, an item, an
option, or a unit.
_Avoid_: Annotation target, Subject
_Defined in_: `lib/crates/crf/src/domain/annotation.rs`

**Domain annotation**:
A named category of **annotation** owned by a **CRF form**. It groups the
annotations written against that form. It has nothing to do with an
**SDTM model domain**.
_Avoid_: SDTM domain, Domain, Annotation category
_Defined in_: `lib/crates/crf/src/domain/domain_annotation.rs`

## Terminology

**Terminology version**:
A release of controlled terminology, of one **terminology kind**.
_Avoid_: Terminology, Terminology release
_Defined in_: `lib/crates/terminology/src/domain/terminology_version.rs`

**Terminology kind**:
The standard a **terminology version** belongs to: SDTM or ADaM.
_Avoid_: Terminology type, Standard
_Defined in_: `lib/crates/terminology/src/domain/terminology_kind.rs`

**Code list**:
A named set of coded values inside a **terminology version**.
_Avoid_: Codelist, Value list, Value set
_Defined in_: `lib/crates/terminology/src/domain/code_list.rs`

**Code item**:
One value in a **code list**.
_Avoid_: Codelist item, Term, Value
_Defined in_: `lib/crates/terminology/src/domain/code_item.rs`

**Submission value**:
The value submitted for a **code list** or **code item**, as opposed to its
synonym, definition, or NCI preferred term.
_Avoid_: Value, Term value
_Defined in_: `lib/crates/terminology/src/domain/code_list.rs`

**Extensible**:
Whether a **code list** accepts values beyond the ones it enumerates.
_Avoid_: Open, Extendable
_Defined in_: `lib/crates/terminology/src/domain/code_list.rs`

## SDTM model

**SDTM model**:
The global, study-independent definition of SDTM — its versions, domains,
and variables. It is the template every project copies from.
_Avoid_: SDTM version, SDTM domain (when the standard is meant)
_Defined in_: `lib/crates/domain-model`

**SDTM model version**:
One release of the SDTM model. Referenced by a project through its
**SDTM-IG version** configuration.
_Avoid_: SDTM version, SDTM model, Model version
_Defined in_: `lib/crates/domain-model/src/domain/sdtm_version.rs`

**SDTM model domain**:
One domain of the SDTM model (AE, DM, …), with its **domain category**,
descriptions, and variables.
_Avoid_: SDTM domain (when the standard is meant), Domain
_Defined in_: `lib/crates/domain-model/src/domain/sdtm_domain.rs`

**Domain category**:
The SDTM class an **SDTM model domain** or **project SDTM domain** belongs
to: Special Purpose, Interventions, Events, Findings, Trial Design,
Relationships, or Study Reference.
_Avoid_: Domain type
_Defined in_: `lib/crates/domain-model/src/domain/domain_category.rs`

**SDTM variable**:
One variable of an **SDTM model domain**.
_Avoid_: Variable, Item, Field
_Defined in_: `lib/crates/domain-model/src/domain/sdtm_variable.rs`

**Variable type**:
Whether an **SDTM variable** is Numeric or Character.
_Avoid_: Data type
_Defined in_: `lib/crates/domain-model/src/domain/variable_type.rs`

**Variable core**:
An **SDTM variable**'s SDTM core — Required, Expected, Permissible, or
Supplemental.
_Avoid_: Core, Variable status
_Defined in_: `lib/crates/domain-model/src/domain/variable_type.rs`

**Variable role**:
An **SDTM variable**'s SDTM role — Identifier, Topic, Timing, Record
Qualifier, Synonym Qualifier, Variable Qualifier, Grouping Qualifier, or
Rule. A variable role is not a **key variable**.
_Avoid_: Role, Variable type, Key variable
_Defined in_: `lib/crates/domain-model/src/domain/variable_type.rs`

**Controlled terminology**:
The **code list** attachment on an **SDTM variable**, naming the values the
variable may take and the format it takes them in.
_Avoid_: Terminology, Codelist
_Defined in_: `lib/crates/domain-model/src/domain/variable_type.rs`

**Variable description**:
A per-language label for an **SDTM variable**.
_Avoid_: Label, Variable label
_Defined in_: `lib/crates/domain-model/src/domain/sdtm_variable.rs`

**Domain description**:
A per-language description and structure note for an **SDTM model domain**
or **project SDTM domain**.
_Avoid_: Description, Domain label
_Defined in_: `lib/crates/domain-model/src/domain/sdtm_domain.rs`

**SDTM-IG version**:
The release of the SDTM implementation guide a project targets. It is a
pointer on a **project configuration**, not an **SDTM model version**.
_Avoid_: SDTM version, SDTM model version, SDTM-IG
_Defined in_: `lib/crates/project/src/domain/model_version.rs`

**SDTM terminology version**:
The release of SDTM controlled terminology a project targets. It is a
pointer on a **project configuration**, not an **SDTM model version** — and
not the **terminology version** that holds the code lists themselves.
_Avoid_: SDTM version, Terminology version
_Defined in_: `lib/crates/project/src/domain/terminology_version.rs`

## Project SDTM

A project realises the SDTM model for its own study. The project's copy
is editable; the model it was copied from is not.

**Project SDTM version**:
One snapshot of a project's SDTM model tree. A project may have several,
and each is independent.
_Avoid_: SDTM version, SDTM model version
_Defined in_: `lib/crates/sdtm-project/src/domain/sdtm_project_version.rs`

**Project SDTM domain**:
One domain (AE, DM, …) inside a **project SDTM version** — the project's own
copy of a domain from the **SDTM model**.
_Avoid_: SDTM domain (when a project's copy is meant), Domain
_Defined in_: `lib/crates/sdtm-project/src/domain/sdtm_project_domain.rs`

**Project SDTM variable**:
One variable of a **project SDTM domain** — the project's own copy of an
**SDTM variable**, carrying its own **conversion rule**s.
_Avoid_: SDTM variable, Variable
_Defined in_: `lib/crates/sdtm-project/src/domain/sdtm_project_variable.rs`

**Key variable**:
A **project SDTM variable** a **project SDTM domain** is identified by. A
domain's key variables must already exist as variables of that domain.
_Avoid_: Primary variable, Identifier, Variable role
_Defined in_: `lib/crates/sdtm-project/src/domain/sdtm_project_domain.rs`

**Variable source**:
Where a **project SDTM variable**'s value comes from: Protocol, Derived,
Assigned, CRF, or eDT.
_Avoid_: Source type, Origin
_Defined in_: `lib/crates/sdtm-project/src/domain/conversion_rule.rs`

**Conversion rule**:
The rule that derives a **project SDTM variable**'s value from its
**variable source**. The rule text is opaque — nothing parses or evaluates
it.
_Avoid_: Derivation, Mapping, Transform
_Defined in_: `lib/crates/sdtm-project/src/domain/conversion_rule.rs`

## Structure

**Structure**:
A tree of folders and files describing a project folder layout. Its
**structure level** decides whether it is a reusable template or one
project's own copy.
_Avoid_: Folder structure, Directory tree, Template
_Defined in_: `lib/crates/structures/src/domain/structure.rs`

**Structure level**:
Whether a **structure** is a template or belongs to a project.
_Avoid_: Level, Type, Scope
_Defined in_: `lib/crates/structures/src/domain/structure_level.rs`

**Structure node**:
One entry in a **structure** — a folder or a file. A node is named by its
own name among its siblings; its nesting comes from its parent, and the
server stores no path.
_Avoid_: Path, File, Folder, Node
_Defined in_: `lib/crates/structures/src/domain/node.rs`

**Migration**:
A rule attached to a **structure node** naming the directory and the filter
that decide what moves with the node.
_Avoid_: Move rule, Transformation
_Defined in_: `lib/crates/structures/src/domain/migration.rs`

**Standard folder structure**:
The **structure** template for the standard statistical-programming project
layout, defined by an external SOP.
_Avoid_: Folder template, Default structure
_Defined in_: `lib/crates/structures/src/domain/structure.rs`

**Scaffold**:
The ordered filesystem operations a **structure** resolves to, plus the
nodes that could not be planned. It is a plan, not an action.
_Avoid_: Plan, Init report
_Defined in_: `lib/crates/scaffolding/src/scaffold.rs`

**Skip reason**:
Why a **structure node** could not be scaffolded.
_Avoid_: Failure, Error
_Defined in_: `lib/crates/scaffolding/src/report.rs`

**Study code**:
The code that names a study. Its product and trial are derived from it; a
code with no separator carries no trial.
_Avoid_: Study identifier, Project code
_Defined in_: `lib/crates/scaffolding/src/context.rs`

## Agent

The agent is the LLM the application talks to. It runs in the desktop app;
the server holds its state and the rules about who may read and write what.

**Custom agent**:
A named, reusable configuration of the agent: a description of what it is
for, a **Custom agent preamble**, and the names of the **Tool**s it may call —
the names the **Tool repository** resolves.
It is recorded so that a caller can initialise an agent from it. It is shared by
the whole application — it belongs to no user — and writing one requires the
admin or root role.
_Avoid_: Agent, Agent profile, Agent template, Agent preset, Preset
_Defined in_: `lib/crates/agent/src/domain/custom_agent.rs`

**Custom agent code**:
The code that names a custom agent. It is the custom agent's only identity:
nothing else names it.
_Avoid_: Code, Id, Identifier, Name
_Defined in_: `lib/crates/agent/src/domain/custom_agent.rs`

**Custom agent preamble**:
The instructions a **Custom agent** carries — the prompt an agent is started
from. Applied to a conversation, it is that conversation's instructions, and so
part of its **Preamble**.
_Avoid_: System prompt, System message, Instructions
_Defined in_: `lib/crates/agent/src/domain/custom_agent.rs`

**Conversation**:
A named, owned tree of turns. One entry in a sidebar. It is named by the
first thing said in it.
_Avoid_: Chat, Thread, Session
_Defined in_: `lib/crates/agent/src/domain/conversation.rs`

**Conversation title**:
The name a conversation carries: the first thing said in it, shortened. It is
what the conversation list shows, and it is not a name the user chooses.
_Avoid_: Preview — a preview is the last thing said in a conversation, not
its name
_Defined in_: `lib/crates/agent/src/domain/conversation.rs`

**Turn**:
One node in a conversation's tree: the system prompt, one user input, or
one complete agent reply. A turn holds an ordered list of **Part**s. An
agent reply that has started and not yet finished is an **In-flight
turn** — it is not yet a node of the tree.
_Avoid_: Message — a turn is not one message; a single agent turn can hold
several
_Defined in_: `lib/crates/agent/src/domain/turn.rs`

**In-flight turn**:
An agent reply that has started and has not yet finished. It belongs to
the desktop rather than to the view showing it: the model keeps working
while the user looks away, and the reply is in the transcript when it
ends.
_Avoid_: Session — a session is what the user signs in to; Live turn —
the word "live" is not ours
_Defined in_: `apps/desktop/aegis-desktop/src-tauri/src/agent/running.rs`

**Running turn**:
The set of in-flight turns the desktop is holding. Each is named by the
id of the message that began it.
_Avoid_: Registry of turns — a registry is how the turns are held, not
what they are
_Defined in_: `apps/desktop/aegis-desktop/src-tauri/src/agent/running.rs`

**Accumulated reply**:
What a running turn has produced so far: the text, the reasoning, and
the tool calls and their results, in the order the model produced them.
It is a preview of the reply; the reply that is recorded is the model's
own account of what it said.
_Avoid_: Snapshot — a snapshot is what the whole of a thing looks like
at one moment, and this grows
_Defined in_: `apps/desktop/aegis-desktop/src-tauri/src/agent/running.rs`

**Part**:
An ordered component of a turn — reasoning, text, a tool call, a tool
result, or an error. A turn is read as a whole set of parts.
_Avoid_: Message, Chunk
_Defined in_: `lib/crates/agent/src/domain/turn.rs`

**Transcript**:
The record of what a turn said: its **Part**s, in the order they were
produced. The provider holds it as messages, the server holds it as
parts, and the chat surface renders it. A user-facing surface may call
a turn a *message* and a conversation a *thread*; neither word is ours.
_Avoid_: Message, Thread
_Defined in_: `lib/crates/agent/src/domain/turn.rs`

**Composer**:
The chat surface's input area: where the user writes the message they
send, and sends it from.
_Avoid_: Input box, Text field, Prompt box
_Defined in_: `apps/desktop/aegis-desktop/src/features/agent/`

**Branch**:
A root-to-leaf path through a conversation's turn tree.
_Avoid_: Path
_Defined in_: `lib/crates/agent/src/domain/tree.rs`

**Active branch**:
The branch a conversation points at. New messages continue from it, and it
is the branch the agent is shown.
_Avoid_: Current thread, Selected branch
_Defined in_: `lib/crates/agent/src/domain/conversation.rs`

**Fork**:
Adding a *sibling* turn to an existing user turn, creating a second branch
that shares everything above it. The forked turn and its reply leave the
branch.
_Avoid_: Branch, Edit, Regenerate, Retry
_Defined in_: `lib/crates/agent/src/domain/repository.rs`

**System turn**:
A conversation's root turn. It holds the system prompt as its single text
part and is never replayed as a message.
_Avoid_: System message, Preamble — the preamble is the prompt *as sent to
the provider*, which is not the same thing as the turn
_Defined in_: `lib/crates/agent/src/domain/repository.rs`

**Preamble**:
The prompt as sent to the provider: the conversation's instructions, which a
**Custom agent preamble** may supply, and — when a **Summary** stands in for a
prefix of the branch — the summary riding with them. It is one system message,
or two when a summary rides with it.
_Avoid_: System message, System prompt
_Defined in_: `apps/desktop/aegis-desktop/src-tauri/src/agent/`

**Summary**:
The agent's account of the turns below a point on a branch, given to it in
place of those turns. Derived from those turns; not one of them. It is not the
**Mission summary**, which is the agent's account of what it did rather than
of what it was given.
_Avoid_: Compaction, Condensation, Digest
_Defined in_: `lib/crates/agent/src/domain/summary.rs`

**Tool**:
A named capability the agent may invoke during a turn — a read of the
workspace, or a change to it. The model's call and the tool's result are
**Part**s of the turn. Its name and the description the model reads are held
by a **Registered tool**; its body is held only by the client app that runs
it. The client app keeps its own copy of the description until it reads the
register.
_Avoid_: Command, Function, Action
_Defined in_: `apps/desktop/aegis-desktop/src-tauri/src/agent/`

**Tool repository**:
The **Client app**'s own map of the tools it implements, keyed by the code
the model calls a tool by. A **Custom agent**'s tool list selects from it: a
name the repository holds is a tool the agent may call, and a name it does
not hold is ignored.
_Avoid_: Tool catalogue — it is a map, not a list; Registered tool — that is
the server's record of a tool's description
_Defined in_: `apps/desktop/aegis-desktop/src-tauri/src/agent/tools.rs`

**Registered tool**:
A record of a tool one **client app** registered: the code that names it,
the description the model reads, and the client app that owns it. It is a
record of a capability, not the capability — the tool's body lives in the
client app. The registered tools are shared by the whole application: they
belong to no user, and writing one requires the admin or root role.
_Avoid_: Tool, Tool definition, Tool spec
_Defined in_: `lib/crates/agent/src/domain/registered_tool.rs`

**Client app**:
An application that offers tools to the agent. It registers the tools it
offers, and a **registered tool** names the client app that owns it. The
field that names one is `client`, but the concept is a client app: *client*
on its own is ambiguous here, because the desktop is also a client of this
server.
_Avoid_: Provider, Tool provider — an LLM service is also called a provider
_Defined in_: `lib/crates/agent/src/domain/registered_tool.rs`

**Agent's view**:
The history actually sent to the model. It may be shorter than the
conversation — a **Summary** stands in for the turns it covers, and
which summary stands in for which prefix of the branch is the desktop's
decision. The transcript and the agent's view can disagree.
_Avoid_: Context — the conversation is not the context; the context is the
agent's view
_Defined in_: `apps/desktop/aegis-desktop/src-tauri/src/agent/`

**Model history**:
The agent's view expressed as the provider's message list: the preamble
first, then one message per user turn, then the parts of each agent turn
folded into assistant and tool-result messages. The **Preamble** carries
the **Summary** when one stands in for a prefix of the branch. The
desktop assembles it from the conversation the server holds.
_Avoid_: Payload, Request
_Defined in_: `apps/desktop/aegis-desktop/src-tauri/src/agent/`

**Credential**:
One LLM service's name, endpoint, API key and model — the unit the
application stores so that it can call a model. The credential is shared by
the whole application, not owned by a user.
_Avoid_: Endpoint — an endpoint is only the base URL; Model — a model is only
the id
_Defined in_: `lib/crates/agent/src/domain/credential.rs`

**Context window**:
How many tokens a model holds at once. It belongs to the **credential**,
because the credential is what names the model. A credential without one has
not had it measured; the application then assumes a conservative window
rather than none.
_Avoid_: Token limit, Max tokens
_Defined in_: `lib/crates/agent/src/domain/credential.rs`

**Active credential**:
The single credential the application uses. At most one is active at a
time; the application may have none.
_Avoid_: Default credential, Current credential
_Defined in_: `lib/crates/agent/src/domain/credential.rs`

**Conversation owner**:
The user a conversation belongs to, identified by the user's code. A
conversation belonging to someone else is *not found* — the server does not
confirm that it exists.
_Avoid_: Author, Created by
_Defined in_: `lib/crates/agent/src/domain/conversation.rs`

## Identity and authority

**User**:
A person who can sign in to the application.
_Avoid_: Account, Member, Person
_Defined in_: `lib/crates/user/src/domain/user.rs`

**Account role**:
A user's standing in the application: root, admin, or general. It is not a
**mission role**, not a project **leader**, and not a **variable role**.
_Avoid_: Role, User role, Permission
_Defined in_: `lib/crates/user/src/domain/role.rs`

**User credential**:
A user's password-based sign-in row: the code, the password hash, and the
**token version** that invalidates the user's tokens.
_Avoid_: Password, Login, Account
_Defined in_: `lib/crates/auth/src/domain/credentials.rs`

**Directory domain**:
The enterprise directory a user belongs to and may sign in with. It has
nothing to do with an **SDTM model domain** or a **domain annotation**.
_Avoid_: Domain, SDTM domain, Domain annotation
_Defined in_: `lib/crates/auth/src/domain/domain_identity.rs`

**Domain identity**:
The **directory domain**, hostname, and SID that identify a user to the
application — the sign-in that does not use a password.
_Avoid_: Identity, Machine identity, Windows identity
_Defined in_: `lib/crates/auth/src/domain/domain_identity.rs`

**Token version**:
A counter on a **user credential**. Bumping it invalidates every token
already issued for that user.
_Avoid_: Token generation, Session version
_Defined in_: `lib/crates/auth/src/domain/credentials.rs`

**Actor**:
The authenticated caller a port acts on behalf of: their user code, and —
where the policy needs it — their **account role**. A caller may never name
themselves; the transport derives the actor from the token.
_Avoid_: Caller, Principal, Subject
_Defined in_: `lib/crates/apis/src/agent.rs`

**Authority**:
Who may act on a thing. It is the union of a **mission role** on the mission
and being a **leader** on the project — a mission's QC may approve a
**CRF form**, a project's leaders may change its content. No type carries
it; each rule lives in the usecase that enforces it.
_Avoid_: Permission, Role, Access control
_Defined in_: `lib/crates/mission/src/usecase/`

**Involved**:
A filter predicate over **Assignee** participation — the work a person
touches, as opposed to the work assigned to them.
_Avoid_: Assigned, My work
_Defined in_: `apps/desktop/aegis-desktop/src/features/crf`

## Not domain terms

These are named in the code but carry no Aegis vocabulary. Do not give them
glossary entries.

- Transport and error types — `ApiError`, `ErrorBody`, `*ApiError`,
  `DomainError`, `UsecaseError`. They describe how a call failed, not what
  it was about. Each crate defines its own `DomainError` and
  `UsecaseError` with a different variant set.
- Wire-mirror DTOs — every `*View`, `*ViewResponse`, `*Request`,
  `*Input`, `*New`, `*Update`, `*Data` type. These are the same concepts
  as the entries above, named for the wire. The desktop's TypeScript types
  mirror the server's Rust DTOs by hand, one for one.
- Command and query DTOs — `Create*`, `Update*`, `*New`, `*Update`,
  `*ListQuery`. They carry a shape for one operation, not a concept.
- Lookup and lookup-shaped ports — `ProjectLookup`, `UserLookup`,
  `UserService`, `TokenVersionCache`. Each is a cross-crate existence
  check, repeated per crate; four crates declare their own `ProjectLookup`.
- Generic envelopes — `Page<T>`, `SearchTerms`.
- The desktop's `Identity` — the OS identity the desktop reads to pre-fill
  the sign-in form. It repeats the **domain identity** for the frontend's
  benefit and is not a concept of its own.
- UI-local state — `SdtmContext`, `SdtmTerminologyVersion`, `FlatEntry`,
  `StructureFormValue`, `IssueScope`, `CrfStatusFilter`,
  `ProjectSdtmStatusFilter`, `ListPagedOptions`. A screen's shape, not a
  thing. `SdtmTerminologyVersion` in particular is a resolution result,
  not a **terminology version**.
- The `apis` crate's value objects — `DomainCategory`, `SdtmVariableType`,
  `SdtmVariableCore`, `SdtmRole`, `SdtmVariableControlled`, and the
  description DTOs. They are copies of the entries above, held per area so
  that the areas may drift apart, and the two transport layers hold a copy
  each of their own.
- The `apis` crate itself — it declares ports and their DTOs, and
  carries no domain logic.
- The `logging-utils` and `windows-utils` crates — infrastructure. No
  domain vocabulary.
- `@aegis/ui` — a MUI, theme and i18n shell. Every type it exports is
  a UI-shell type.
- `aegis-server` and `aegis-desktop` — applications, not vocabularies.
