import { useEffect, useRef } from "react";
import { useNavigate } from "@tanstack/react-router";
import { Alert, Box, CircularProgress, Typography } from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import { errorMessage } from "../../../shared/api/error";
import { CustomAgentForm, PageBackButton } from "../components";
import {
  useCreateCustomAgent,
  useCustomAgent,
  useListRegisteredTools,
  useLocalAgentTools,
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
  const localTools = useLocalAgentTools();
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

  // The form is the custom agent's own facts, so it waits for them. The
  // read is manual, so "waiting" means waiting for the answer rather
  // than for a fetch to start.
  const waitingForTheAgent =
    mode === "edit" && agent.data === undefined && !agent.isError;
  const ready =
    !waitingForTheAgent &&
    !registeredTools.isLoading &&
    !registeredTools.isError;

  function goBack() {
    navigate({ to: "/agent/custom-agents" });
  }

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}>
      <Box sx={{ display: "flex", alignItems: "center", gap: 1 }}>
        <PageBackButton onBack={() => navigate({ to: "/agent/custom-agents" })} />
        <Typography variant="h5">
          {mode === "create"
            ? t("agent.customAgent.create.title")
            : t("agent.customAgent.edit.title")}
        </Typography>
      </Box>

      {agent.isError && (
        <Alert severity="error">
          {t("agent.customAgent.loadFailed", {
            message: errorMessage(agent.error),
          })}
        </Alert>
      )}

      {registeredTools.isError && (
        <Alert severity="error">
          {t("agent.registeredTool.loadFailed", {
            message: errorMessage(registeredTools.error),
          })}
        </Alert>
      )}

      {!ready ? (
        <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
          <CircularProgress />
        </Box>
      ) : (
        <CustomAgentForm
          mode={mode}
          row={agent.data ?? null}
          registeredTools={registeredTools.data ?? []}
          implementedCodes={(localTools.data ?? []).map((tool) => tool.code)}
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
