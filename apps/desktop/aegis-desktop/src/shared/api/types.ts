// Wire-DTO mirrors. Hand-maintained — every shape matches the Rust DTO in
// `apps/desktop/aegis-desktop/src-tauri/src/http/*` 1:1.
//
// Field naming: TypeScript interfaces use camelCase identifiers. Note that
// this is purely a TS-style rename — the actual JSON keys received from
// the aegis-server are snake_case (per the server's wire format). Future
// consumers that destructure these shapes need to know they must use the
// snake_case keys at runtime, OR a transform layer must be added.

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
