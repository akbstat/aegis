import type { StructureLevel } from "../api/types";

// Query key factory. Keys are tuples typed `as const` so downstream
// `useQuery({ queryKey: queryKeys.x.y() })` gets exact tuple inference.
// All hooks and invalidations reference keys through this module —
// never inline arrays — so a typo breaks one site at a time.

export const queryKeys = {
  agent: {
    credentials: () => ["agent", "credentials"] as const,
    credential: (id: string) => ["agent", "credential", id] as const,
    // The custom agent registry, and the register of registered tools.
    // Both are keyed by their code rather than by an identifier.
    customAgents: () => ["agent", "customAgents"] as const,
    customAgent: (code: string) => ["agent", "customAgent", code] as const,
    registeredTools: () => ["agent", "registeredTools"] as const,
    registeredTool: (code: string) =>
      ["agent", "registeredTool", code] as const,
    // The tools this build of the desktop implements. This key guards a
    // local read, not a server request.
    localTools: () => ["agent", "localTools"] as const,
    // The conversation list, and one conversation's tree.
    conversations: () => ["agent", "conversations"] as const,
    conversation: (id: string) => ["agent", "conversation", id] as const,
  },
  auth: {
    loginStatus: () => ["auth", "loginStatus"] as const,
  },
  bootstrap: {
    health: () => ["bootstrap", "health"] as const,
  },
  user: {
    current: () => ["user", "current"] as const,
    domainIdentity: () => ["user", "domainIdentity"] as const,
    list: () => ["user", "list"] as const,
  },
  project: {
    all: () => ["project", "list"] as const,
    byCode: (code: string) => ["project", "byCode", code] as const,
    branches: (code: string) => ["project", "branches", code] as const,
    // The active branch is desktop-local state (the server does not
    // model one), so this key guards the settings-store read, not a
    // server request.
    activeBranch: (code: string) => ["project", "activeBranch", code] as const,
  },
  product: {
    all: () => ["product", "list"] as const,
  },
  terminology: {
    versions: () => ["terminology", "versions"] as const,
    version: (id: number) => ["terminology", "version", id] as const,
    codeLists: (versionId: number, fragment: string) =>
      ["terminology", "codeLists", versionId, fragment] as const,
    codeList: (id: number) => ["terminology", "codeList", id] as const,
    codeListBySubmissionValue: (versionId: number, submissionValue: string) =>
      ["terminology", "codeListBySubmissionValue", versionId, submissionValue] as const,
    codeItems: (codelistId: number, fragment: string) =>
      ["terminology", "codeItems", codelistId, fragment] as const,
    codeItemsByCode: (versionId: number, code: string) =>
      ["terminology", "codeItemsByCode", versionId, code] as const,
    codeItemsGlobal: (versionId: number, fragment: string) =>
      ["terminology", "codeItemsGlobal", versionId, fragment] as const,
  },
  domainModel: {
    sdtmVersions: () => ["domainModel", "sdtmVersions"] as const,
    sdtmDomains: (versionId: number) =>
      ["domainModel", "sdtmDomains", versionId] as const,
    sdtmDomain: (id: number) =>
      ["domainModel", "sdtmDomain", id] as const,
    sdtmVariables: (domainId: number) =>
      ["domainModel", "sdtmVariables", domainId] as const,
  },
  crf: {
    versionsByProject: (projectCode: string) =>
      ["crf", "versionsByProject", projectCode] as const,
    formsByVersion: (versionId: number) =>
      ["crf", "formsByVersion", versionId] as const,
    referenceForms: () => ["crf", "referenceForms"] as const,
    form: (id: number) =>
      ["crf", "form", id] as const,
    formDetail: (id: number) =>
      ["crf", "formDetail", id] as const,
    item: (id: number) =>
      ["crf", "item", id] as const,
    option: (id: number) =>
      ["crf", "option", id] as const,
    unit: (id: number) =>
      ["crf", "unit", id] as const,
    searchFormsByVersion: (v: number, f: string) =>
      ["crf", "searchFormsByVersion", v, f] as const,
    searchItemsByVersion: (v: number, f: string) =>
      ["crf", "searchItemsByVersion", v, f] as const,
    searchUnitsByVersion: (v: number, f: string) =>
      ["crf", "searchUnitsByVersion", v, f] as const,
    searchOptionsByVersion: (v: number, f: string) =>
      ["crf", "searchOptionsByVersion", v, f] as const,
    searchDomainAnnotationsByVersion: (v: number, f: string) =>
      ["crf", "searchDomainAnnotationsByVersion", v, f] as const,
    searchAnnotationsByVersion: (v: number, f: string) =>
      ["crf", "searchAnnotationsByVersion", v, f] as const,
  },
  projectSdtm: {
    versionsByProject: (projectCode: string) =>
      ["projectSdtm", "versionsByProject", projectCode] as const,
    domainsByVersion: (versionId: number) =>
      ["projectSdtm", "domainsByVersion", versionId] as const,
    domain: (id: number) => ["projectSdtm", "domain", id] as const,
  },
  mission: {
    byProject: (projectCode: string, kind: string) =>
      ["mission", "byProject", projectCode, kind] as const,
    issuesByMission: (missionId: number) =>
      ["mission", "issuesByMission", missionId] as const,
  },
  agentMission: {
    // The agent missions of a project and a kind, with the state of
    // each. The state is read by the desktop.
    list: (projectCode: string, kind: string) =>
      ["agentMission", "list", projectCode, kind] as const,
    // The attempts made on one agent mission. The attempt names the
    // conversation the work happened in, so it is read for the mission
    // that is selected and for that one only.
    attempts: (agentMissionId: string | null) =>
      ["agentMission", "attempts", agentMissionId] as const,
    // The agent missions the server holds for a project and a kind, as
    // they are stored — without the state the desktop reads.
    byProject: (projectCode: string, kind: string) =>
      ["agentMission", "byProject", projectCode, kind] as const,
    // The assignment of a project and a kind: the agent mission that
    // records the conversation the assignment happened in. It is named
    // by the project, the kind and the code, like every agent mission.
    assignment: (projectCode: string, kind: string) =>
      ["agentMission", "assignment", projectCode, kind] as const,
  },
  structures: {
    list: (level: StructureLevel) => ["structures", "list", level] as const,
    detail: (id: number) => ["structures", "detail", id] as const,
  },
  updater: {
    status: () => ["updater", "status"] as const,
  },
} as const;