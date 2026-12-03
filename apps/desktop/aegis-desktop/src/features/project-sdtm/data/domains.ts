import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import {
  api,
  type ApiError,
  type CreateProjectSdtmDomainInput,
  type ProjectSdtmDomainView,
} from "../../../shared/api";
import { queryKeys } from "../../../shared/query/keys";

/**
 * List the domains of one SDTM project version.
 *
 * The server returns them in `id ASC` (creation) order; the page
 * sorts by domain code for display.
 */
export function useListProjectSdtmDomains(versionId: number | null) {
  return useQuery<ProjectSdtmDomainView[], ApiError>({
    queryKey: queryKeys.projectSdtm.domainsByVersion(versionId ?? 0),
    queryFn: () => api.listProjectSdtmDomainsByVersion(versionId!),
    enabled: versionId != null && versionId > 0,
  });
}

/**
 * Create a domain inside a version.
 *
 * The created domain carries its own `sdtmProjectVersionId`, so the
 * success handler invalidates that version's domain list.
 */
export function useCreateProjectSdtmDomain() {
  const qc = useQueryClient();
  return useMutation<ProjectSdtmDomainView, ApiError, CreateProjectSdtmDomainInput>(
    {
      mutationFn: (input) => api.createProjectSdtmDomain(input),
      onSuccess: (created) => {
        void qc.invalidateQueries({
          queryKey: queryKeys.projectSdtm.domainsByVersion(
            created.sdtmProjectVersionId,
          ),
        });
      },
    },
  );
}

/**
 * Delete a domain.
 *
 * The delete endpoint answers `204 No Content`, so the response
 * carries no version id — the caller supplies it so the right domain
 * list can be invalidated.
 */
export function useDeleteProjectSdtmDomain() {
  const qc = useQueryClient();
  return useMutation<void, ApiError, { id: number; versionId: number }>({
    mutationFn: ({ id }) => api.deleteProjectSdtmDomain(id),
    onSuccess: (_void, vars) => {
      void qc.invalidateQueries({
        queryKey: queryKeys.projectSdtm.domainsByVersion(vars.versionId),
      });
    },
  });
}
