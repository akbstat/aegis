import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import {
  api,
  type ApiError,
  type CreateCustomAgentInput,
  type CustomAgentView,
  type UpdateCustomAgentBody,
} from "../../../shared/api";
import { queryKeys } from "../../../shared/query";

/**
 * Every custom agent the application holds.
 */
export function useListCustomAgents() {
  return useQuery<CustomAgentView[], ApiError>({
    queryKey: queryKeys.agent.customAgents(),
    queryFn: () => api.listAgentCustomAgents(),
  });
}

/**
 * One custom agent, by its code. Manual-trigger like `useCredential`:
 * the form drives the read with `refetch()`, so the custom agent is
 * fetched once, when the form opens. `staleTime: 0` keeps the read
 * fresh.
 */
export function useCustomAgent(code: string | null) {
  return useQuery<CustomAgentView, ApiError>({
    // The key is built by the factory, like every other. A blank code
    // stands for "there is no custom agent yet": no custom agent's code
    // is blank, so the placeholder cannot collide with a real one, and
    // the query is disabled until the form asks for it.
    queryKey: queryKeys.agent.customAgent(code ?? ""),
    queryFn: () => {
      if (code === null) throw new Error("useCustomAgent disabled");
      return api.getAgentCustomAgent(code);
    },
    enabled: false,
    staleTime: 0,
  });
}

export function useCreateCustomAgent() {
  const qc = useQueryClient();
  return useMutation<CustomAgentView, ApiError, CreateCustomAgentInput>({
    mutationFn: (input) => api.createAgentCustomAgent(input),
    onSuccess: () =>
      qc.invalidateQueries({ queryKey: queryKeys.agent.customAgents() }),
  });
}

export function useUpdateCustomAgent() {
  const qc = useQueryClient();
  return useMutation<
    CustomAgentView,
    ApiError,
    { code: string; body: UpdateCustomAgentBody }
  >({
    mutationFn: ({ code, body }) => api.updateAgentCustomAgent(code, body),
    onSuccess: (_data, vars) => {
      qc.invalidateQueries({ queryKey: queryKeys.agent.customAgents() });
      qc.invalidateQueries({ queryKey: queryKeys.agent.customAgent(vars.code) });
    },
  });
}

export function useDeleteCustomAgent() {
  const qc = useQueryClient();
  return useMutation<void, ApiError, string>({
    mutationFn: (code) => api.deleteAgentCustomAgent(code),
    onSuccess: (_data, code) => {
      qc.invalidateQueries({ queryKey: queryKeys.agent.customAgents() });
      qc.removeQueries({ queryKey: queryKeys.agent.customAgent(code) });
    },
  });
}
