import { useMemo } from "react";
import {
  Alert,
  Box,
  Chip,
  CircularProgress,
  IconButton,
  Stack,
  Typography,
} from "@aegis/ui/mui";
import { ArrowBack as ArrowBackIcon } from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";
import { useNavigate, useParams, useSearch } from "@tanstack/react-router";

import {
  CrfAnnotationArea,
  CrfItemRow,
  NotSubmittedChip,
  annotationColor,
  sortByDomainAnnotationOrder,
  sortItemDetailAnnotations,
  useCrfFormDetail,
  useGetCrfForm,
} from "../../../crf";
import { errorMessage } from "../../../../shared/api/error";

/**
 * A CRF reference form, read-only.
 *
 * This is the project's form view without its editing: no
 * new-annotation menu, no annotation editing, no dialogs, no
 * not-submitted clearing, no issue affordances, no form approval
 * status and no CRF tools menu. Reference material is read here; it is
 * changed where it was authored, inside its project.
 */
export function CrfReferenceFormDetailPage() {
  const { t } = useI18n();
  const { formId } = useParams({ strict: false }) as { formId?: string };
  // The user may have opened this form from the catalogue or from the
  // marking page. The route carries which, along with the list they
  // were looking at, so the back control returns them to it.
  const search = useSearch({
    from: "/_authed/_layout/references/crf/$formId",
  });
  const navigate = useNavigate();
  const id =
    formId != null && Number.isFinite(Number(formId)) && Number(formId) > 0
      ? Number(formId)
      : null;
  // Where the form was opened from — the catalogue or the marking page.
  const fromMarkingPage = search.from === "/references/crf/add";

  const formQuery = useGetCrfForm(id);
  const detailQuery = useCrfFormDetail(id);

  const form = formQuery.data;
  const detail = detailQuery.data;

  const colorByDomainAnnotationId = useMemo(() => {
    const map = new Map<number, number>();
    detail?.domainAnnotations.forEach((d, i) => map.set(d.id, i));
    return map;
  }, [detail]);

  // An annotation needs a domain annotation to belong to, so a form
  // with none has nothing to hang an annotation on.
  const noDomainAnnotations =
    (detail?.domainAnnotations.length ?? 0) === 0;

  const back = () =>
    navigate({
      to: fromMarkingPage ? "/references/crf/add" : "/references/crf",
      // Carry the list the user was looking at: the keyword, and on
      // the marking page the version and the project that owns it.
      search: fromMarkingPage
        ? {
            q: search.q,
            versionId: search.versionId,
            project: search.project,
          }
        : { q: search.q },
    });

  if (id == null) {
    return (
      <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}>
        <Box sx={{ display: "flex", alignItems: "center", gap: 2 }}>
          <IconButton aria-label={t("common.back")} onClick={back}>
            <ArrowBackIcon />
          </IconButton>
          <Typography variant="h4">{t("reference.crf.detail.title")}</Typography>
        </Box>
        <Alert severity="error">{t("common.invalidId")}</Alert>
      </Box>
    );
  }

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}>
      <Box
        sx={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          flexWrap: "wrap",
          gap: 2,
        }}
      >
        <IconButton aria-label={t("common.back")} onClick={back}>
          <ArrowBackIcon />
        </IconButton>
        {form?.code && (
          <Chip
            sx={{ minWidth: 70 }}
            size="small"
            label={form.code}
            variant="outlined"
            data-testid="crf-reference-form-code"
          />
        )}
        <Typography
          variant="h5"
          data-testid="crf-reference-form-name"
        >
          {form?.name ?? t("reference.crf.detail.title")}
        </Typography>
        {/* The form's submission flag, read from the form the detail
            carries — the same tag the project's form view shows beside
            the name. This view is read-only, so the tag comes with no
            delete affordance: there is nowhere here to clear it. */}
        {detail?.form.notSubmitted && <NotSubmittedChip />}
        {/* The domain annotations, coloured by their position in the
            form's own list — the same order the project's form view
            colours them in. */}
        {detail && detail.domainAnnotations.length > 0 && (
          <Stack direction="row" spacing={1} sx={{ flexWrap: "wrap" }}>
            {detail.domainAnnotations.map((d, i) => (
              <Chip
                key={d.id}
                label={t("crf.detail.domainChip.label", {
                  name: d.name,
                  description: d.description,
                })}
                color={annotationColor(i)}
                size="small"
                variant="outlined"
                data-testid={`domain-annotation-chip-${d.id}`}
              />
            ))}
          </Stack>
        )}
      </Box>

      {formQuery.isFetching && !form && (
        <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
          <CircularProgress />
        </Box>
      )}
      {formQuery.isError && (
        <Alert severity="error">{errorMessage(formQuery.error)}</Alert>
      )}
      {detailQuery.isError && (
        <Alert severity="error">
          {t("crf.detail.loadFailed", {
            message: errorMessage(detailQuery.error),
          })}
        </Alert>
      )}
      {detailQuery.isFetching && !detail && (
        <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
          <CircularProgress />
        </Box>
      )}

      {/* Form-level annotation chips */}
      {detail && (
        <CrfAnnotationArea
          annotations={sortByDomainAnnotationOrder(
            detail.formAnnotations,
            colorByDomainAnnotationId,
          )}
          colorByDomainAnnotationId={colorByDomainAnnotationId}
          canEditAnnotations={false}
        />
      )}

      {/* Item list */}
      {detail && (
        <Box
          sx={{
            display: "flex",
            flexDirection: "column",
            gap: 1,
            maxHeight: "calc(100vh - 160px)",
            overflowY: "auto",
          }}
        >
          {detail.items.length === 0 ? (
            <Alert severity="info">{t("crf.detail.empty")}</Alert>
          ) : (
            detail.items.map((itemDetail) => (
              <CrfItemRow
                key={itemDetail.item.id}
                itemDetail={sortItemDetailAnnotations(
                  itemDetail,
                  colorByDomainAnnotationId,
                )}
                colorByDomainAnnotationId={colorByDomainAnnotationId}
                canEditAnnotations={false}
                formNotSubmitted={detail.form.notSubmitted}
                itemNotSubmitted={Boolean(itemDetail.item.notSubmitted)}
                noDomainAnnotations={noDomainAnnotations}
                openIssueCount={0}
                missionExists={false}
                canOpenEmptyIssueDialog={false}
                canClearNotSubmitted={false}
              />
            ))
          )}
        </Box>
      )}
    </Box>
  );
}
