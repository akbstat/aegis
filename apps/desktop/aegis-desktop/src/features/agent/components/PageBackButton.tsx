import { IconButton, Tooltip } from "@aegis/ui/mui";
import { ArrowBack as ArrowBackIcon } from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";

export interface PageBackButtonProps {
  /** Where the button goes back to. */
  onBack: () => void;
}

/**
 * The control that takes the reader back to the page they came from.
 *
 * The application has no browser history to lean on, so the button says
 * where it goes rather than pretending to know: the page that holds it
 * passes the destination.
 */
export function PageBackButton({ onBack }: PageBackButtonProps) {
  const { t } = useI18n();
  return (
    <Tooltip title={t("common.back")}>
      <IconButton size="small" aria-label={t("common.back")} onClick={onBack}>
        <ArrowBackIcon fontSize="small" />
      </IconButton>
    </Tooltip>
  );
}
