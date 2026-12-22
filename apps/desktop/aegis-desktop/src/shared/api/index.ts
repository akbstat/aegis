import { Channel, invoke } from "@tauri-apps/api/core";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";

import type {
  AgentChatInput,
  AgentChatResult,
  AgentMissionAttemptViewResponse,
  AgentMissionKind,
  AgentMissionRow,
  AgentMissionViewResponse,
  AgentNoteSummaryViewResponse,
  AgentNoteViewResponse,
  AgentSubscriptionEvent,
  Annotation,
  AnnotationListResponse,
  AppendCommentInput,
  AssigneeDataArg,
  AssigneeViewResponse,
  BatchCreateAgentMissionsInput,
  CodeItemListQuery,
  CodeItemListResponse,
  CodeItemView,
  CodeListListQuery,
  CodeListView,
  ConversationSummary,
  ConversationView,
  CreateAnnotationInput,
  CreateCodeItemInput,
  CreateCodeListInput,
  CreateCredentialInput,
  CreateCustomAgentInput,
  CreateRegisteredToolInput,
  CreateIssueInput,
  CreateCrfFormInput,
  CreateDomainAnnotationInput,
  CreateAgentMissionAttemptInput,
  CreateAgentMissionInput,
  CreateAgentNoteInput,
  CreateMissionInput,
  CreateProjectBranchInput,
  CreateProjectInput,
  CreateProjectSdtmDomainInput,
  CreateSdtmDomainInput,
  CreateSdtmVariableInput,
  CreateStructureInput,
  CreateTerminologyVersionInput,
  CreateUserInput,
  CredentialView,
  CustomAgentView,
  CrfEdcType,
  CrfForm,
  CrfFormDetail,
  CrfFormListResponse,
  CrfItem,
  CrfOption,
  CrfOptionListResponse,
  CrfUnit,
  CrfUnitListResponse,
  CrfVersion,
  CrfVersionListResponse,
  DomainAnnotation,
  DomainAnnotationListResponse,
  Identity,
  InitReport,
  IssueListQuery,
  IssueState,
  LocalAgentTool,
  IssueViewResponse,
  MissionKind,
  MissionViewResponse,
  RegisteredToolView,
  PagedCodeItemListResponse,
  PagedCodeListListResponse,
  ProjectBranchView,
  ProjectSdtmDomainListResponse,
  ProjectSdtmDomainView,
  ProjectSdtmVersionListResponse,
  ProjectSdtmVersionView,
  ProjectView,
  RegisterUserInput,
  RegisterUserResponse,
  SdtmDomainListResponse,
  SdtmDomainView,
  SdtmVariableListResponse,
  SdtmVariableView,
  SdtmVersionListResponse,
  SdtmVersionView,
  StructureLevel,
  StructureNodeInput,
  StructureNodeView,
  StructureSummaryView,
  StructureView,
  TerminologyKind,
  TerminologyVersionView,
  UpdateAnnotationInput,
  UpdateCodeItemInput,
  UpdateCredentialBody,
  UpdateCustomAgentBody,
  UpdateRegisteredToolBody,
  UpdateAgentMissionSummaryInput,
  UpdateCodeListInput,
  UpdateCrfFormInput,
  UpdateCrfItemInput,
  UpdateCrfOptionInput,
  UpdateCrfUnitInput,
  UpdateDomainAnnotationInput,
  UpdateProjectBranchInput,
  UpdateProjectBody,
  UpdateSdtmDomainInput,
  UpdateSdtmVariableInput,
  UpdateStatusDto,
  UpdateStructureInput,
  UpdateTerminologyVersionInput,
  UpdateUserBody,
  UpdateUserCredentialInput,
  UserCredentialView,
  UserView,
  WebviewLogLevel,
} from "./types";

// Thin wrapper that loosens the `args` parameter type from
// `InvokeArgs` (= `Record<string, unknown>`) to `unknown` so typed input
// interfaces (CreateUserInput, etc.) flow through without per-call casts.
function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (args === undefined) {
    return invoke<T>(cmd);
  }
  return invoke<T>(cmd, args);
}

export const api = {
  // auth
  login: (code: string, password: string): Promise<void> =>
    call<void>("login", { code, password }),
  loginDomain: (): Promise<void> => call<void>("login_domain"),
  isLoggedIn: (): Promise<boolean> => call<boolean>("is_logged_in"),
  refresh: (): Promise<void> => call<void>("refresh"),
  logout: (): Promise<void> => call<void>("logout"),

  // agent
  //
  // Agent credentials: one LLM service's name, endpoint, API key and
  // model, shared by the whole application. The Rust commands take
  // their payload as a struct parameter named `body`, so the wrappers
  // nest it under that key.
  listAgentCredentials: (): Promise<CredentialView[]> =>
    call<CredentialView[]>("list_agent_credentials"),
  getAgentCredential: (credentialId: string): Promise<CredentialView> =>
    call<CredentialView>("get_agent_credential", { credentialId }),
  createAgentCredential: (
    body: CreateCredentialInput,
  ): Promise<CredentialView> =>
    call<CredentialView>("create_agent_credential", { body: { ...body } }),
  updateAgentCredential: (
    credentialId: string,
    body: UpdateCredentialBody,
  ): Promise<CredentialView> =>
    call<CredentialView>("update_agent_credential", {
      credentialId,
      body: { ...body },
    }),
  deleteAgentCredential: (credentialId: string): Promise<void> =>
    call<void>("delete_agent_credential", { credentialId }),
  activateAgentCredential: (
    credentialId: string,
  ): Promise<CredentialView> =>
    call<CredentialView>("activate_agent_credential", { credentialId }),
  deactivateAgentCredential: (
    credentialId: string,
  ): Promise<CredentialView> =>
    call<CredentialView>("deactivate_agent_credential", { credentialId }),

  // agent custom agents
  //
  // A custom agent is keyed by its code, so the code is the argument
  // every read and every write is addressed by. The change carries no
  // code: the code is the custom agent's only identity and it does not
  // change.
  listAgentCustomAgents: (): Promise<CustomAgentView[]> =>
    call<CustomAgentView[]>("list_agent_custom_agents"),
  getAgentCustomAgent: (code: string): Promise<CustomAgentView> =>
    call<CustomAgentView>("get_agent_custom_agent", { code }),
  createAgentCustomAgent: (
    body: CreateCustomAgentInput,
  ): Promise<CustomAgentView> =>
    call<CustomAgentView>("create_agent_custom_agent", { body: { ...body } }),
  updateAgentCustomAgent: (
    code: string,
    body: UpdateCustomAgentBody,
  ): Promise<CustomAgentView> =>
    call<CustomAgentView>("update_agent_custom_agent", {
      code,
      body: { ...body },
    }),
  deleteAgentCustomAgent: (code: string): Promise<void> =>
    call<void>("delete_agent_custom_agent", { code }),

  // agent registered tools
  //
  // The register is keyed by the tool's code, the same way. The change
  // carries no code either, and it carries no client app unless the
  // caller asks for one — so that a tool another client app registered
  // is not silently re-owned.
  listAgentRegisteredTools: (): Promise<RegisteredToolView[]> =>
    call<RegisteredToolView[]>("list_agent_registered_tools"),
  getAgentRegisteredTool: (code: string): Promise<RegisteredToolView> =>
    call<RegisteredToolView>("get_agent_registered_tool", { code }),
  createAgentRegisteredTool: (
    body: CreateRegisteredToolInput,
  ): Promise<RegisteredToolView> =>
    call<RegisteredToolView>("create_agent_registered_tool", {
      body: { ...body },
    }),
  updateAgentRegisteredTool: (
    code: string,
    body: UpdateRegisteredToolBody,
  ): Promise<RegisteredToolView> =>
    call<RegisteredToolView>("update_agent_registered_tool", {
      code,
      body: { ...body },
    }),
  deleteAgentRegisteredTool: (code: string): Promise<void> =>
    call<void>("delete_agent_registered_tool", { code }),

  // The tools this build of the desktop implements. The command is
  // local: it reads the desktop's own catalogue and sends nothing.
  listLocalAgentTools: (): Promise<LocalAgentTool[]> =>
    call<LocalAgentTool[]>("list_local_agent_tools"),

  // agent chat
  //
  // One turn of the agent's conversation. The channel is created by the
  // frontend and handed over in the invoke arguments: the `Channel`
  // instance serialises itself to the `__CHANNEL__:<id>` string the
  // Rust side expects, so nothing special is needed here.
  //
  // `conversationId` is left out entirely when the conversation does not
  // exist yet — the desktop creates it, and its id comes back in the
  // turn's first event.
  sendAgentMessage: (input: AgentChatInput): Promise<AgentChatResult> =>
    call<AgentChatResult>("agent_send_message", {
      ...(input.conversationId === undefined
        ? {}
        : { conversationId: input.conversationId }),
      turnId: input.turnId,
      text: input.text,
      channel: input.channel,
    }),

  // agent conversations
  //
  // The conversation list and the conversation itself. A conversation is
  // named by the first thing said in it, and the server owns that name:
  // the desktop reads the title rather than computing one.
  listAgentConversations: (): Promise<ConversationSummary[]> =>
    call<ConversationSummary[]>("list_agent_conversations"),
  getAgentConversation: (conversationId: string): Promise<ConversationView> =>
    call<ConversationView>("get_agent_conversation", { conversationId }),
  deleteAgentConversation: (conversationId: string): Promise<void> =>
    call<void>("delete_agent_conversation", { conversationId }),

  // Stop the turn that is running.
  //
  // The turn is named by the id of the message that began it — the id
  // the frontend minted and sent — so that a stop can be routed even
  // before the model has produced anything.
  cancelAgentTurn: (turnId: string): Promise<void> =>
    call<void>("agent_cancel_turn", { turnId }),

  // Subscribe to the turns that are running.
  //
  // One subscription carries the events of every turn that is running,
  // and it is handed the turns that are running as they stand when it
  // arrives — so a reply that was already on its way is picked up
  // rather than missed.
  //
  // The subscription outlives the view that opened it: a turn that is
  // running belongs to the desktop, not to the view showing it, so the
  // user may look away without the reply being lost.
  subscribeAgentTurns: (
    channel: Channel<AgentSubscriptionEvent>,
  ): Promise<void> => call<void>("agent_subscribe_turns", { channel }),

  // identity
  getDomainUserInfo: (): Promise<Identity> =>
    call<Identity>("get_domain_user_info"),

  // user-credential
  registerUser: (input: RegisterUserInput): Promise<RegisterUserResponse> =>
    call<RegisterUserResponse>("register_user", { ...input }),
  updateUserCredential: (
    input: UpdateUserCredentialInput,
  ): Promise<UserCredentialView> =>
    call<UserCredentialView>("update_user_credential", { ...input }),

  // user
  createUser: (input: CreateUserInput): Promise<UserView> =>
    call<UserView>("create_user", { ...input }),
  listUsers: (): Promise<UserView[]> => call<UserView[]>("list_users"),
  getUserByCode: (code: string): Promise<UserView> =>
    call<UserView>("get_user_by_code", { code }),
  getCurrentUser: (): Promise<UserView> =>
    call<UserView>("current_user"),
  updateUser: (code: string, body: UpdateUserBody): Promise<UserView> =>
    call<UserView>("update_user", { code, body: { ...body } }),

  // product
  // (Product CRUD was removed from the server alongside the retired
  //  Product aggregate; the desktop wrappers were dropped with it.)

  // project
  createProject: (input: CreateProjectInput): Promise<ProjectView> =>
    call<ProjectView>("create_project", { ...input }),
  listProjects: (): Promise<ProjectView[]> => call<ProjectView[]>("list_projects"),
  getProjectByCode: (code: string): Promise<ProjectView> =>
    call<ProjectView>("get_project_by_code", { code }),
  updateProject: (code: string, body: UpdateProjectBody): Promise<ProjectView> =>
    call<ProjectView>("update_project", { code, body: { ...body } }),

  // project branches
  //
  // The server's branch object carries no `active` flag — the desktop
  // keeps its own active branch in the settings store. `body` is
  // nested under the `body` key because the Rust command takes it as
  // a struct parameter named `body`; Tauri looks each argument up by
  // name and has no whole-payload fallback.
  listProjectBranches: (code: string): Promise<ProjectBranchView[]> =>
    call<ProjectBranchView[]>("list_project_branches", { code }),
  createProjectBranch: (
    code: string,
    body: CreateProjectBranchInput,
  ): Promise<ProjectBranchView> =>
    call<ProjectBranchView>("create_project_branch", { code, body: { ...body } }),
  updateProjectBranch: (
    code: string,
    id: number,
    body: UpdateProjectBranchInput,
  ): Promise<ProjectBranchView> =>
    call<ProjectBranchView>("update_project_branch", {
      code,
      id,
      body: { ...body },
    }),

  // health
  healthz: (): Promise<string> => call<string>("healthz"),

  // webview console forwarder — sink for `console.warn` /
  // `console.error` and the corresponding window error events.
  // The Rust command emits through tracing under the
  // `aegis_desktop_lib::webview` target with no trace id.
  forwardWebviewLog: (
    level: WebviewLogLevel,
    message: string,
  ): Promise<void> =>
    call<void>("forward_webview_log", { level, message }),

  // updater
  updateStatus: (): Promise<UpdateStatusDto> =>
    call<UpdateStatusDto>("update_status"),
  checkForUpdates: (): Promise<UpdateStatusDto> =>
    call<UpdateStatusDto>("check_for_updates"),
  installReadyUpdate: (): Promise<void> =>
    call<void>("install_ready_update"),

  // workspace window
  openProjectWorkspace: async (code: string): Promise<void> => {
    const label = `project:${code}`;
    const existing = await WebviewWindow.getByLabel(label);
    if (existing) {
      await existing.show();
      await existing.setFocus();
      return;
    }
    new WebviewWindow(label, {
      url: `/project/${code}`,
      title: code,
      width: 1100,
      height: 720,
      minWidth: 720,
      minHeight: 480,
      maximized: true,
    });
  },

  // terminology
  listTerminologyVersions: (): Promise<TerminologyVersionView[]> =>
    call<TerminologyVersionView[]>("list_terminology_versions"),
  createTerminologyVersion: (
    input: CreateTerminologyVersionInput,
  ): Promise<TerminologyVersionView> =>
    call<TerminologyVersionView>("create_terminology_version", { ...input }),
  getTerminologyVersionById: (id: number): Promise<TerminologyVersionView> =>
    call<TerminologyVersionView>("get_terminology_version_by_id", { id }),
  updateTerminologyVersion: (
    id: number,
    body: UpdateTerminologyVersionInput,
  ): Promise<TerminologyVersionView> =>
    call<TerminologyVersionView>("update_terminology_version", {
      id,
      body: { ...body },
    }),
  deleteTerminologyVersion: (id: number): Promise<void> =>
    call<void>("delete_terminology_version", { id }),

  listCodeLists: (
    versionId: number,
    options: CodeListListQuery = {},
  ): Promise<PagedCodeListListResponse> =>
    call<PagedCodeListListResponse>("list_code_lists", {
      versionId,
      fragment: options.fragment,
      offset: options.offset,
      limit: options.limit,
    }),
  getCodeListById: (id: number): Promise<CodeListView> =>
    call<CodeListView>("get_code_list_by_id", { id }),
  createCodeList: (input: CreateCodeListInput): Promise<CodeListView> =>
    call<CodeListView>("create_code_list", { ...input }),
  updateCodeList: (
    id: number,
    body: UpdateCodeListInput,
  ): Promise<CodeListView> =>
    call<CodeListView>("update_code_list", { id, body: { ...body } }),
  deleteCodeList: (id: number): Promise<void> =>
    call<void>("delete_code_list", { id }),

  listCodeItems: (
    codelistId: number | null,
    options: CodeItemListQuery & { versionId?: number | null } = {},
  ): Promise<PagedCodeItemListResponse> =>
    call<PagedCodeItemListResponse>("list_code_items", {
      codelistId: codelistId ?? undefined,
      versionId: options.versionId ?? undefined,
      fragment: options.fragment,
      offset: options.offset,
      limit: options.limit,
    }),
  listCodeItemsByVersionAndCode: (
    versionId: number,
    code: string,
  ): Promise<CodeItemListResponse> =>
    call<CodeItemListResponse>("list_code_items_by_version_and_code", {
      versionId,
      code,
    }),
  createCodeItem: (input: CreateCodeItemInput): Promise<CodeItemView> =>
    call<CodeItemView>("create_code_item", { ...input }),
  updateCodeItem: (
    id: number,
    body: UpdateCodeItemInput,
  ): Promise<CodeItemView> =>
    call<CodeItemView>("update_code_item", { id, body: { ...body } }),
  deleteCodeItem: (id: number): Promise<void> =>
    call<void>("delete_code_item", { id }),

  importTerminology: (
    kind: TerminologyKind,
    filepath: string,
  ): Promise<TerminologyVersionView> =>
    call<TerminologyVersionView>("import_terminology", { kind, filepath }),

  // domain-model
  listSdtmVersions: async (): Promise<SdtmVersionView[]> => {
    const resp = await call<SdtmVersionListResponse>("list_sdtm_versions");
    return resp.versions;
  },
  listSdtmDomainsByVersion: async (
    versionId: number,
  ): Promise<SdtmDomainView[]> => {
    const resp = await call<SdtmDomainListResponse>(
      "list_sdtm_domains_by_version",
      { versionId },
    );
    return resp.domains;
  },
  deleteSdtmDomain: (id: number): Promise<void> =>
    call<void>("delete_sdtm_domain", { id }),

  createSdtmDomain: (
    input: CreateSdtmDomainInput,
  ): Promise<SdtmDomainView> =>
    call<SdtmDomainView>("create_sdtm_domain", { input: { ...input } }),

  // SDTM domains (detail page)
  getSdtmDomainById: (id: number): Promise<SdtmDomainView> =>
    call<SdtmDomainView>("get_sdtm_domain_by_id", { id }),

  updateSdtmDomain: (
    id: number,
    body: UpdateSdtmDomainInput,
  ): Promise<SdtmDomainView> =>
    call<SdtmDomainView>("update_sdtm_domain", { id, body: { ...body } }),

  // SDTM variables
  listSdtmVariablesByDomain: async (
    domainId: number,
  ): Promise<SdtmVariableView[]> => {
    const resp = await call<SdtmVariableListResponse>(
      "list_sdtm_variables_by_domain",
      { domainId },
    );
    return resp.variables;
  },

  createSdtmVariable: (
    input: CreateSdtmVariableInput,
  ): Promise<SdtmVariableView> =>
    // The Rust command's struct payload parameter is named `input`; the
    // wrapper must match that key or Tauri rejects the call with
    // "command create_sdtm_variable missing required key input".
    call<SdtmVariableView>("create_sdtm_variable", { input: { ...input } }),

  updateSdtmVariable: (
    id: number,
    body: UpdateSdtmVariableInput,
  ): Promise<SdtmVariableView> =>
    call<SdtmVariableView>("update_sdtm_variable", { id, body: { ...body } }),

  deleteSdtmVariable: (id: number): Promise<void> =>
    call<void>("delete_sdtm_variable", { id }),

  // CRF
  listCrfVersions: async (projectCode: string): Promise<CrfVersion[]> => {
    const resp = await call<CrfVersionListResponse>("list_crf_versions", {
      projectCode,
    });
    return resp.versions;
  },
  listCrfFormsByVersion: async (versionId: number): Promise<CrfForm[]> => {
    const resp = await call<CrfFormListResponse>(
      "list_crf_forms_by_version",
      { versionId },
    );
    return resp.forms;
  },
  listCrfReferenceForms: async (): Promise<CrfForm[]> => {
    const resp = await call<CrfFormListResponse>(
      "list_crf_reference_forms",
    );
    return resp.forms;
  },
  setCrfFormReference: (
    id: number,
    reference: boolean,
  ): Promise<CrfForm> =>
    call<CrfForm>("set_crf_form_reference", { id, reference }),
  getCrfFormById: (id: number): Promise<CrfForm> =>
    call<CrfForm>("get_crf_form_by_id", { id }),
  createCrfForm: (
    versionId: number,
    body: CreateCrfFormInput,
  ): Promise<CrfForm> =>
    call<CrfForm>("create_crf_form", { versionId, body: { ...body } }),
  importAls: (
    name: string,
    projectCode: string,
    filepath: string,
    edcType: CrfEdcType,
  ): Promise<CrfVersion> =>
    call<CrfVersion>("import_als", { name, projectCode, filepath, edcType }),
  updateCrfForm: (
    id: number,
    body: UpdateCrfFormInput,
  ): Promise<CrfForm> =>
    call<CrfForm>("update_crf_form", { id, body: { ...body } }),
  deleteCrfForm: (id: number): Promise<void> =>
    call<void>("delete_crf_form", { id }),
  setCrfFormApproved: (
    id: number,
    approved: boolean,
    missionId: number,
  ): Promise<CrfForm> =>
    call<CrfForm>("set_crf_form_approved", { id, approved, missionId }),
  getCrfFormDetails: (id: number): Promise<CrfFormDetail> =>
    call<CrfFormDetail>("get_crf_form_details", { id }),
  searchCrfFormsByVersion: async (
    versionId: number,
    fragment: string,
  ): Promise<CrfForm[]> => {
    const resp = await call<CrfFormListResponse>(
      "search_crf_forms_by_version",
      { versionId, fragment },
    );
    return resp.forms;
  },
  searchCrfItemsByVersion: async (
    versionId: number,
    fragment: string,
  ): Promise<CrfItem[]> => {
    const resp = await call<{ items: CrfItem[] }>(
      "search_crf_items_by_version",
      { versionId, fragment },
    );
    return resp.items;
  },
  searchCrfOptionsByVersion: async (
    versionId: number,
    fragment: string,
  ): Promise<CrfOption[]> => {
    const resp = await call<CrfOptionListResponse>(
      "search_crf_options_by_version",
      { versionId, fragment },
    );
    return resp.options;
  },
  searchCrfUnitsByVersion: async (
    versionId: number,
    fragment: string,
  ): Promise<CrfUnit[]> => {
    const resp = await call<CrfUnitListResponse>(
      "search_crf_units_by_version",
      { versionId, fragment },
    );
    return resp.units;
  },
  searchCrfDomainAnnotationsByVersion: async (
    versionId: number,
    fragment: string,
  ): Promise<DomainAnnotation[]> => {
    const resp = await call<DomainAnnotationListResponse>(
      "search_crf_domain_annotations_by_version",
      { versionId, fragment },
    );
    return resp.domainAnnotations;
  },
  searchCrfAnnotationsByVersion: async (
    versionId: number,
    fragment: string,
  ): Promise<Annotation[]> => {
    const resp = await call<AnnotationListResponse>(
      "search_crf_annotations_by_version",
      { versionId, fragment },
    );
    return resp.annotations;
  },
  getCrfItemById: (id: number): Promise<CrfItem> =>
    call<CrfItem>("get_crf_item_by_id", { id }),
  getCrfOptionById: (id: number): Promise<CrfOption> =>
    call<CrfOption>("get_crf_option_by_id", { id }),
  getCrfUnitById: (id: number): Promise<CrfUnit> =>
    call<CrfUnit>("get_crf_unit_by_id", { id }),
  updateCrfItem: (
    id: number,
    body: UpdateCrfItemInput,
  ): Promise<CrfItem> =>
    call<CrfItem>("update_crf_item", { id, body: { ...body } }),
  updateCrfOption: (
    id: number,
    body: UpdateCrfOptionInput,
  ): Promise<CrfOption> =>
    call<CrfOption>("update_crf_option", { id, body: { ...body } }),
  updateCrfUnit: (
    id: number,
    body: UpdateCrfUnitInput,
  ): Promise<CrfUnit> =>
    call<CrfUnit>("update_crf_unit", { id, body: { ...body } }),
  listCrfItemsByForm: async (formId: number): Promise<CrfItem[]> => {
    const resp = await call<{ items: CrfItem[] }>("list_crf_items_by_form", {
      formId,
    });
    return resp.items;
  },
  createCrfDomainAnnotation: (
    formId: number,
    body: CreateDomainAnnotationInput,
  ): Promise<DomainAnnotation> =>
    call<DomainAnnotation>("create_crf_domain_annotation", {
      formId,
      body: { ...body },
    }),
  updateCrfDomainAnnotation: (
    id: number,
    body: UpdateDomainAnnotationInput,
  ): Promise<DomainAnnotation> =>
    call<DomainAnnotation>("update_crf_domain_annotation", {
      id,
      body: { ...body },
    }),
  deleteCrfDomainAnnotation: (id: number): Promise<void> =>
    call<void>("delete_crf_domain_annotation", { id }),
  createCrfAnnotation: (body: CreateAnnotationInput): Promise<Annotation> =>
    call<Annotation>("create_crf_annotation", { body: { ...body } }),
  updateCrfAnnotation: (
    id: number,
    body: UpdateAnnotationInput,
  ): Promise<Annotation> =>
    call<Annotation>("update_crf_annotation", { id, body: { ...body } }),
  deleteCrfAnnotation: (id: number): Promise<void> =>
    call<void>("delete_crf_annotation", { id }),

  // project SDTM
  //
  // The per-project SDTM model tree, served by `/api/sdtm-project/*`.
  // Distinct from the `domain-model` SDTM calls above, which describe
  // the global SDTM standard.
  listProjectSdtmVersions: async (
    projectCode: string,
  ): Promise<ProjectSdtmVersionView[]> => {
    const resp = await call<ProjectSdtmVersionListResponse>(
      "list_project_sdtm_versions",
      { projectCode },
    );
    return resp.versions;
  },
  createProjectSdtmVersion: (
    projectCode: string,
    versionName: string,
  ): Promise<ProjectSdtmVersionView> =>
    call<ProjectSdtmVersionView>("create_project_sdtm_version", {
      projectCode,
      versionName,
    }),
  listProjectSdtmDomainsByVersion: async (
    versionId: number,
  ): Promise<ProjectSdtmDomainView[]> => {
    const resp = await call<ProjectSdtmDomainListResponse>(
      "list_project_sdtm_domains_by_version",
      { versionId },
    );
    return resp.domains;
  },
  createProjectSdtmDomain: (
    input: CreateProjectSdtmDomainInput,
  ): Promise<ProjectSdtmDomainView> =>
    // The Rust command's struct payload parameter is named `input`; the
    // wrapper must match that key or Tauri rejects the call with
    // "command create_project_sdtm_domain missing required key input".
    call<ProjectSdtmDomainView>("create_project_sdtm_domain", {
      input: { ...input },
    }),
  deleteProjectSdtmDomain: (id: number): Promise<void> =>
    call<void>("delete_project_sdtm_domain", { id }),

  // mission
  listMissionsByProject: (
    projectCode: string,
    kind?: MissionKind,
  ): Promise<MissionViewResponse[]> =>
    // The *server* returns a `MissionListResponse { missions: [...] }`
    // envelope, but `http::mission::list_by_project` already unwraps it,
    // so the Tauri command hands back a bare `Vec<MissionViewResponse>`.
    // Do not unwrap again here — `.missions` on an array is `undefined`.
    call<MissionViewResponse[]>("list_missions_by_project", {
      projectCode,
      kind,
    }),
  addAssignee: (
    missionId: number,
    body: AssigneeDataArg,
  ): Promise<AssigneeViewResponse> =>
    call<AssigneeViewResponse>("add_assignee", {
      missionId,
      body: { ...body },
    }),
  removeAssignee: (missionId: number, assigneeId: number): Promise<void> =>
    call<void>("remove_assignee", { missionId, assigneeId }),
  createMission: (input: CreateMissionInput): Promise<MissionViewResponse> =>
    call<MissionViewResponse>("create_mission", { ...input }),
  batchCreateMissions: (
    projectCode: string,
    missionKind: MissionKind,
    missionCodes: string[],
  ): Promise<MissionViewResponse[]> =>
    call<MissionViewResponse[]>("batch_create_missions", {
      projectCode,
      missionKind,
      missionCodes,
    }),

  // mission agent notes
  listAgentNotesByMission: (
    missionId: number,
  ): Promise<AgentNoteSummaryViewResponse[]> =>
    call<AgentNoteSummaryViewResponse[]>("list_agent_notes_by_mission", {
      missionId,
    }),
  createAgentNote: (
    missionId: number,
    body: CreateAgentNoteInput,
  ): Promise<AgentNoteViewResponse> =>
    call<AgentNoteViewResponse>("create_agent_note", {
      missionId,
      body: { ...body },
    }),

  // agent missions
  listAgentMissions: (
    projectCode: string,
    missionKind: AgentMissionKind,
  ): Promise<AgentMissionRow[]> =>
    call<AgentMissionRow[]>("list_agent_missions", {
      projectCode,
      missionKind,
    }),
  startAgentMission: (agentMissionId: string): Promise<void> =>
    call<void>("start_agent_mission", { agentMissionId }),
  startAgentMissions: (
    projectCode: string,
    missionKind: AgentMissionKind,
  ): Promise<number> =>
    call<number>("start_agent_missions", {
      projectCode,
      missionKind,
    }),
  interruptAgentMission: (agentMissionId: string): Promise<boolean> =>
    call<boolean>("interrupt_agent_mission", { agentMissionId }),
  stopAgentMissions: (): Promise<void> => call<void>("stop_agent_missions"),

  // agent mission resource
  listAgentMissionsByProject: (
    projectCode: string,
    kind?: AgentMissionKind,
  ): Promise<AgentMissionViewResponse[]> =>
    call<AgentMissionViewResponse[]>("list_agent_missions_by_project", {
      projectCode,
      kind,
    }),
  getAgentMission: (id: string): Promise<AgentMissionViewResponse> =>
    call<AgentMissionViewResponse>("get_agent_mission", { id }),
  getAgentMissionByNaturalKey: (
    projectCode: string,
    kind: AgentMissionKind,
    missionCode: string,
  ): Promise<AgentMissionViewResponse> =>
    call<AgentMissionViewResponse>("get_agent_mission_by_natural_key", {
      projectCode,
      kind,
      missionCode,
    }),
  createAgentMission: (
    body: CreateAgentMissionInput,
  ): Promise<AgentMissionViewResponse> =>
    call<AgentMissionViewResponse>("create_agent_mission", {
      body: { ...body },
    }),
  batchCreateAgentMissions: (
    body: BatchCreateAgentMissionsInput,
  ): Promise<AgentMissionViewResponse[]> =>
    call<AgentMissionViewResponse[]>("batch_create_agent_missions", {
      body: { ...body },
    }),
  updateAgentMissionSummary: (
    id: string,
    body: UpdateAgentMissionSummaryInput,
  ): Promise<AgentMissionViewResponse> =>
    call<AgentMissionViewResponse>("update_agent_mission_summary", {
      id,
      body: { ...body },
    }),
  deleteAgentMission: (id: string): Promise<void> =>
    call<void>("delete_agent_mission", { id }),
  createAgentMissionAttempt: (
    agentMissionId: string,
    body: CreateAgentMissionAttemptInput,
  ): Promise<AgentMissionAttemptViewResponse> =>
    call<AgentMissionAttemptViewResponse>("create_agent_mission_attempt", {
      agentMissionId,
      body: { ...body },
    }),
  listAgentMissionAttempts: (
    agentMissionId: string,
  ): Promise<AgentMissionAttemptViewResponse[]> =>
    call<AgentMissionAttemptViewResponse[]>("list_agent_mission_attempts", {
      agentMissionId,
    }),
  getAgentMissionAttempt: (
    attemptId: string,
  ): Promise<AgentMissionAttemptViewResponse> =>
    call<AgentMissionAttemptViewResponse>("get_agent_mission_attempt", {
      attemptId,
    }),
  deleteAgentMissionAttempt: (attemptId: string): Promise<void> =>
    call<void>("delete_agent_mission_attempt", { attemptId }),

  // mission issues
  listIssuesByMission: (
    missionId: number,
    options: IssueListQuery = {},
  ): Promise<IssueViewResponse[]> =>
    call<IssueViewResponse[]>("list_issues_by_mission", {
      missionId,
      state: options.state,
    }),
  createIssue: (
    missionId: number,
    body: CreateIssueInput,
  ): Promise<IssueViewResponse> =>
    call<IssueViewResponse>("create_issue", { missionId, body: { ...body } }),
  patchIssueState: (
    issueId: number,
    state: IssueState,
  ): Promise<IssueViewResponse> =>
    call<IssueViewResponse>("patch_issue_state", { issueId, state }),
  appendComment: (
    issueId: number,
    body: AppendCommentInput,
  ): Promise<IssueViewResponse> =>
    call<IssueViewResponse>("append_comment", { issueId, body: { ...body } }),

  // structures
  //
  // Tauri v2 resolves each command argument by the lower-camel-case of
  // the Rust parameter name and looks that key up in the invoke payload
  // with no whole-payload fallback. The Rust commands take their node
  // payload as a struct parameter named `body`, so the wrapper must
  // nest it under that key — flattening it is rejected at runtime with
  // "command add_structure_node missing required key body".
  // The key list is pinned by src/test/features/templates/api.test.ts, and
  // checked against the Rust command signatures by
  // commands::structures::tests::invoke_keys_match_the_documented_shape.
  listStructures: (level?: StructureLevel): Promise<StructureSummaryView[]> =>
    call<StructureSummaryView[]>("list_structures", { level }),
  getStructure: (id: number): Promise<StructureView> =>
    call<StructureView>("get_structure", { id }),
  addStructureNode: (
    structureId: number,
    input: StructureNodeInput,
  ): Promise<StructureNodeView> =>
    call<StructureNodeView>("add_structure_node", {
      structureId,
      body: { ...input },
    }),
  updateStructureNode: (
    structureId: number,
    nodeId: string,
    input: StructureNodeInput,
  ): Promise<StructureNodeView> =>
    call<StructureNodeView>("update_structure_node", {
      structureId,
      nodeId,
      body: { ...input },
    }),
  deleteStructureNode: (structureId: number, nodeId: string): Promise<void> =>
    call<void>("delete_structure_node", { structureId, nodeId }),
  createStructure: (
    input: CreateStructureInput,
  ): Promise<StructureView> =>
    call<StructureView>("create_structure", { body: { ...input } }),
  updateStructure: (
    id: number,
    input: UpdateStructureInput,
  ): Promise<StructureView> =>
    call<StructureView>("update_structure", { id, body: { ...input } }),
  deleteStructure: (id: number): Promise<void> =>
    call<void>("delete_structure", { id }),
  initializeProjectFolder: (input: {
    structureId: number;
    study: string;
    branch?: string | null;
  }): Promise<InitReport> =>
    call<InitReport>("initialize_project_folder", {
      structureId: input.structureId,
      study: input.study,
      branch: input.branch ?? null,
    }),
} as const;

export type { ApiError } from "./types";
export type {
  AgentChatEvent,
  AgentChatInput,
  AgentChatResult,
  AgentMissionState,
  AgentMissionAttemptViewResponse,
  AgentMissionKind,
  AgentMissionRow,
  AgentMissionViewResponse,
  AgentNoteSummaryViewResponse,
  AgentNoteViewResponse,
  AgentSubscriptionEvent,
  PartData,
  RunningTurnView,
  TurnStatus,
  Annotation,
  AppendCommentInput,
  AssigneeDataArg,
  AssigneeViewResponse,
  AnnotationOwner,
  BatchCreateAgentMissionsInput,
  CodeItemListQuery,
  CodeItemListResponse,
  CodeItemView,
  CodeListListQuery,
  CodeListListResponse,
  CodeListView,
  ConversationSummary,
  ConversationView,
  CreateAnnotationInput,
  CreateCodeItemInput,
  CreateCodeListInput,
  CreateCredentialInput,
  CreateIssueInput,
  CreateCrfFormInput,
  CreateDomainAnnotationInput,
  CreateAgentMissionAttemptInput,
  CreateAgentMissionInput,
  CreateAgentNoteInput,
  CreateMissionInput,
  CreateProjectBranchInput,
  CreateProjectInput,
  CreateProjectSdtmDomainInput,
  CreateSdtmDomainInput,
  CreateSdtmVariableInput,
  CreateStructureInput,
  CreateTerminologyVersionInput,
  CreateUserInput,
  CredentialView,
  CreateCustomAgentInput,
  CreateRegisteredToolInput,
  CustomAgentView,
  LocalAgentTool,
  RegisteredToolView,
  UpdateCustomAgentBody,
  UpdateRegisteredToolBody,
  UpdateAgentMissionSummaryInput,
  CrfEdcType,
  CrfForm,
  CrfFormDetail,
  CrfFormListResponse,
  CrfItem,
  CrfItemDetail,
  CrfItemKind,
  CrfOption,
  CrfOptionDetail,
  CrfUnit,
  CrfUnitDetail,
  CrfVersion,
  CrfVersionListResponse,
  DomainAnnotation,
  DomainCategory,
  Identity,
  ImportAlsInput,
  InitReport,
  IssueCommentViewResponse,
  IssueListQuery,
  IssueListResponse,
  IssueState,
  IssueViewResponse,
  MigrationView,
  MissionKind,
  MissionRole,
  MissionViewResponse,
  PagedCodeItemListResponse,
  PagedCodeListListResponse,
  PartKind,
  PartView,
  ProjectBranchView,
  ProjectMembers,
  ProjectMembersView,
  ProjectConfiguration,
  ProjectConfigurationSdtmig,
  ProjectConfigurationTerminology,
  ProjectLanguage,
  ProjectSdtmDomainDescription,
  ProjectSdtmDomainDescriptionDetail,
  ProjectSdtmDomainListResponse,
  ProjectSdtmDomainView,
  ProjectSdtmVersionListResponse,
  ProjectSdtmVersionView,
  ProjectView,
  Role,
  RegisterUserInput,
  RegisterUserResponse,
  SdtmDomainDescription,
  SdtmDomainDescriptionDetail,
  SdtmDomainListResponse,
  SdtmDomainView,
  SdtmRole,
  SdtmVariableCore,
  SdtmVariableControlled,
  SdtmVariableDescription,
  SdtmVariableDescriptionDetail,
  SdtmVariableListResponse,
  SdtmVariableType,
  SdtmVariableView,
  SdtmVersionListResponse,
  SdtmVersionView,
  SkipReason,
  SkippedItem,
  StructureLevel,
  StructureNodeInput,
  StructureNodeView,
  StructureSummaryView,
  StructureView,
  SummaryView,
  Tag,
  TerminologyKind,
  TerminologyVersionListResponse,
  TerminologyVersionView,
  UpdateAnnotationInput,
  UpdateCodeItemInput,
  UpdateCredentialBody,
  UpdateCodeListInput,
  UpdateCrfFormInput,
  UpdateCrfItemInput,
  UpdateCrfOptionInput,
  UpdateCrfUnitInput,
  UpdateDomainAnnotationInput,
  UpdateProjectBranchInput,
  UpdateProjectBody,
  UpdateSdtmDomainInput,
  UpdateSdtmVariableInput,
  UpdateStatus,
  UpdateStatusDto,
  UpdateStructureInput,
  UpdateTerminologyVersionInput,
  UpdateUserBody,
  UpdateUserCredentialInput,
  TurnRole,
  TurnView,
  UserCredentialView,
  UserSummary,
  UserView,
  WebviewLogLevel,
} from "./types";
