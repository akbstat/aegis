import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import {
  api,
  type AgentMissionAttemptViewResponse,
  type AgentMissionKind,
  type AgentMissionRow,
  type ApiError,
} from "../../../shared/api";
import { queryKeys } from "../../../shared/query";

/**
 * The agent missions of a project and a kind, with the state of each.
 *
 * The state is read by the desktop: it knows what the controller is
 * working on, and it reads the summary the missions carry — the wording
 * of a summary is the desktop's own, so the desktop is the one that reads
 * it.
 */
export function useAgentMissions(projectCode: string, kind: AgentMissionKind) {
  return useQuery<AgentMissionRow[], ApiError>({
    queryKey: queryKeys.agentMission.list(projectCode, kind),
    queryFn: () => api.listAgentMissions(projectCode, kind),
    // The work carries on in the desktop whether or not the page is
    // open, so the list is read again while the page is watched.
    refetchInterval: 2000,
  });
}

/**
 * The attempts made on one agent mission.
 *
 * The attempt names the conversation the work happened in, so the
 * mission's conversation is found by asking about the mission that is
 * selected — and only about that one. The list of the missions is not
 * read this way, so the page stays quick however many forms the project
 * has.
 */
export function useAgentMissionAttempts(agentMissionId: string | null) {
  return useQuery<AgentMissionAttemptViewResponse[], ApiError>({
    queryKey: queryKeys.agentMission.attempts(agentMissionId),
    queryFn: () => api.listAgentMissionAttempts(agentMissionId ?? ""),
    enabled: agentMissionId != null,
    // The work carries on while the page is watched, and the attempt
    // appears while it is still running.
    refetchInterval: 2000,
  });
}

/**
 * Start one mission: put it in the controller's queue.
 *
 * The mission runs when the controller reaches it. The list is read again
 * afterwards, so the mission reads as queued straight away.
 */
export function useStartAgentMission(projectCode: string, kind: AgentMissionKind) {
  const qc = useQueryClient();
  return useMutation<void, ApiError, string>({
    mutationFn: (agentMissionId: string) => api.startAgentMission(agentMissionId),
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.agentMission.list(projectCode, kind),
      });
    },
  });
}

/**
 * Interrupt the mission that is running.
 *
 * The mission is dropped: it leaves nothing behind, and the next mission
 * in the queue starts.
 */
export function useInterruptAgentMission(projectCode: string, kind: AgentMissionKind) {
  const qc = useQueryClient();
  return useMutation<boolean, ApiError, string>({
    mutationFn: (agentMissionId: string) => api.interruptAgentMission(agentMissionId),
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.agentMission.list(projectCode, kind),
      });
    },
  });
}

/**
 * Stop the run: the mission that is working is stopped, and the queue is
 * emptied.
 *
 * This is not a pause — what was waiting is dropped, so nothing else
 * starts behind the user's back.
 */
export function useStopAgentMissions(projectCode: string, kind: AgentMissionKind) {
  const qc = useQueryClient();
  return useMutation<void, ApiError, void>({
    mutationFn: () => api.stopAgentMissions(),
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.agentMission.list(projectCode, kind),
      });
    },
  });
}

/**
 * Start every mission of the project and the kind that has not been
 * started.
 *
 * The command answers with how many missions it started.
 */
export function useStartAgentMissions(projectCode: string, kind: AgentMissionKind) {
  const qc = useQueryClient();
  return useMutation<number, ApiError, void>({
    mutationFn: () => api.startAgentMissions(projectCode, kind),
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.agentMission.list(projectCode, kind),
      });
    },
  });
}
