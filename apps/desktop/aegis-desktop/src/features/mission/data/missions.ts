import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import {
  api,
  type ApiError,
  type AssigneeDataArg,
  type AssigneeViewResponse,
  type CreateMissionInput,
  type MissionKind,
  type MissionViewResponse,
} from "../../../shared/api";
import { queryKeys } from "../../../shared/query";

/**
 * The kinds of mission the mission crate knows.
 *
 * The mission assignment page is about one kind at a time, and the kind
 * is part of its address — so the address names one of these, or it
 * names nothing the page can show.
 */
export const MISSION_KINDS: readonly MissionKind[] = [
  "crf",
  "sdtm",
  "adam",
  "tfl",
];

/**
 * The kind the address names, when it names one the page knows.
 */
export function missionKindOf(name: string | undefined): MissionKind | null {
  return MISSION_KINDS.find((kind) => kind === name) ?? null;
}

/**
 * List missions for a project. `enabled` is gated on a non-empty
 * `projectCode` so the page doesn't fire an empty-keyed query while
 * the project is still resolving.
 *
 * The list is read again whenever it is entered: the agent staffs the
 * missions from the Rust side, where the desktop's cache cannot be
 * invalidated, so arriving at the page must fetch what the server
 * holds now rather than show what was cached.
 */
export function useListMissionsByProject(
  projectCode: string | null,
  kind: MissionKind,
) {
  return useQuery<MissionViewResponse[], ApiError>({
    queryKey: queryKeys.mission.byProject(projectCode ?? "", kind),
    queryFn: () => api.listMissionsByProject(projectCode!, kind),
    enabled: projectCode != null && projectCode !== "",
    staleTime: 0,
    refetchOnMount: "always",
  });
}

/**
 * Add an assignee to an existing mission. The factory takes the
 * `projectCode` and `kind` so the success handler can invalidate the
 * exact kind-bearing cache key (`queryKeys.mission.byProject`
 * includes `kind` in the tuple — using a kind-less key would miss
 * the real cache entry).
 *
 * The kind is not defaulted: a mission is identified by its project,
 * its kind and its code, so a caller that leaves the kind out would
 * change the wrong missions without saying so.
 */
export function useAddAssignee(
  projectCode: string,
  kind: MissionKind,
) {
  const qc = useQueryClient();
  return useMutation<
    AssigneeViewResponse,
    ApiError,
    { missionId: number; body: AssigneeDataArg }
  >({
    mutationFn: ({ missionId, body }) => api.addAssignee(missionId, body),
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.mission.byProject(projectCode, kind),
      });
    },
  });
}

/**
 * Remove an assignee from a mission. Invalidates the project's
 * kind-bearing mission list — the assignees array on the mission
 * changes, and the next read picks that up.
 */
export function useRemoveAssignee(
  projectCode: string,
  kind: MissionKind,
) {
  const qc = useQueryClient();
  return useMutation<
    void,
    ApiError,
    { missionId: number; assigneeId: number }
  >({
    mutationFn: ({ missionId, assigneeId }) =>
      api.removeAssignee(missionId, assigneeId),
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.mission.byProject(projectCode, kind),
      });
    },
  });
}

/**
 * Create a batch of missions that share one project and one kind.
 *
 * The batch is atomic: either every code lands or none of them does, and
 * a code that is already taken is refused. The project's kind-bearing
 * mission list is invalidated afterwards, so the new missions are read.
 */
export function useBatchCreateMissions(
  projectCode: string,
  kind: MissionKind,
) {
  const qc = useQueryClient();
  return useMutation<MissionViewResponse[], ApiError, string[]>({
    mutationFn: (missionCodes: string[]) =>
      api.batchCreateMissions(projectCode, kind, missionCodes),
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.mission.byProject(projectCode, kind),
      });
    },
  });
}

/**
 * Create a new mission with the first assignee baked in. The drawer
 * uses this when no mission exists yet for a CRF form: the picked
 * user becomes the first assignee on the brand-new mission. On
 * success the project's kind-bearing mission list is invalidated so
 * the table cell re-renders with the new chips.
 */
export function useCreateMission(
  projectCode: string,
  kind: MissionKind,
) {
  const qc = useQueryClient();
  return useMutation<MissionViewResponse, ApiError, CreateMissionInput>({
    mutationFn: (input) => api.createMission(input),
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.mission.byProject(projectCode, kind),
      });
    },
  });
}

/**
 * Remove a mission. Its assignees go with it.
 *
 * The server is the authority on who may remove one: only a leader of
 * the project may.
 */
export function useDeleteMission(
  projectCode: string,
  kind: MissionKind,
) {
  const qc = useQueryClient();
  return useMutation<void, ApiError, number>({
    mutationFn: (missionId: number) => api.deleteMission(missionId),
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.mission.byProject(projectCode, kind),
      });
    },
  });
}