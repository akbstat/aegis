import {
  Alert,
  Button,
  Dialog,
  DialogActions,
  DialogContent,
  DialogContentText,
  DialogTitle,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import type { ApiError } from "../../../shared/api";
import { errorMessage } from "../../../shared/api/error";

interface DeleteMissionDialogProps {
  open: boolean;
  /** Whether the reader may remove a mission. */
  canMutate: boolean;
  /** The code of the mission to be removed; `null` closes the dialog. */
  missionCode: string | null;
  onClose: () => void;
  onConfirm: () => void;
  mutationError: ApiError | null;
  mutationPending: boolean;
}

/**
 * The dialog that removes a mission.
 *
 * It is the one control on the page that throws work away, so it asks
 * first and names the mission it is about.
 *
 * Only a leader of the project may remove a mission, so the button is
 * disabled for anybody else.
 */
export function DeleteMissionDialog({
  open,
  canMutate,
  missionCode,
  onClose,
  onConfirm,
  mutationError,
  mutationPending,
}: DeleteMissionDialogProps) {
  const { t } = useI18n();

  return (
    <Dialog open={open} onClose={onClose} fullWidth maxWidth="xs">
      <DialogTitle>{t("missionAssignment.delete.title")}</DialogTitle>
      <DialogContent>
        {mutationError && (
          <Alert severity="error" sx={{ mb: 2 }}>
            {errorMessage(mutationError)}
          </Alert>
        )}
        <DialogContentText>
          {t("missionAssignment.delete.message", { code: missionCode ?? "" })}
        </DialogContentText>
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose}>{t("common.close")}</Button>
        <Button
          variant="contained"
          color="error"
          disabled={!canMutate || mutationPending}
          onClick={onConfirm}
        >
          {t("missionAssignment.delete.submit")}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
