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
 * The client app the desktop registers its tools under.
 *
 * The client app is a plain code on the row, not an entity of its own,
 * so a new client app needs no server release. Today the desktop
 * records every tool it writes under this one.
 */
export const DESKTOP_CLIENT_APP = "aegis-desktop";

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
