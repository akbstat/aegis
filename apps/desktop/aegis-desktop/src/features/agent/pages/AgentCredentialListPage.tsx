import { useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { Alert, Box, Typography } from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import type { CreateCredentialInput, CredentialView } from "../../../shared/api";
import { errorMessage } from "../../../shared/api/error";
import {
  useActivateCredential,
  useCreateCredential,
  useDeactivateCredential,
  useDeleteCredential,
  useListCredentials,
  useUpdateCredential,
} from "../data";
import {
  CredentialDrawer,
  CredentialTable,
  DeleteCredentialDialog,
  PageBackButton,
} from "../components";

type DrawerState = { mode: "create" } | { mode: "edit"; row: CredentialView } | null;

/**
 * Agent credential management. Lists the credentials the application
 * holds; who may reach the page is decided by the route guard at
 * `/_authed/_layout/management`, so by the time this component mounts
 * the caller is already `root` or `admin`.
 */
export function AgentCredentialListPage() {
  const { t } = useI18n();
  const navigate = useNavigate();
  const credentials = useListCredentials();
  const createCredential = useCreateCredential();
  const activateCredential = useActivateCredential();
  const deactivateCredential = useDeactivateCredential();
  const updateCredential = useUpdateCredential();
  const deleteCredential = useDeleteCredential();
  const [drawer, setDrawer] = useState<DrawerState>(null);
  const [confirmDelete, setConfirmDelete] = useState<CredentialView | null>(
    null,
  );

  const rows = credentials.data ?? [];
  const hasActiveCredential = rows.some((row) => row.isActive);

  async function handleCreate(input: CreateCredentialInput, useNow: boolean) {
    let created: CredentialView;
    try {
      created = await createCredential.mutateAsync(input);
    } catch {
      return; // the drawer renders createCredential.error
    }
    if (useNow) {
      try {
        await activateCredential.mutateAsync(created.id);
      } catch {
        // The credential exists; only its activation failed. Close the
        // drawer anyway — the row is in the list, with its Activate
        // action, and the page alert reports the failure.
      }
    }
    setDrawer(null);
  }

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}>
      <Box sx={{ display: "flex", alignItems: "center", gap: 1 }}>
        <PageBackButton onBack={() => navigate({ to: "/agent" })} />
        <Typography variant="h5">{t("agent.credential.title")}</Typography>
      </Box>

      {activateCredential.error && (
        <Alert severity="error">
          {t("agent.credential.activateFailed", {
            message: errorMessage(activateCredential.error),
          })}
        </Alert>
      )}

      {deactivateCredential.error && (
        <Alert severity="error">
          {t("agent.credential.deactivateFailed", {
            message: errorMessage(deactivateCredential.error),
          })}
        </Alert>
      )}

      <CredentialTable
        rows={rows}
        loading={credentials.isLoading}
        error={credentials.error}
        onRetry={() => void credentials.refetch()}
        onCreate={() => setDrawer({ mode: "create" })}
        onEdit={(row) => setDrawer({ mode: "edit", row })}
        onActivate={(row) => activateCredential.mutate(row.id)}
        onDeactivate={(row) => deactivateCredential.mutate(row.id)}
        onDelete={(row) => setConfirmDelete(row)}
      />

      {drawer?.mode === "create" && (
        <CredentialDrawer
          open
          mode="create"
          hasActiveCredential={hasActiveCredential}
          onClose={() => setDrawer(null)}
          onCreate={(input, useNow) => void handleCreate(input, useNow)}
          onUpdate={() => {}}
          mutationError={createCredential.error ?? null}
          mutationPending={
            createCredential.isPending || activateCredential.isPending
          }
        />
      )}

      {drawer?.mode === "edit" && (
        <CredentialDrawer
          open
          mode="edit"
          row={drawer.row}
          hasActiveCredential={hasActiveCredential}
          onClose={() => setDrawer(null)}
          onCreate={() => {}}
          onUpdate={(body) =>
            updateCredential.mutate(
              { id: drawer.row.id, body },
              { onSuccess: () => setDrawer(null) },
            )
          }
          mutationError={updateCredential.error ?? null}
          mutationPending={updateCredential.isPending}
        />
      )}

      <DeleteCredentialDialog
        open={confirmDelete !== null}
        row={confirmDelete}
        onClose={() => setConfirmDelete(null)}
        onConfirm={(row) =>
          deleteCredential.mutate(row.id, {
            onSuccess: () => {
              setConfirmDelete(null);
              setDrawer(null);
            },
          })
        }
        pending={deleteCredential.isPending}
        error={deleteCredential.error}
      />
    </Box>
  );
}
