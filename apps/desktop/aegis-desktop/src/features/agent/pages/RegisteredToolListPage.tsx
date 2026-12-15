import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { Box, Typography } from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import type { RegisteredToolView } from "../../../shared/api";
import {
  DeleteRegisteredToolDialog,
  PageBackButton,
  RegisteredToolDrawer,
  RegisteredToolTable,
} from "../components";
import {
  DESKTOP_CLIENT_APP,
  useCreateRegisteredTool,
  useDeleteRegisteredTool,
  useListRegisteredTools,
  useLocalAgentTools,
  useUpdateRegisteredTool,
} from "../data";

type DrawerState = { mode: "create" } | { mode: "edit"; row: RegisteredToolView };

/**
 * The register of registered tools: what the application says it has.
 *
 * The register is filled in by hand — the desktop never registers a
 * tool with the server — so the codes this build implements are offered
 * as suggestions, and the rows that match one are marked.
 */
export function RegisteredToolListPage() {
  const { t } = useI18n();
  const navigate = useNavigate();
  const registeredTools = useListRegisteredTools();
  const localTools = useLocalAgentTools();
  const createRegisteredTool = useCreateRegisteredTool();
  const updateRegisteredTool = useUpdateRegisteredTool();
  const deleteRegisteredTool = useDeleteRegisteredTool();

  const [drawer, setDrawer] = useState<DrawerState | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<RegisteredToolView | null>(
    null,
  );

  const implementedCodes = (localTools.data ?? []).map((tool) => tool.code);

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}>
      <Box sx={{ display: "flex", alignItems: "center", gap: 1 }}>
        <PageBackButton onBack={() => navigate({ to: "/agent" })} />
        <Typography variant="h5">{t("agent.registeredTool.title")}</Typography>
      </Box>

      <RegisteredToolTable
        rows={registeredTools.data ?? []}
        loading={registeredTools.isLoading}
        error={registeredTools.error}
        onRetry={() => void registeredTools.refetch()}
        onCreate={() => setDrawer({ mode: "create" })}
        onEdit={(row) => setDrawer({ mode: "edit", row })}
        onDelete={(row) => setConfirmDelete(row)}
        implementedCodes={implementedCodes}
      />

      {drawer && (
        <RegisteredToolDrawer
          open
          mode={drawer.mode}
          row={drawer.mode === "edit" ? drawer.row : null}
          localTools={localTools.data ?? []}
          onClose={() => setDrawer(null)}
          onCreate={(input) =>
            createRegisteredTool.mutate(
              { ...input, client: DESKTOP_CLIENT_APP },
              { onSuccess: () => setDrawer(null) },
            )
          }
          onUpdate={(body) => {
            if (drawer.mode !== "edit") return;
            updateRegisteredTool.mutate(
              { code: drawer.row.code, body },
              { onSuccess: () => setDrawer(null) },
            );
          }}
          mutationError={
            (drawer.mode === "create"
              ? createRegisteredTool.error
              : updateRegisteredTool.error) ?? null
          }
          mutationPending={
            drawer.mode === "create"
              ? createRegisteredTool.isPending
              : updateRegisteredTool.isPending
          }
        />
      )}

      <DeleteRegisteredToolDialog
        open={confirmDelete !== null}
        row={confirmDelete}
        onClose={() => setConfirmDelete(null)}
        onConfirm={(row) =>
          deleteRegisteredTool.mutate(row.code, {
            onSuccess: () => setConfirmDelete(null),
          })
        }
        pending={deleteRegisteredTool.isPending}
        error={deleteRegisteredTool.error}
      />
    </Box>
  );
}
