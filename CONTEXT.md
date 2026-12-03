# Aegis

Aegis is a clinical-programming workbench. A **project** is one study; the
clinical content of a study is authored inside it — the CRF forms that
capture data, the SDTM model that describes the data, and the missions
that assign the people who build it.

## SDTM

SDTM is the standard that describes how clinical trial data is
structured. Aegis holds it twice, and the two are different things.

**SDTM model**:
The global, study-independent definition of SDTM — its versions,
domains, and variables. It is the template every project copies from.
_Avoid_: SDTM version, SDTM domain (when the standard is meant)

**SDTM model version**:
One release of the SDTM model. Referenced by a project through its
SDTM-IG configuration.
_Avoid_: SDTM version

**SDTM model domain**:
One domain of the SDTM model (AE, DM, …), with its category,
descriptions, and variables.
_Avoid_: SDTM domain (when the standard is meant)

## Project SDTM

A project realises the SDTM model for its own study. The project's copy
is editable; the model it was copied from is not.

**Project SDTM version**:
One snapshot of a project's SDTM model tree. A project may have several,
and each is independent.
_Avoid_: SDTM version, SDTM model version

**Project SDTM domain**:
One domain (AE, DM, …) inside a project SDTM version — the project's own
copy of a domain from the SDTM model.
_Avoid_: SDTM domain (when a project's copy is meant)

**Domain category**:
The SDTM class a domain belongs to: Special Purpose, Interventions,
Events, Findings, Trial Design, Relationships, or Study Reference.
_Avoid_: Domain type

**Key variable**:
A variable a domain is identified by. A domain's key variables must
already exist as variables of that domain.
_Avoid_: Primary variable, Identifier

## Work

**Mission**:
A unit of assignment within a project, scoped to one kind of work and
one piece of that work — a CRF form, or a project SDTM domain. It is
what carries the people doing the work.
_Avoid_: Task, Assignment

**Assignee**:
A person on a mission, in one role: Dev or QC.
_Avoid_: Member, Participant

**Project leader**:
A project member who leads it. Leaders may change a project's content;
other members may not.
_Avoid_: Owner, Manager
