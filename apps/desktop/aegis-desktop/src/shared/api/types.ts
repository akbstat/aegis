// Wire-DTO mirrors. Hand-maintained — every shape matches the Rust DTO in
// `apps/desktop/aegis-desktop/src-tauri/src/http/*` 1:1.
//
// Field naming: TypeScript interfaces use camelCase identifiers. Note that
// this is purely a TS-style rename — the actual JSON keys received from
// the aegis-server are snake_case (per the server's wire format). Future
// consumers that destructure these shapes need to know they must use the
// snake_case keys at runtime, OR a transform layer must be added.

import type { Channel } from "@tauri-apps/api/core";

export type Role = "root" | "admin" | "general";

export interface ErrorBody {
  code: string;
  message: string;
}

// Mirrors `http::dto::ApiError`. The Rust enum uses struct variants
// (serde tagged enums forbid newtype variants) tagged with `kind =
// "camelCase"`, so multi-word variants serialize as `refreshFailed` etc.
export type ApiError =
  | { kind: "network"; message: string }
  | { kind: "http"; status: number; code: string; message: string }
  | { kind: "refreshFailed" }
  | { kind: "notImplemented"; detail: string }
  | { kind: "store"; message: string }
  | { kind: "parse"; message: string }
  | { kind: "update"; message: string };

// Mirrors `updater::status::UpdateStatus`. The Rust enum is tagged with
// `kind = "camelCase"`, so the wire form is
// `{ kind: "ready", version: "...", ... }`.
export type UpdateStatus =
  | { kind: "idle" }
  | { kind: "checking" }
  | {
      kind: "downloading";
      version: string;
      downloaded: number;
      total: number | null;
    }
  | { kind: "ready"; version: string; notes: string | null; date: string | null }
  | { kind: "installing"; version: string }
  | { kind: "failed"; message: string };

// Mirrors `updater::status::UpdateStatusDto`.
export interface UpdateStatusDto {
  status: UpdateStatus;
  currentVersion: string;
  lastCheckedAt: string | null;
  // The message of the most recent failed check. It is set even when
  // the status could not become `failed` — a check that fails while an
  // update is already held leaves the status at `ready`, and this is
  // where that failure is reported.
  lastError: string | null;
}

// Mirrors `commands::webview_log::WebviewLogLevel`. The Rust enum
// uses `#[serde(rename_all = "lowercase")]`, so the wire form is
// `"warn"` / `"error"`. Other level strings are rejected at the wire
// boundary, so a stale frontend build cannot widen the surface even
// by mistake.
export type WebviewLogLevel = "warn" | "error";

// Mirrors `system::identity::Identity` in src-tauri. That struct carries
// `#[serde(rename_all = "camelCase")]`, so unlike the other response
// shapes in this file its JSON keys really are camelCase — `hostMachine`,
// not `host_machine`.
export interface Identity {
  domain: string;
  hostMachine: string;
  sid: string;
  userid: string;
}

// Auth
export interface RegisterUserInput {
  userCode: string;
  userName: string;
  domainName: string;
  hostname: string;
  sid: string;
  password: string;
}
export interface RegisterUserResponse {
  userCode: string;
  userName: string;
  role: Role;
  active: boolean;
  domainName: string;
  hostname: string;
  sid: string;
}
export interface UserCredentialView {
  userCode: string;
  passwordHash: string;
  tokenVersion: number;
}
export interface UpdateUserCredentialInput {
  userCode: string;
  password?: string;
}

// User
export interface UserView {
  id: number;
  code: string;
  name: string;
  role: Role;
  active: boolean;
  createdAt: string;
  updatedAt: string;
}
export interface CreateUserInput {
  code: string;
  name: string;
  role: Role;
}
export interface UpdateUserBody {
  code?: string;
  name?: string;
  role?: Role;
  active?: boolean;
}

// Product
// (Product DTOs were removed from the server alongside the retired
//  Product aggregate; the desktop wire mirrors were dropped with it.)

// Project
export interface UserSummary {
  code: string;
  name: string;
}
export interface ProjectMembers {
  leaders?: string[];
  workers?: string[];
}
export interface ProjectMembersView {
  leaders: UserSummary[];
  workers: UserSummary[];
}
export interface Tag {
  key: string;
  value: string;
}
/** Wire code is one of two well-known strings; mirrors
 *  `src-tauri/src/http/project.rs::ProjectLanguage`. */
export type ProjectLanguage = "en" | "zh-CN";

/** Wire-shaped pointer to a project's SDTM-IG version selection.
 *  `versionId` / `versionName` are camelCase to mirror the server's
 *  `#[serde(rename_all = "camelCase")]` on
 *  `apps/server/aegis-server/src/transport/http/dto.rs::ModelVersionRequest`. */
export interface ProjectConfigurationSdtmig {
  versionId: number;
  versionName: string;
}

/** Wire-shaped pointer to a project's SDTM controlled-terminology
 *  version selection. `versionId` / `versionName` are camelCase to
 *  mirror the server's `#[serde(rename_all = "camelCase")]` on
 *  `apps/server/aegis-server/src/transport/http/dto.rs::TerminologyVersionRequest`.
 *  Distinct from `ProjectConfigurationSdtmig` — the SDTM-IG version
 *  targets the implementation guide; this targets the controlled
 *  terminology release. */
export interface ProjectConfigurationTerminology {
  versionId: number;
  versionName: string;
}

/** Project configuration payload: optional locale, the tag list, and
 *  optional SDTM-IG / SDTM controlled-terminology version pointers.
 *  Server treats `Some(config)` on update as whole-replace. */
export interface ProjectConfiguration {
  language: ProjectLanguage | null;
  tags: Tag[];
  sdtmig?: ProjectConfigurationSdtmig | null;
  sdtmTerminology?: ProjectConfigurationTerminology | null;
}
export interface ProjectView {
  id: number;
  code: string;
  description: string;
  members: ProjectMembersView;
  unblindMembers: ProjectMembersView;
  configurations: ProjectConfiguration;
  active: boolean;
  createdAt: string;
  updatedAt: string;
}
export interface CreateProjectInput {
  code: string;
  description: string;
  members?: ProjectMembers;
  unblindMembers?: ProjectMembers;
  configurations?: ProjectConfiguration;
}
export interface UpdateProjectBody {
  code?: string;
  description?: string;
  active?: boolean;
  members?: ProjectMembers;
  unblindMembers?: ProjectMembers;
  configurations?: ProjectConfiguration;
}

/** A named working branch of a project. Mirrors
 *  `src-tauri/src/http/project.rs::ProjectBranchViewResponse`.
 *
 *  There is deliberately no `active` field: the server dropped the flag
 *  from the branch row, and which branch the desktop is working on is
 *  local state, not something the server knows. */
export interface ProjectBranchView {
  id: number;
  projectId: number;
  branch: string;
  createdAt: string;
  updatedAt: string;
}

/** Body for `api.createProjectBranch(code, body)`. */
export interface CreateProjectBranchInput {
  branch: string;
}

/** Body for `api.updateProjectBranch(code, id, body)`. An absent
 *  `branch` leaves the name alone. */
export interface UpdateProjectBranchInput {
  branch?: string;
}

// Terminology

export type TerminologyKind = "sdtm" | "adam";

export interface TerminologyVersionView {
  id: number;
  kind: TerminologyKind;
  name: string;
  createdAt: string;
  updatedAt: string;
}

export interface TerminologyVersionListResponse {
  versions: TerminologyVersionView[];
}

export interface CreateTerminologyVersionInput {
  kind: TerminologyKind;
  name: string;
}

export interface UpdateTerminologyVersionInput {
  kind?: TerminologyKind;
  name?: string;
}

export interface CodeListView {
  id: number;
  versionId: number;
  code: string;
  extensible: boolean;
  name: string;
  submissionValue: string;
  synonym: string;
  definition: string;
  nciPreferredTerm: string;
  createdAt: string;
  updatedAt: string;
}

export interface CodeListListResponse {
  codelists: CodeListView[];
}

export interface PagedCodeListListResponse {
  items: CodeListView[];
  nextOffset?: number;
}

export interface CodeListListQuery {
  fragment?: string;
  offset?: number;
  limit?: number;
}

export interface CreateCodeListInput {
  versionId: number;
  code: string;
  extensible: boolean;
  name: string;
  submissionValue: string;
  synonym: string;
  definition: string;
  nciPreferredTerm: string;
}

export interface UpdateCodeListInput {
  code?: string;
  extensible?: boolean;
  name?: string;
  submissionValue?: string;
  synonym?: string;
  definition?: string;
  nciPreferredTerm?: string;
}

export interface CodeItemView {
  id: number;
  codelistId: number;
  versionId: number;
  code: string;
  submissionValue: string;
  synonym: string;
  definition: string;
  nciPreferredTerm: string;
  createdAt: string;
  updatedAt: string;
}

export interface CodeItemListResponse {
  items: CodeItemView[];
}

export interface PagedCodeItemListResponse {
  items: CodeItemView[];
  nextOffset?: number;
}

export interface CodeItemListQuery {
  fragment?: string;
  offset?: number;
  limit?: number;
}

export interface CreateCodeItemInput {
  codelistId: number;
  versionId: number;
  code: string;
  submissionValue: string;
  synonym: string;
  definition: string;
  nciPreferredTerm: string;
}

export interface UpdateCodeItemInput {
  code?: string;
  submissionValue?: string;
  synonym?: string;
  definition?: string;
  nciPreferredTerm?: string;
}

export interface BatchCodeItemEntry {
  code: string;
  submissionValue: string;
  synonym: string;
  definition: string;
  nciPreferredTerm: string;
}

export interface BatchCreateCodeItemsInput {
  codelistId: number;
  versionId: number;
  items: BatchCodeItemEntry[];
}

export interface BatchCreateCodeItemsResponse {
  count: number;
  codelistId: number;
  versionId: number;
}

// Domain model

export type DomainCategory =
  | "Special Purpose"
  | "Interventions"
  | "Events"
  | "Findings"
  | "Trial Design"
  | "Relationships"
  | "Study Reference";

export interface SdtmDomainDescriptionDetail {
  description: string;
  structure: string;
}

export interface SdtmDomainDescription {
  lang: string;
  details: SdtmDomainDescriptionDetail;
}

export interface SdtmDomainView {
  id: number;
  versionId: number;
  name: string;
  category: DomainCategory;
  descriptions: SdtmDomainDescription[];
  createdAt: string;
  updatedAt: string;
}

export interface SdtmVersionView {
  id: number;
  name: string;
  createdAt: string;
  updatedAt: string;
}

export interface SdtmDomainListResponse {
  domains: SdtmDomainView[];
}

export interface SdtmVersionListResponse {
  versions: SdtmVersionView[];
}

// Project SDTM
//
// The per-project copy of the SDTM model tree, served by
// `/api/sdtm-project/*`. Distinct from the *domain model* types above,
// which describe the global SDTM standard every project copies from:
// a "project SDTM version" is one snapshot of one project's tree, and a
// "project SDTM domain" is one domain (AE, DM, …) inside that
// snapshot.
//
// The domain carries no assignee — assignees live on the `Mission`
// aggregate, keyed by `(project, kind = "sdtm", missionCode =
// domainCode)`.

export interface ProjectSdtmVersionView {
  id: number;
  projectCode: string;
  versionName: string;
  createdAt: string;
  updatedAt: string;
}

export interface ProjectSdtmVersionListResponse {
  versions: ProjectSdtmVersionView[];
}

export interface ProjectSdtmDomainDescriptionDetail {
  description: string;
  structure: string;
}

export interface ProjectSdtmDomainDescription {
  lang: string;
  details: ProjectSdtmDomainDescriptionDetail;
}

export interface ProjectSdtmDomainView {
  id: number;
  sdtmProjectVersionId: number;
  domainCode: string;
  category: DomainCategory;
  descriptions: ProjectSdtmDomainDescription[];
  keyVariables: string[];
  createdAt: string;
  updatedAt: string;
}

export interface ProjectSdtmDomainListResponse {
  domains: ProjectSdtmDomainView[];
}

/**
 * Body for creating a project SDTM domain.
 *
 * `keyVariables` is always empty on create: the server rejects a
 * non-empty list with `key_variable_not_found`, because a brand-new
 * domain has no variables yet. Key variables are attached later with
 * `PUT /api/sdtm-project/domains/{id}`.
 */
export interface CreateProjectSdtmDomainInput {
  sdtmProjectVersionId: number;
  domainCode: string;
  category: DomainCategory;
  descriptions: ProjectSdtmDomainDescription[];
  keyVariables: string[];
}

// SDTM variables

export type SdtmVariableType = "Numeric" | "Character";
export type SdtmVariableCore = "Req" | "Exp" | "Perm" | "Supp";
export type SdtmRole =
  | "Identifier"
  | "Topic"
  | "Timing"
  | "Record Qualifier"
  | "Synonym Qualifier"
  | "Variable Qualifier"
  | "Grouping Qualifier"
  | "Rule";

export interface SdtmVariableDescriptionDetail {
  label: string;
}
export interface SdtmVariableDescription {
  lang: string;
  details: SdtmVariableDescriptionDetail;
}
/** Controlled-terminology metadata attached to an SDTM variable. */
export interface SdtmVariableControlled {
  code?: string[];
  format?: string[];
}
export interface SdtmVariableView {
  id: number;
  domainId: number;
  name: string;
  variableControlled?: SdtmVariableControlled;
  variableType: SdtmVariableType;
  variableCore: SdtmVariableCore;
  variableRole?: SdtmRole;
  variableSequence: number;
  descriptions: SdtmVariableDescription[];
  createdAt: string;
  updatedAt: string;
}
export interface SdtmVariableListResponse {
  variables: SdtmVariableView[];
}
export interface CreateSdtmVariableInput {
  domainId: number;
  name: string;
  variableControlled?: SdtmVariableControlled;
  variableType: SdtmVariableType;
  variableCore: SdtmVariableCore;
  variableRole?: SdtmRole;
  variableSequence: number;
  descriptions: SdtmVariableDescription[];
}
// Three-state semantics: absent = no change, null = clear, value = replace.
export interface UpdateSdtmVariableInput {
  name?: string;
  variableControlled?: SdtmVariableControlled | null;
  variableType?: SdtmVariableType;
  variableCore?: SdtmVariableCore;
  variableRole?: SdtmRole | null;
  variableSequence?: number;
  descriptions?: SdtmVariableDescription[];
}
export interface UpdateSdtmDomainInput {
  name?: string;
  category?: DomainCategory;
  descriptions?: SdtmDomainDescription[];
}
export interface CreateSdtmDomainInput {
  versionId: number;
  name: string;
  category: DomainCategory;
  descriptions: SdtmDomainDescription[];
}

// CRF

export interface CrfVersion {
  id: number;
  projectCode: string;
  name: string;
  createdAt: string;
  updatedAt: string;
}

export interface CrfVersionListResponse {
  versions: CrfVersion[];
}

export interface CrfForm {
  id: number;
  versionId: number;
  code: string;
  name: string;
  order: number;
  notSubmitted: boolean;
  approved: boolean;
  /**
   * Whether the form is reference material. Mirrors the server's
   * `CrfFormViewResponse.reference` — every form view carries it, so
   * a CRF reference form is recognisable wherever a form is shown.
   */
  reference: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface CrfFormListResponse {
  forms: CrfForm[];
}

export interface CrfOptionListResponse {
  options: CrfOption[];
}

export interface CrfUnitListResponse {
  units: CrfUnit[];
}

export interface AnnotationListResponse {
  annotations: Annotation[];
}

export interface DomainAnnotationListResponse {
  domainAnnotations: DomainAnnotation[];
}

export interface CreateCrfFormInput {
  code: string;
  name: string;
  order: number;
  notSubmitted: boolean;
  approved: boolean;
}

export interface UpdateCrfFormInput {
  code?: string;
  name?: string;
  order?: number;
  notSubmitted?: boolean;
}

export interface UpdateCrfItemInput {
  code?: string;
  name?: string;
  order?: number;
  notSubmitted?: boolean;
}

export interface UpdateCrfOptionInput {
  value?: string;
  notSubmitted?: boolean;
}

export interface UpdateCrfUnitInput {
  value?: string;
  notSubmitted?: boolean;
}

// ---- CRF detail / items / options / units ----

export type CrfItemKind =
  | "text"
  | "selection"
  | "checkbox"
  | "datetime"
  | "label";

export interface CrfItem {
  id: number;
  formId: number;
  code: string;
  name: string;
  kind: CrfItemKind;
  order: number;
  notSubmitted: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface CrfOption {
  id: number;
  itemId: number;
  value: string;
  notSubmitted: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface CrfUnit {
  id: number;
  itemId: number;
  value: string;
  notSubmitted: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface DomainAnnotation {
  id: number;
  formId: number;
  name: string;
  description: string;
  createdAt: string;
  updatedAt: string;
}

export type AnnotationOwner =
  | { kind: "form"; id: number }
  | { kind: "item"; id: number }
  | { kind: "option"; id: number }
  | { kind: "unit"; id: number };

export interface Annotation {
  id: number;
  domainAnnotationId: number;
  content: string;
  assign: boolean;
  owner: AnnotationOwner;
  createdAt: string;
  updatedAt: string;
}

export interface CrfOptionDetail {
  option: CrfOption;
  annotations: Annotation[];
}

export interface CrfUnitDetail {
  unit: CrfUnit;
  annotations: Annotation[];
}

export interface CrfItemDetail {
  item: CrfItem;
  options: CrfOptionDetail[];
  units: CrfUnitDetail[];
  annotations: Annotation[];
}

export interface CrfFormDetail {
  form: CrfForm;
  formAnnotations: Annotation[];
  items: CrfItemDetail[];
  domainAnnotations: DomainAnnotation[];
}

export interface CreateDomainAnnotationInput {
  name: string;
  description: string;
}

export interface UpdateDomainAnnotationInput {
  name?: string;
  description?: string;
}

export interface CreateAnnotationInput {
  domainAnnotationId: number;
  content: string;
  assign: boolean;
  owner: AnnotationOwner;
}

export interface UpdateAnnotationInput {
  content?: string;
  assign?: boolean;
}

/** Wire-side EDC source type for an ALS import. */
export type CrfEdcType = "rave" | "ecollectV6" | "ecollectLegacy";

/** Body for `api.importAls(name, projectCode, filepath, edcType)`. */
export interface ImportAlsInput {
  name: string;
  projectCode: string;
  filepath: string;
  edcType: CrfEdcType;
}

// Mission

export type MissionKind = "crf" | "sdtm" | "adam" | "tfl";
export type MissionRole = "dev" | "qc";

export interface AssigneeDataArg {
  userCode: string;
  role: MissionRole;
}

export interface AssigneeViewResponse {
  id: number;
  userCode: string;
  role: MissionRole;
  createdAt: string;
  updatedAt: string;
}

export interface MissionViewResponse {
  id: number;
  projectCode: string;
  missionKind: MissionKind;
  missionCode: string;
  assignees: AssigneeViewResponse[];
  createdAt: string;
  updatedAt: string;
}

export interface CreateMissionInput {
  projectCode: string;
  missionKind: MissionKind;
  missionCode: string;
  assignees: AssigneeDataArg[];
}

// Mission agent note

/**
 * A note an agent left on a mission, without its content.
 *
 * The note names the conversation the agent worked in, so a mission's
 * conversation is found by asking once rather than once per note.
 *
 * Mirrors `http::mission::AgentNoteSummaryViewResponse`.
 */
export interface AgentNoteSummaryViewResponse {
  id: number;
  missionId: number;
  conversationId: string;
  createdAt: string;
  updatedAt: string;
}

/**
 * A note an agent left on a mission, with its content.
 *
 * Mirrors `http::mission::AgentNoteViewResponse`.
 */
export interface AgentNoteViewResponse {
  id: number;
  missionId: number;
  conversationId: string;
  content: string;
  createdAt: string;
  updatedAt: string;
}

/**
 * The body of a new agent note.
 *
 * Mirrors `http::mission::CreateAgentNoteRequest`.
 */
export interface CreateAgentNoteInput {
  conversationId: string;
  content: string;
}

// Agent mission

/**
 * How a mission's work stands.
 *
 * The state is read by the desktop: it knows what the controller is
 * working on, and it reads the wording of the notes the missions carry.
 *
 * Mirrors `agent::mission::AgentMissionState`.
 */
export type AgentMissionState =
  | "notStarted"
  | "queued"
  | "running"
  | "done"
  | "failed";

/**
 * One mission in the agent mission list.
 *
 * Mirrors `agent::mission::AgentMissionView`.
 */
export interface AgentMissionView {
  id: number;
  missionCode: string;
  state: AgentMissionState;
  /** The conversation the agent worked in, when the mission has one. */
  conversationId?: string | null;
  /** Why the mission could not be worked on, when it could not be run. */
  failure?: string | null;
  /** The agent's own account of what it did, when the mission has one. */
  note?: string | null;
}

// Agent mission (the agent crate's resource)

/**
 * The kind of work an agent mission covers.
 *
 * The kinds are finer than the mission crate's kinds: writing a
 * specification and writing the programs that follow it are different
 * work, and the agent is set to one of them at a time. There is no plain
 * "sdtm" and no plain "adam".
 *
 * Mirrors `http::agent::agent_mission::AgentMissionKind`.
 */
export type AgentMissionKind =
  | "crf"
  | "sdtm_spec"
  | "sdtm_programming"
  | "adam_spec"
  | "adam_programming"
  | "tfl";

/**
 * One agent mission, as the server holds it.
 *
 * Mirrors `http::agent::agent_mission::AgentMissionViewResponse`.
 */
export interface AgentMissionViewResponse {
  id: string;
  projectCode: string;
  missionKind: AgentMissionKind;
  missionCode: string;
  /**
   * The agent's own account of what it did on the work. Absent while the
   * work is still to be done.
   */
  missionSummary: string | null;
  createdAt: string;
  updatedAt: string;
}

/**
 * One attempt at an agent mission.
 *
 * Mirrors `http::agent::agent_mission::AgentMissionAttemptViewResponse`.
 */
export interface AgentMissionAttemptViewResponse {
  id: string;
  /** The work being attempted. */
  agentMissionId: string;
  /**
   * Who owns the attempt: a user's code, or the reserved `system` word for
   * the work the application does on its own.
   */
  owner: string;
  /** The custom agent the work ran under. */
  customAgentCode: string;
  /** The conversation the work happened in. */
  conversationId: string;
  createdAt: string;
  updatedAt: string;
}

/**
 * The fields a create may set.
 *
 * Mirrors `http::agent::agent_mission::CreateAgentMissionRequest`.
 */
export interface CreateAgentMissionInput {
  projectCode: string;
  /**
   * The kind is a plain string at the wire, as the server takes it: a
   * malformed value is the server's validation failure.
   */
  missionKind: string;
  missionCode: string;
}

/**
 * The body of a batch create.
 *
 * Mirrors `http::agent::agent_mission::BatchCreateAgentMissionsRequest`.
 */
export interface BatchCreateAgentMissionsInput {
  projectCode: string;
  missionKind: string;
  missionCodes: string[];
}

/**
 * The body of a new attempt.
 *
 * Mirrors `http::agent::agent_mission::CreateAgentMissionAttemptRequest`.
 */
export interface CreateAgentMissionAttemptInput {
  owner: string;
  customAgentCode: string;
  conversationId: string;
}

/**
 * The body of a summary write.
 *
 * Mirrors `http::agent::agent_mission::UpdateAgentMissionSummaryRequest`.
 */
export interface UpdateAgentMissionSummaryInput {
  missionSummary: string;
}

// Mission issue

export type IssueState = "opened" | "closed";

export interface IssueCommentViewResponse {
  user: string;
  content: string;
  createdAt: string;
}

export interface IssueViewResponse {
  id: number;
  missionId: number;
  targetItem?: string;
  issuer: string;
  description: string;
  state: IssueState;
  comments: IssueCommentViewResponse[];
  createdAt: string;
  updatedAt: string;
}

export interface IssueListResponse {
  issues: IssueViewResponse[];
}

export interface IssueListQuery {
  state?: IssueState;
}

export interface CreateIssueInput {
  targetItem?: string;
  description: string;
}

export interface UpdateIssueDescriptionInput {
  description: string;
}

export interface AppendCommentInput {
  content: string;
}

// ---- structures ------------------------------------------------------
//
// Wire types for the directory-structure namespace. They mirror the
// Rust DTOs in `src-tauri/src/http/structures.rs` field for field.

export type StructureLevel = "template" | "project";

export interface MigrationView {
  directory: string;
  filter: string[];
}

export interface StructureNodeView {
  nodeId: string;
  description: string;
  /** The node's own name — one folder or file name, never a path. */
  entryName: string;
  directory: boolean;
  parent: string | null;
  reference: string | null;
  migration: MigrationView | null;
  children: StructureNodeView[];
}

export interface StructureView {
  id: number;
  name: string;
  /** The absolute path the structure's tree is rooted at. */
  rootpath: string;
  level: StructureLevel;
  projectCode: string | null;
  templateId: number | null;
  nodes: StructureNodeView[];
}

export interface StructureSummaryView {
  id: number;
  name: string;
  /** The absolute path the structure's tree is rooted at. */
  rootpath: string;
  level: StructureLevel;
  projectCode: string | null;
  templateId: number | null;
}

export interface CreateStructureInput {
  name: string;
  /** The absolute path the new structure is rooted at. */
  rootpath: string;
  level: StructureLevel;
  projectCode: string | null;
  templateId: number | null;
}

export interface UpdateStructureInput {
  name: string;
  /**
   * The new root path. `null` (or absent) leaves the stored one
   * unchanged.
   */
  rootpath?: string | null;
}

export interface StructureNodeInput {
  /** The node's own name — one folder or file name, never a path. */
  entryName: string;
  description: string;
  directory: boolean;
  parent: string | null;
  reference: string | null;
  migration: MigrationView | null;
}

// ---- initialize project folder --------------------------------------
//
// Wire types for the initialize-project-folder command. They mirror
// the Rust DTOs in `src-tauri/src/scaffold/report.rs` field for field.
// The report has no server counterpart — the desktop answers it
// itself about what happened on disk.

/** Why a node was not created. */
export type SkipReason =
  | "alreadyExists"
  | "unresolvedField"
  | "malformedTemplate"
  | "invalidName"
  | "noReference"
  | "referenceFailed"
  | "migrationFailed";

export interface SkippedItem {
  /**
   * The path the node would have had. For a node whose name could
   * not be resolved this joins the raw, unresolved `entryName` — it
   * is not a real directory.
   */
  path: string;
  reason: SkipReason;
  /** The missing field name, the raw template text, or the I/O error. */
  detail: string | null;
}

export interface InitReport {
  /** The base the tree was written under. */
  root: string;
  /** The paths that were created. */
  created: string[];
  /** The nodes that were not created, with the reason. */
  skipped: SkippedItem[];
}

// ---- agent credentials ------------------------------------------------
//
// Wire types for the agent namespace. They mirror the Rust DTOs in
// `src-tauri/src/http/agent/credential.rs` field for field.

/**
 * One LLM service's name, endpoint, API key and model, shared by the
 * whole application. `apiKey` is `null` on the list response only — the
 * server does not disclose the key there.
 */
export interface CredentialView {
  id: string;
  name: string;
  baseUrl: string;
  apiKey: string | null;
  modelId: string;
  contextWindow: number | null;
  isActive: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface CreateCredentialInput {
  name: string;
  baseUrl: string;
  apiKey: string;
  modelId: string;
  contextWindow: number | null;
}

// Three-state semantics for `contextWindow`: absent = no change,
// null = clear, value = replace.
export interface UpdateCredentialBody {
  name?: string;
  baseUrl?: string;
  apiKey?: string;
  modelId?: string;
  contextWindow?: number | null;
}

// ---- agent custom agents ----------------------------------------------
//
// Wire types for the custom agent registry. They mirror the Rust DTOs
// in `src-tauri/src/http/agent/custom_agent.rs` field for field.

/**
 * One custom agent: a named, reusable configuration of the agent — what
 * it is for, the instructions it carries, and the names of the tools it
 * may call.
 */
export interface CustomAgentView {
  /** The code that names the custom agent. */
  code: string;
  description: string;
  /** The instructions the custom agent carries. */
  preamble: string;
  /**
   * The names of the tools it may call. Names, and nothing more: the
   * server checks none of them against the register, so a name the
   * register does not hold is legal here.
   */
  tools: string[];
  createdAt: string;
  updatedAt: string;
}

export interface CreateCustomAgentInput {
  code: string;
  description: string;
  preamble: string;
  tools: string[];
}

/**
 * The fields a change may make. The code is not among them: it is the
 * custom agent's only identity and it does not change.
 */
export interface UpdateCustomAgentBody {
  description?: string;
  preamble?: string;
  /** Absent leaves the names alone; an empty list names no tools. */
  tools?: string[];
}

// ---- agent registered tools -------------------------------------------
//
// Wire types for the register of registered tools. They mirror the Rust
// DTOs in `src-tauri/src/http/agent/registered_tool.rs` field for field.

/** A record of a tool one client app registered. */
export interface RegisteredToolView {
  /** The code the model calls the tool by. */
  code: string;
  /** The description the model reads to decide whether to call it. */
  description: string;
  /** The client app that owns the tool. */
  client: string;
  createdAt: string;
  updatedAt: string;
}

export interface CreateRegisteredToolInput {
  code: string;
  description: string;
  client: string;
}

/**
 * The fields a change may make. The code is not among them. The client
 * app is left out of the request when it is not wanted, so that a tool
 * another client app registered is not silently re-owned.
 */
export interface UpdateRegisteredToolBody {
  description?: string;
  client?: string;
}

/**
 * One tool this build of the desktop implements: the code the model
 * calls it by, and the description the model reads.
 */
export interface LocalAgentTool {
  code: string;
  description: string;
}

// ---- agent conversation ------------------------------------------------
//
// Wire types for the agent's conversation namespace. They mirror the
// Rust DTOs in `src-tauri/src/http/agent/conversation.rs` field for
// field.

/** Mirrors `http::agent::conversation::TurnRole`. */
export type TurnRole = "user" | "agent" | "system";

/** Mirrors `http::agent::conversation::PartKind`. */
export type PartKind =
  | "text"
  | "reasoning"
  | "tool_call"
  | "tool_result"
  | "error";

/** Mirrors `http::agent::conversation::PartViewResponse`. */
export interface PartView {
  id: string;
  ordinal: number;
  kind: PartKind;
  text: string | null;
  data: unknown;
}

/** Mirrors `http::agent::conversation::TurnViewResponse`. */
export interface TurnView {
  id: string;
  parentTurnId: string | null;
  role: TurnRole;
  createdAt: string;
  parts: PartView[];
}

/** Mirrors `http::agent::conversation::SummaryViewResponse`. */
export interface SummaryView {
  id: string;
  uptoTurnId: string;
  text: string;
  createdAt: string;
}

/** Mirrors `http::agent::conversation::ConversationViewResponse`. */
export interface ConversationView {
  id: string;
  ownerCode: string;
  title: string;
  currentLeafTurnId: string | null;
  createdAt: string;
  updatedAt: string;
  /** Every turn in the conversation, not only the active branch. */
  turns: TurnView[];
  /** The turns of the active branch, ordered root to leaf. */
  activePath: string[];
  /** Only the summaries valid for the active branch. */
  summaries: SummaryView[];
}

/**
 * Mirrors `http::agent::conversation::ConversationSummaryViewResponse`.
 *
 * A conversation as the list shows it: its **title** — the first thing
 * said in it — and the preview of its most recent turn. The list shows
 * the title; the preview is not read.
 */
export interface ConversationSummary {
  id: string;
  title: string;
  preview: string | null;
  currentLeafTurnId: string | null;
  createdAt: string;
  updatedAt: string;
}

// ---- the agent's turn --------------------------------------------------

/**
 * The events the desktop's Rust side streams over the Tauri channel
 * while a turn runs.
 *
 * The Rust type is a tagged enum (`#[serde(tag = "type", rename_all =
 * "camelCase", rename_all_fields = "camelCase")]`), so the wire carries
 * the member's name alongside its payload, and the payload's fields are
 * camelCase too. Every turn begins with `started`, and it is always the
 * first event: it carries the two ids the frontend cannot know before
 * the turn runs — the conversation's, which the desktop may have created
 * for this turn, and the reply's turn id.
 */
export type AgentChatEvent =
  | { type: "started"; conversationId: string; turnId: string }
  | { type: "textDelta"; text: string }
  | { type: "reasoningDelta"; text: string }
  | {
      type: "toolCallStarted";
      callId: string;
      name: string;
      /**
       * The arguments the model passed, as it passed them.
       *
       * The user reads these: a call whose arguments are hidden is a
       * call they cannot trust.
       */
      arguments: unknown;
    }
  | { type: "toolCallFinished"; callId: string; name: string; output: string }
  | { type: "completed"; turnId: string }
  /**
   * The turn was stopped.
   *
   * A stop is not a failure: the user asked for it, so the reply is
   * marked cancelled rather than errored, and the answer that had
   * arrived stays in the transcript.
   */
  | { type: "cancelled"; turnId: string }
  | { type: "failed"; message: string };

/** What the `agent_send_message` command resolves with. */
export interface AgentChatResult {
  conversationId: string;
  turnId: string;
}

/**
 * One part of a reply that is still arriving.
 *
 * Mirrors `http::agent::conversation::PartDataRequest`: the parts are
 * the ones the server stores, so that a reply that is picked up is the
 * same shape as one that has already been recorded.
 */
export interface PartData {
  kind: PartKind;
  text: string | null;
  data: unknown;
}

/**
 * How a turn stands.
 *
 * Mirrors `agent::running::TurnStatus`.
 */
export type TurnStatus = "streaming" | "completed" | "cancelled" | "failed";

/**
 * A turn that is running, and what it has said so far.
 *
 * Mirrors `agent::running::RunningTurnView`.
 */
export interface RunningTurnView {
  /**
   * The id the turn is named by: the id of the message that began it,
   * and the id a stop is routed by.
   */
  turnId: string;
  /**
   * The reply's own turn id — the id the reply is recorded under, and
   * the id the chat renders it under.
   */
  replyTurnId: string | null;
  /** The conversation the turn belongs to, once it is known. */
  conversationId: string | null;
  /** How the turn stands. */
  status: TurnStatus;
  /** What the model has produced so far. */
  parts: PartData[];
}

/**
 * What the desktop says about the turns that are running.
 *
 * Mirrors `agent::running::AgentSubscriptionEvent`. One subscription
 * carries the events of every turn that is running, and a subscriber is
 * handed the turns that are running as they stand when it arrives — so
 * a subscriber is never behind.
 */
export type AgentSubscriptionEvent =
  | { type: "snapshot"; turns: RunningTurnView[] }
  | ({ type: "update" } & RunningTurnView);

/** The arguments of the `agent_send_message` command. */
export interface AgentChatInput {
  /**
   * The conversation to append to. Absent means "create one" — the
   * desktop creates the conversation before it runs the turn, and its id
   * comes back in the turn's first event.
   */
  conversationId?: string;
  /**
   * The turn id: the client's own id for the message it renders, so the
   * rendered message and the persisted turn are one row.
   */
  turnId: string;
  /** The user's text. */
  text: string;
  /**
   * The channel the turn's events arrive on. The channel is created by
   * the frontend and passed in the invoke arguments — the instance
   * serialises itself, so nothing special is needed.
   */
  channel: Channel<AgentChatEvent>;
}
