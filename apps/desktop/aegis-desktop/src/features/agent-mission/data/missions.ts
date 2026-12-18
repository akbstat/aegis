import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import { toChatMessages, type ChatMessage } from "../../agent";

import {
  api,
  type AgentMissionView,
  type ApiError,
  type MissionKind,
} from "../../../shared/api";
import { queryKeys } from "../../../shared/query";

/**
 * The agent missions of a project and a kind, with the state of each.
 *
 * The state is read by the desktop: it knows what the controller is
 * working on, and it reads the notes the missions carry — the wording of
 * a note is the desktop's own, so the desktop is the one that reads it.
 */
export function useAgentMissions(projectCode: string, kind: MissionKind) {
  return useQuery<AgentMissionView[], ApiError>({
    queryKey: queryKeys.agentMission.list(projectCode, kind),
    queryFn: () => api.listAgentMissions(projectCode, kind),
    // The work carries on in the desktop whether or not the page is
    // open, so the list is read again while the page is watched.
    refetchInterval: 2000,
  });
}

/**
 * The conversation the agent had about a mission.
 *
 * The conversation is the agent's record of what it did, and it is read
 * as the transcript the chat surface renders — the same turns, the same
 * reasoning, the same tool calls. It is read only: the mission's
 * conversation is the agent's, and the page does not extend it.
 */
export function useAgentMissionConversation(conversationId?: string | null) {
  return useQuery<ChatMessage[], ApiError>({
    queryKey: queryKeys.agentMission.conversation(conversationId ?? ""),
    queryFn: async () => {
      const conversation = await api.getAgentConversation(conversationId!);
      return toChatMessages(conversation);
    },
    enabled: conversationId != null && conversationId !== "",
  });
}

/**
 * Start one mission: put it in the controller's queue.
 *
 * The mission runs when the controller reaches it. The list is read again
 * afterwards, so the mission reads as queued straight away.
 */
export function useStartAgentMission(projectCode: string, kind: MissionKind) {
  const qc = useQueryClient();
  return useMutation<void, ApiError, number>({
    mutationFn: (missionId: number) => api.startAgentMission(missionId),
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
 * The mission is dropped: it leaves no note, and the next mission in the
 * queue starts.
 */
export function useInterruptAgentMission(projectCode: string, kind: MissionKind) {
  const qc = useQueryClient();
  return useMutation<boolean, ApiError, number>({
    mutationFn: (missionId: number) => api.interruptAgentMission(missionId),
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
export function useStopAgentMissions(projectCode: string, kind: MissionKind) {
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
export function useStartAgentMissions(projectCode: string, kind: MissionKind) {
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
