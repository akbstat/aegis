import { useQuery } from "@tanstack/react-query";

import { api, type ApiError, type LocalAgentTool } from "../../../shared/api";
import { queryKeys } from "../../../shared/query";

/**
 * The tools this build of the desktop implements.
 *
 * The list is the desktop's own catalogue and it never changes while the
 * application runs, so it is read once and kept. It is not a server
 * request: the command reads the desktop's own code.
 */
export function useLocalAgentTools() {
  return useQuery<LocalAgentTool[], ApiError>({
    queryKey: queryKeys.agent.localTools(),
    queryFn: () => api.listLocalAgentTools(),
    staleTime: Infinity,
  });
}
