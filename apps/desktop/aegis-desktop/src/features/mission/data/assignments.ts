import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import {
  api,
  type AgentMissionAttemptViewResponse,
  type AgentMissionViewResponse,
  type ApiError,
  type MissionKind,
} from "../../../shared/api";
import { queryKeys } from "../../../shared/query";
import { toApiError } from "../../../shared/api/error";

/**
 * The custom agent that staffs a project's missions.
 *
 * The code names the custom agent and nothing else does, so it is
 * written once here. The custom agent itself is the administrator's to
 * configure — this is only the code the drawer looks for.
 */
export const ASSIGNMENT_AGENT = "mission-assignor";

/**
 * The owner of the assignment's attempt.
 *
 * The staffing is the application's work, done at a leader's request,
 * so the attempt is owned by the application — the same owner the agent
 * mission controller records its runs under.
 */
export const ASSIGNMENT_OWNER = "system";

/**
 * The assignment's agent mission.
 *
 * The assignment is recorded as an agent mission of the assignment
 * kind. It is named by its project, its kind and its code, and its code
 * is the kind of mission the assignment is about — so the assignment
 * about a project's CRF missions is the one named "crf".
 */
export function useAssignmentAgentMission(
  projectCode: string,
  kind: MissionKind,
  enabled: boolean,
) {
  return useQuery<AgentMissionViewResponse, ApiError>({
    queryKey: queryKeys.agentMission.assignment(projectCode, kind),
    queryFn: () =>
      api.getAgentMissionByNaturalKey(projectCode, "assignment", kind),
    enabled,
    retry: false,
  });
}

/**
 * The attempts made on the assignment's agent mission.
 *
 * The attempt names the conversation the work happened in, so that is
 * where the assignment's conversation is found.
 */
export function useAssignmentAttempts(
  agentMissionId: string | null,
  enabled: boolean,
) {
  return useQuery<AgentMissionAttemptViewResponse[], ApiError>({
    queryKey: queryKeys.agentMission.attempts(agentMissionId),
    queryFn: () => api.listAgentMissionAttempts(agentMissionId ?? ""),
    enabled: enabled && agentMissionId != null,
    retry: false,
  });
}

/**
 * Record the assignment's conversation.
 *
 * The conversation is recorded on the assignment's agent mission, and
 * the conversation's id on an attempt of it — the attempt is where a
 * conversation hangs off an agent mission.
 *
 * The agent mission is made when it is not there yet: it is named by
 * the three things that name it, and one assignment belongs to one
 * project and one kind.
 *
 * The attempt is read again once it is made: the attempts are how the
 * conversation is found, so a drawer that has already read them — and
 * read them as empty — must read them again, or the conversation is
 * lost and the next visit starts a second one.
 */
export function useRecordAssignment(projectCode: string, kind: MissionKind) {
  const qc = useQueryClient();
  return useMutation<string, ApiError, string>({
    mutationFn: async (conversationId: string) => {
      const agentMissionId = await ensureTheAssignmentAgentMission(
        projectCode,
        kind,
      );
      await api.createAgentMissionAttempt(agentMissionId, {
        owner: ASSIGNMENT_OWNER,
        customAgentCode: ASSIGNMENT_AGENT,
        conversationId,
      });
      return agentMissionId;
    },
    onSuccess: (agentMissionId) => {
      void qc.invalidateQueries({
        queryKey: queryKeys.agentMission.assignment(projectCode, kind),
      });
      void qc.invalidateQueries({
        queryKey: queryKeys.agentMission.attempts(agentMissionId),
      });
    },
  });
}

/**
 * The assignment's agent mission, made when it is not there yet.
 *
 * The agent mission is named by its project, its kind and its code, so
 * it is looked up before it is made: one assignment belongs to one
 * project and one kind, and a second one would be refused.
 */
async function ensureTheAssignmentAgentMission(
  projectCode: string,
  kind: MissionKind,
): Promise<string> {
  try {
    const existing = await api.getAgentMissionByNaturalKey(
      projectCode,
      "assignment",
      kind,
    );
    return existing.id;
  } catch (error) {
    if (!isNotFound(error)) throw error;
  }

  const created = await api.createAgentMission({
    projectCode,
    missionKind: "assignment",
    missionCode: kind,
  });
  return created.id;
}

/**
 * Whether the server said the thing is not there.
 *
 * The assignment may not have been made yet, and that is not a
 * failure: it is the ordinary state of a project nobody has staffed
 * with the agent.
 */
export function isNotFound(error: unknown): boolean {
  const apiError = toApiError(error);
  return apiError.kind === "http" && apiError.status === 404;
}
