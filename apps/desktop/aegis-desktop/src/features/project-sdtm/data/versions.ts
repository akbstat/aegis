import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import {
  api,
  type ApiError,
  type ProjectSdtmVersionView,
} from "../../../shared/api";
import { queryKeys } from "../../../shared/query/keys";

/**
 * List the SDTM versions of one project.
 *
 * `enabled` is gated on a non-empty `projectCode` so the page doesn't
 * fire an empty-keyed query while the project is still resolving.
 */
export function useListProjectSdtmVersions(projectCode: string | null) {
  return useQuery<ProjectSdtmVersionView[], ApiError>({
    queryKey: queryKeys.projectSdtm.versionsByProject(projectCode ?? ""),
    queryFn: () => api.listProjectSdtmVersions(projectCode!),
    enabled: projectCode != null && projectCode !== "",
  });
}

/**
 * Create a version for a project.
 *
 * The factory takes the project code so the success handler can
 * invalidate the exact cache entry the list page reads. The created
 * version carries its own id, but the *list* is keyed by project code —
 * invalidating by id would miss it.
 */
export function useCreateProjectSdtmVersion(projectCode: string) {
  const qc = useQueryClient();
  return useMutation<
    ProjectSdtmVersionView,
    ApiError,
    { versionName: string }
  >({
    mutationFn: ({ versionName }) =>
      api.createProjectSdtmVersion(projectCode, versionName),
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.projectSdtm.versionsByProject(projectCode),
      });
    },
  });
}
