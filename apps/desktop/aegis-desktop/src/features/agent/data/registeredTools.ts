import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import {
  api,
  type ApiError,
  type CreateRegisteredToolInput,
  type RegisteredToolView,
  type UpdateRegisteredToolBody,
} from "../../../shared/api";
import { queryKeys } from "../../../shared/query";

/**
 * Every registered tool the application holds.
 */
export function useListRegisteredTools() {
  return useQuery<RegisteredToolView[], ApiError>({
    queryKey: queryKeys.agent.registeredTools(),
    queryFn: () => api.listAgentRegisteredTools(),
  });
}

export function useCreateRegisteredTool() {
  const qc = useQueryClient();
  return useMutation<RegisteredToolView, ApiError, CreateRegisteredToolInput>({
    mutationFn: (input) => api.createAgentRegisteredTool(input),
    onSuccess: () =>
      qc.invalidateQueries({ queryKey: queryKeys.agent.registeredTools() }),
  });
}

export function useUpdateRegisteredTool() {
  const qc = useQueryClient();
  return useMutation<
    RegisteredToolView,
    ApiError,
    { code: string; body: UpdateRegisteredToolBody }
  >({
    mutationFn: ({ code, body }) => api.updateAgentRegisteredTool(code, body),
    onSuccess: (_data, vars) => {
      qc.invalidateQueries({ queryKey: queryKeys.agent.registeredTools() });
      qc.invalidateQueries({
        queryKey: queryKeys.agent.registeredTool(vars.code),
      });
    },
  });
}

export function useDeleteRegisteredTool() {
  const qc = useQueryClient();
  return useMutation<void, ApiError, string>({
    mutationFn: (code) => api.deleteAgentRegisteredTool(code),
    onSuccess: (_data, code) => {
      qc.invalidateQueries({ queryKey: queryKeys.agent.registeredTools() });
      qc.removeQueries({ queryKey: queryKeys.agent.registeredTool(code) });
    },
  });
}
