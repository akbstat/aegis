import {
  Alert,
  Button,
  CircularProgress,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import type { ApiError } from "../../../shared/api";
import { errorMessage } from "../../../shared/api/error";

interface CreateMissionsDialogProps {
  open: boolean;
  /** What went wrong, if something did. */
  mutationError: ApiError | null;
  /** The missions are being made. */
  mutationPending: boolean;
  onClose: () => void;
}

/**
 * The dialog that says the missions are being made.
 *
 * It opens as soon as the reader asks for the mission assignment page
 * and there is a mission to make first, so the reader knows why they
 * are waiting. It closes by itself once the missions are made — the
 * page then goes to the assignment.
 *
 * When the batch fails the dialog stays open and says what went wrong:
 * the reader is not left wondering where the missions went, and can
 * read the failure before they close it.
 */
export function CreateMissionsDialog({
  open,
  mutationError,
  mutationPending,
  onClose,
}: CreateMissionsDialogProps) {
  const { t } = useI18n();
  return (
    <Dialog open={open} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>{t("missionAssignment.creating.title")}</DialogTitle>
      <DialogContent>
        {mutationPending && (
          <Alert severity="info" icon={<CircularProgress size={16} />}>
            {t("missionAssignment.creating.creating")}
          </Alert>
        )}
        {mutationError && (
          <Alert severity="error" sx={{ mt: 2 }}>
            {errorMessage(mutationError)}
          </Alert>
        )}
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose} disabled={mutationPending}>
          {t("common.close")}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
