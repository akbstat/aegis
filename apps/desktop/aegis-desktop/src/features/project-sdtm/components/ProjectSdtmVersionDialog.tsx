import { useEffect, useState } from "react";
import {
  Alert,
  Button,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  TextField,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import { errorMessage } from "../../../shared/api/error";
import type { ApiError } from "../../../shared/api";

interface Props {
  open: boolean;
  onClose: () => void;
  onCreate: (versionName: string) => void;
  mutationError: ApiError | null;
  mutationPending: boolean;
}

/**
 * Dialog for creating an SDTM version for the current project.
 *
 * The server rejects a duplicate `(projectCode, versionName)` pair with
 * `409 duplicate_sdtm_project_version`; the error surfaces through
 * `mutationError`.
 */
export function ProjectSdtmVersionDialog({
  open,
  onClose,
  onCreate,
  mutationError,
  mutationPending,
}: Props) {
  const { t } = useI18n();
  const [versionName, setVersionName] = useState("");

  useEffect(() => {
    if (!open) return;
    setVersionName("");
  }, [open]);

  const submitDisabled = mutationPending || versionName.trim() === "";

  return (
    <Dialog open={open} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>{t("projectSdtm.version.create.title")}</DialogTitle>
      <DialogContent>
        <TextField
          autoFocus
          fullWidth
          size="small"
          sx={{ mt: 1 }}
          label={t("projectSdtm.version.create.field.name")}
          value={versionName}
          onChange={(e) => setVersionName(e.target.value)}
          slotProps={{ htmlInput: { maxLength: 128 } }}
        />
        {mutationError && (
          <Alert severity="error" sx={{ mt: 2 }}>
            {errorMessage(mutationError)}
          </Alert>
        )}
      </DialogContent>
      <DialogActions>
        <Button onClick={onClose} disabled={mutationPending}>
          {t("common.cancel")}
        </Button>
        <Button
          variant="contained"
          disabled={submitDisabled}
          onClick={() => onCreate(versionName.trim())}
        >
          {t("projectSdtm.version.create.submit")}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
