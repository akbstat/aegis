import {
  Alert,
  Button,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import { errorMessage } from "../../../shared/api/error";
import type { ApiError, ProjectSdtmDomainView } from "../../../shared/api";

interface Props {
  open: boolean;
  row: ProjectSdtmDomainView | null;
  onClose: () => void;
  onConfirm: (domain: ProjectSdtmDomainView) => void;
  mutationError: ApiError | null;
  mutationPending: boolean;
}

export function ProjectSdtmDeleteDomainDialog({
  open,
  row,
  onClose,
  onConfirm,
  mutationError,
  mutationPending,
}: Props) {
  const { t } = useI18n();
  return (
    <Dialog open={open} onClose={onClose} maxWidth="xs" fullWidth>
      <DialogTitle>{t("projectSdtm.delete.title")}</DialogTitle>
      <DialogContent>
        {row && (
          <Alert severity="warning">
            {t("projectSdtm.delete.message", { code: row.domainCode })}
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
          {t("common.cancel")}
        </Button>
        <Button
          variant="contained"
          color="error"
          disabled={mutationPending || !row}
          onClick={() => row && onConfirm(row)}
        >
          {t("projectSdtm.delete.submit")}
        </Button>
      </DialogActions>
    </Dialog>
  );
}
