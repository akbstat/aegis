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
import type { RegisteredToolView } from "../../../shared/api";

export interface DeleteRegisteredToolDialogProps {
  open: boolean;
  row: RegisteredToolView | null;
  onClose: () => void;
  onConfirm: (row: RegisteredToolView) => void;
  pending: boolean;
  error: unknown;
}

/**
 * The confirmation that removes a registered tool. It names the tool by
 * its code, which is the only thing that names it.
 */
export function DeleteRegisteredToolDialog({
  open,
  row,
  onClose,
  onConfirm,
  pending,
  error,
}: DeleteRegisteredToolDialogProps) {
  const { t } = useI18n();
  return (
    <Dialog open={open} onClose={onClose}>
      <DialogTitle>{t("agent.registeredTool.delete.title")}</DialogTitle>
      <DialogContent>
        <DialogContentText>
          {t("agent.registeredTool.delete.confirm", {
            code: row?.code ?? "",
          })}
        </DialogContentText>
        {Boolean(error) && (
          <DialogContentText sx={{ mt: 2, color: "error.main" }}>
            {t("agent.registeredTool.delete.failed", {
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
