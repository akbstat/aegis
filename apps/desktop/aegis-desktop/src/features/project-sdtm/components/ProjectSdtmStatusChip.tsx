import { Chip } from "@aegis/ui/mui";
import { PendingActions as PendingActionsIcon } from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";

/**
 * Placeholder status chip.
 *
 * The server does not model a status for a project SDTM domain yet, so
 * every row renders the same pending chip. The component exists so the
 * real status can replace it in one place.
 */
export function ProjectSdtmStatusChip() {
  const { t } = useI18n();
  return (
    <Chip
      icon={<PendingActionsIcon />}
      label={t("projectSdtm.table.status.pending")}
      size="small"
      color="warning"
      variant="outlined"
    />
  );
}
