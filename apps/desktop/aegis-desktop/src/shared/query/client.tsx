import {
  QueryClient,
  QueryClientProvider,
} from "@tanstack/react-query";
import { ReactQueryDevtools } from "@tanstack/react-query-devtools";
import React from "react";

// Default options rationale:
// - `staleTime: Infinity`: Tauri calls hit a local sidecar. There is no
//   network to mask, and no background refetch to keep the devtools
//   quiet. The cache is authoritative until a write invalidates it —
//   the desktop's own writes do, and a query that must be re-read when
//   it is entered says so with `refetchOnMount: "always"` (the CRF form
//   detail does, because the agent writes annotations from the Rust
//   side, where there is no cache to invalidate).
// - `retry: false`: sidecar failures are real bugs, not transient. Bail.
// - `refetchOnWindowFocus / refetchOnReconnect: false`: same reasoning.
// Per-query overrides live in the hook files (e.g. `bootstrap.ts` pins
// `staleTime: 0` for health/login-status probes).
export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: Infinity,
      retry: false,
      refetchOnWindowFocus: false,
      refetchOnReconnect: false,
    },
    mutations: { retry: false },
  },
});

export function QueryProvider({ children }: { children: React.ReactNode }) {
  return (
    <QueryClientProvider client={queryClient}>
      {children}
      {import.meta.env.DEV && (
        <ReactQueryDevtools initialIsOpen={false} buttonPosition="bottom-left" />
      )}
    </QueryClientProvider>
  );
}