import {
  Button,
  Dialog,
  DialogActions,
  DialogContent,
  DialogContentText,
  DialogTitle,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import { errorMessage } from "../../../shared/api/error";
import type { CustomAgentView } from "../../../shared/api";

export interface DeleteCustomAgentDialogProps {
  open: boolean;
  row: CustomAgentView | null;
  onClose: () => void;
  onConfirm: (row: CustomAgentView) => void;
  pending: boolean;
  error: unknown;
}

/**
 * The confirmation that removes a custom agent. It names the custom
 * agent, because the code is the only thing that names it.
 */
export function DeleteCustomAgentDialog({
  open,
  row,
  onClose,
  onConfirm,
  pending,
  error,
}: DeleteCustomAgentDialogProps) {
  const { t } = useI18n();
  return (
    <Dialog open={open} onClose={onClose}>
      <DialogTitle>{t("agent.customAgent.delete.title")}</DialogTitle>
      <DialogContent>
        <DialogContentText>
          {t("agent.customAgent.delete.confirm", { code: row?.code ?? "" })}
        </DialogContentText>
        {Boolean(error) && (
          <DialogContentText sx={{ mt: 2, color: "error.main" }}>
            {t("agent.customAgent.delete.failed", {
              message: errorMessage(error),
            })}
          </DialogContentText>
        )}
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose} disabled={pending}>
          {t("common.cancel")}
        </Button>
        <Button
          color="error"
          onClick={() => row && onConfirm(row)}
          disabled={pending || !row}
        >
          {t("common.confirm")}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
