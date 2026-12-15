import { useEffect, useRef } from "react";
import { useNavigate } from "@tanstack/react-router";
import { Box, CircularProgress, Typography } from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import { CustomAgentForm } from "../components";
import {
  useCreateCustomAgent,
  useCustomAgent,
  useListRegisteredTools,
  useUpdateCustomAgent,
} from "../data";

export interface CustomAgentEditPageProps {
  mode: "create" | "edit";
  /** The custom agent's code. Required when modifying one. */
  code?: string;
}

/**
 * The page that records a custom agent and the one that corrects it.
 *
 * The code is the custom agent's only identity and it does not change,
 * so it is shown and not changeable when one is being modified. The
 * tools the agent may call are chosen on the general tab, from the whole
 * register — and a name the register holds no row for is kept, so that
 * saving a custom agent does not quietly drop it.
 */
export function CustomAgentEditPage({ mode, code }: CustomAgentEditPageProps) {
  const { t } = useI18n();
  const navigate = useNavigate();

  const agent = useCustomAgent(mode === "edit" ? (code ?? null) : null);
  const registeredTools = useListRegisteredTools();
  const createCustomAgent = useCreateCustomAgent();
  const updateCustomAgent = useUpdateCustomAgent();

  // The ref keeps StrictMode's double-invoked effect from firing the
  // read twice for the same custom agent.
  const lookedUpCode = useRef<string | null>(null);
  useEffect(() => {
    if (mode !== "edit" || !code) return;
    if (lookedUpCode.current === code) return;
    lookedUpCode.current = code;
    void agent.refetch();
  }, [mode, code, agent]);

  const ready =
    mode === "create"
      ? !registeredTools.isLoading
      : !agent.isLoading && !registeredTools.isLoading;

  function goBack() {
    navigate({ to: "/agent/custom-agents" });
  }

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}>
      <Typography variant="h5">
        {mode === "create"
          ? t("agent.customAgent.create.title")
          : t("agent.customAgent.edit.title")}
      </Typography>

      {!ready ? (
        <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
          <CircularProgress />
        </Box>
      ) : (
        <CustomAgentForm
          mode={mode}
          row={agent.data ?? null}
          registeredTools={registeredTools.data ?? []}
          mutationError={
            (mode === "create"
              ? createCustomAgent.error
              : updateCustomAgent.error) ?? null
          }
          mutationPending={
            mode === "create"
              ? createCustomAgent.isPending
              : updateCustomAgent.isPending
          }
          onCancel={goBack}
          onSubmit={(values) => {
            if (mode === "create") {
              createCustomAgent.mutate(
                {
                  code: values.code,
                  description: values.description,
                  preamble: values.preamble,
                  tools: values.tools,
                },
                { onSuccess: goBack },
              );
              return;
            }
            if (!code) return;
            updateCustomAgent.mutate(
              {
                code,
                body: {
                  description: values.description,
                  preamble: values.preamble,
                  tools: values.tools,
                },
              },
              { onSuccess: goBack },
            );
          }}
        />
      )}
    </Box>
  );
}
