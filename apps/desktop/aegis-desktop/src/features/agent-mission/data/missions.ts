import { useQuery } from "@tanstack/react-query";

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
