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
  /** How many missions were created. */
  created?: number;
  /** How many missions the project already had. */
  existing?: number;
  /** What went wrong, if something did. */
  mutationError: ApiError | null;
  /** The missions are being created. */
  mutationPending: boolean;
  onClose: () => void;
  /** The user wants to see the missions. */
  onGo: () => void;
}

/**
 * The dialog that tells the user the agent missions are being created.
 *
 * It opens as soon as the control is pressed, so the user knows the work
 * has started, and it reports what was made and what was already there.
 * When the creation fails the dialog stays open and says what went
 * wrong — the user is not left wondering where the missions went.
 */
export function CreateAgentMissionsDialog({
  open,
  created,
  existing,
  mutationError,
  mutationPending,
  onClose,
  onGo,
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
        {!mutationPending && created !== undefined && (
          <Alert severity="success">
            {t("crf.agentMissions.done", {
              created,
              existing: existing ?? 0,
            })}
          </Alert>
        )}
        {mutationError && (
          <Alert severity="error" sx={{ mt: 2 }}>
            {errorMessage(mutationError)}
          </Alert>
        )}
      </DialogContent>
      <DialogActions>
        {created === undefined ? (
          <Button onClick={onClose} disabled={mutationPending}>
            {t("common.close")}
          </Button>
        ) : (
          <Button variant="contained" onClick={onGo}>
            {t("crf.agentMissions.go")}
          </Button>
        )}
      </DialogActions>
    </Dialog>
  );
}
