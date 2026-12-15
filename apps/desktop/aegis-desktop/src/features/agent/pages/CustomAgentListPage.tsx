import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { Box, Typography } from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import type { CustomAgentView } from "../../../shared/api";
import {
  CustomAgentTable,
  DeleteCustomAgentDialog,
  PageBackButton,
} from "../components";
import { useDeleteCustomAgent, useListCustomAgents } from "../data";

/**
 * The custom agents the application holds. Each one's code and what it
 * is for; the tools it may call are chosen on its own page.
 */
export function CustomAgentListPage() {
  const { t } = useI18n();
  const navigate = useNavigate();
  const customAgents = useListCustomAgents();
  const deleteCustomAgent = useDeleteCustomAgent();
  const [confirmDelete, setConfirmDelete] = useState<CustomAgentView | null>(
    null,
  );

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}>
      <Box sx={{ display: "flex", alignItems: "center", gap: 1 }}>
        <PageBackButton onBack={() => navigate({ to: "/agent" })} />
        <Typography variant="h5">{t("agent.customAgent.title")}</Typography>
      </Box>

      <CustomAgentTable
        rows={customAgents.data ?? []}
        loading={customAgents.isLoading}
        error={customAgents.error}
        onRetry={() => void customAgents.refetch()}
        onCreate={() => navigate({ to: "/agent/custom-agents/new" })}
        onEdit={(row) => navigate({ to: "/agent/custom-agents/$code", params: { code: row.code } })}
        onDelete={(row) => setConfirmDelete(row)}
      />

      <DeleteCustomAgentDialog
        open={confirmDelete !== null}
        row={confirmDelete}
        onClose={() => setConfirmDelete(null)}
        onConfirm={(row) =>
          deleteCustomAgent.mutate(row.code, {
            onSuccess: () => setConfirmDelete(null),
          })
        }
        pending={deleteCustomAgent.isPending}
        error={deleteCustomAgent.error}
      />
    </Box>
  );
}
