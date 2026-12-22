import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { api } from "../../../shared/api";
import { mockInvoke } from "../../helpers/tauri-mock";

// The invoke payload keys are checked against the Rust command signatures
// by commands::agent::agent_mission::tests::invoke_keys_match_the_documented_shape.
// Tauri v2 resolves each argument by the lower-camel-case of the Rust
// parameter name with no whole-payload fallback, so a flattened `body`
// would only fail at runtime, as "missing required key body".
const MISSION_ID = "11111111-1111-4111-8111-111111111111";
const ATTEMPT_ID = "22222222-2222-4222-8222-222222222222";
const CONVERSATION_ID = "33333333-3333-4333-8333-333333333333";

beforeEach(() => {
  mockInvoke.mockReset();
});

describe("agent mission api wrappers", () => {
  it("listAgentMissionsByProject -> invoke('list_agent_missions_by_project')", async () => {
    mockInvoke.mockResolvedValueOnce([]);
    await api.listAgentMissionsByProject("AK001-002", "crf");
    expect(mockInvoke).toHaveBeenCalledWith("list_agent_missions_by_project", {
      projectCode: "AK001-002",
      kind: "crf",
    });
  });

  it("listAgentMissionsByProject leaves the kind out when there is none", async () => {
    mockInvoke.mockResolvedValueOnce([]);
    await api.listAgentMissionsByProject("AK001-002");
    expect(mockInvoke).toHaveBeenCalledWith("list_agent_missions_by_project", {
      projectCode: "AK001-002",
      kind: undefined,
    });
  });

  it("getAgentMission -> invoke('get_agent_mission', { id })", async () => {
    mockInvoke.mockResolvedValueOnce({});
    await api.getAgentMission(MISSION_ID);
    expect(mockInvoke).toHaveBeenCalledWith("get_agent_mission", {
      id: MISSION_ID,
    });
  });

  it("getAgentMissionByNaturalKey -> invoke('get_agent_mission_by_natural_key')", async () => {
    mockInvoke.mockResolvedValueOnce({});
    await api.getAgentMissionByNaturalKey("AK001-002", "sdtm_spec", "DEMOG");
    expect(mockInvoke).toHaveBeenCalledWith("get_agent_mission_by_natural_key", {
      projectCode: "AK001-002",
      kind: "sdtm_spec",
      missionCode: "DEMOG",
    });
  });

  it("createAgentMission -> invoke('create_agent_mission', { body })", async () => {
    mockInvoke.mockResolvedValueOnce({});
    await api.createAgentMission({
      projectCode: "AK001-002",
      missionKind: "crf",
      missionCode: "DEMOG",
    });
    expect(mockInvoke).toHaveBeenCalledWith("create_agent_mission", {
      body: {
        projectCode: "AK001-002",
        missionKind: "crf",
        missionCode: "DEMOG",
      },
    });
  });

  it("batchCreateAgentMissions -> invoke('batch_create_agent_missions', { body })", async () => {
    mockInvoke.mockResolvedValueOnce([]);
    await api.batchCreateAgentMissions({
      projectCode: "AK001-002",
      missionKind: "crf",
      missionCodes: ["DEMOG", "AE"],
    });
    expect(mockInvoke).toHaveBeenCalledWith("batch_create_agent_missions", {
      body: {
        projectCode: "AK001-002",
        missionKind: "crf",
        missionCodes: ["DEMOG", "AE"],
      },
    });
  });

  it("updateAgentMissionSummary -> invoke('update_agent_mission_summary')", async () => {
    mockInvoke.mockResolvedValueOnce({});
    await api.updateAgentMissionSummary(MISSION_ID, {
      missionSummary: "crf-annotator: I annotated the form.",
    });
    expect(mockInvoke).toHaveBeenCalledWith("update_agent_mission_summary", {
      id: MISSION_ID,
      body: { missionSummary: "crf-annotator: I annotated the form." },
    });
  });

  it("deleteAgentMission -> invoke('delete_agent_mission', { id })", async () => {
    mockInvoke.mockResolvedValueOnce(undefined);
    await api.deleteAgentMission(MISSION_ID);
    expect(mockInvoke).toHaveBeenCalledWith("delete_agent_mission", {
      id: MISSION_ID,
    });
  });

  it("createAgentMissionAttempt -> invoke('create_agent_mission_attempt')", async () => {
    mockInvoke.mockResolvedValueOnce({});
    await api.createAgentMissionAttempt(MISSION_ID, {
      owner: "system",
      customAgentCode: "crf-annotator",
      conversationId: CONVERSATION_ID,
    });
    expect(mockInvoke).toHaveBeenCalledWith("create_agent_mission_attempt", {
      agentMissionId: MISSION_ID,
      body: {
        owner: "system",
        customAgentCode: "crf-annotator",
        conversationId: CONVERSATION_ID,
      },
    });
  });

  it("listAgentMissionAttempts -> invoke('list_agent_mission_attempts')", async () => {
    mockInvoke.mockResolvedValueOnce([]);
    await api.listAgentMissionAttempts(MISSION_ID);
    expect(mockInvoke).toHaveBeenCalledWith("list_agent_mission_attempts", {
      agentMissionId: MISSION_ID,
    });
  });

  it("getAgentMissionAttempt -> invoke('get_agent_mission_attempt')", async () => {
    mockInvoke.mockResolvedValueOnce({});
    await api.getAgentMissionAttempt(ATTEMPT_ID);
    expect(mockInvoke).toHaveBeenCalledWith("get_agent_mission_attempt", {
      attemptId: ATTEMPT_ID,
    });
  });

  it("deleteAgentMissionAttempt -> invoke('delete_agent_mission_attempt')", async () => {
    mockInvoke.mockResolvedValueOnce(undefined);
    await api.deleteAgentMissionAttempt(ATTEMPT_ID);
    expect(mockInvoke).toHaveBeenCalledWith("delete_agent_mission_attempt", {
      attemptId: ATTEMPT_ID,
    });
  });
});
