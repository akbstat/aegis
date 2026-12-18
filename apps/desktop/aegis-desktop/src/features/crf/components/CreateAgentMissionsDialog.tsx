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

import { errorMessage } from "../../../shared/api/error";
import type { ApiError } from "../../../shared/api";

interface Props {
  open: boolean;
  /** What went wrong, if something did. */
  mutationError: ApiError | null;
  /** The missions are being created. */
  mutationPending: boolean;
  onClose: () => void;
}

/**
 * The dialog that tells the user the agent missions are being created.
 *
 * It opens as soon as the control is pressed, so the user knows the work
 * has started. It closes by itself once the missions are made — the page
 * then goes to the agent missions, which are what the user came for.
 *
 * When the creation fails the dialog stays open and says what went wrong:
 * the user is not left wondering where the missions went, and can read
 * the failure before they close it.
 */
export function CreateAgentMissionsDialog({
  open,
  mutationError,
  mutationPending,
  onClose,
}: Props) {
  const { t } = useI18n();
  return (
    <Dialog open={open} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>{t("crf.agentMissions.title")}</DialogTitle>
      <DialogContent>
        {mutationPending && (
          <Alert severity="info" icon={<CircularProgress size={16} />}>
            {t("crf.agentMissions.creating")}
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
