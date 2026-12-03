import {
  Alert,
  Box,
  Button,
  Typography,
} from "@aegis/ui/mui";
import { ArrowBack as ArrowBackIcon } from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";
import { useNavigate, useParams, useSearch } from "@tanstack/react-router";

/**
 * Placeholder for the project SDTM domain detail page.
 *
 * The list page already navigates here — the "open detail" action on
 * each row — but the detail surface itself is not implemented yet.
 * The page exists so the route resolves and the navigation contract
 * is in place before the real content lands.
 */
export function ProjectSdtmDomainDetailPage() {
  const { projectCode, domainId } = useParams({ strict: false }) as {
    projectCode: string;
    domainId: string;
  };
  const navigate = useNavigate();
  const { t } = useI18n();
  const routeSearch = useSearch({ strict: false }) as { versionId?: number };

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}>
      <Typography variant="h5">
        {t("projectSdtm.detail.title", { code: domainId })}
      </Typography>
      <Alert severity="info">{t("projectSdtm.detail.placeholder")}</Alert>
      <Box>
        <Button
          startIcon={<ArrowBackIcon />}
          onClick={() =>
            navigate({
              to: "/project/$projectCode/sdtm",
              params: { projectCode },
              // Hand the selected version back to the list so it
              // reopens on the same version.
              search: { versionId: routeSearch.versionId },
            })
          }
        >
          {t("common.back")}
        </Button>
      </Box>
    </Box>
  );
}
