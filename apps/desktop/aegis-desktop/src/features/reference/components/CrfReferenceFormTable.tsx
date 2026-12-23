import {
  Alert,
  Box,
  Button,
  CircularProgress,
  IconButton,
  Paper,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  Tooltip,
  Typography,
} from "@aegis/ui/mui";
import { Add as AddIcon, Delete as DeleteIcon, Launch as LaunchIcon } from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";

import type { ApiError, CrfForm } from "../../../shared/api";
import { errorMessage } from "../../../shared/api/error";

/**
 * One CRF reference form, with the project and CRF version it was
 * taken from. Both are `null` when the form's version could not be
 * resolved — the row still renders, because the form itself is still
 * reference material.
 */
export interface CrfReferenceFormRow {
  form: CrfForm;
  projectCode: string | null;
  versionName: string | null;
}

export interface CrfReferenceFormTableProps {
  rows: CrfReferenceFormRow[];
  loading: boolean;
  error: ApiError | null;
  onRetry: () => void;
  /** Open a reference form's read-only view. */
  onOpenDetail: (form: CrfForm) => void;
  /**
   * Whether the current viewer may change a reference state. Only a
   * root or admin user may, so both the control that marks forms and
   * the control that takes a form out of the catalogue are offered
   * only to them.
   */
  canManage: boolean;
  /** Open the page that marks existing forms as reference material. */
  onAdd: () => void;
  /** Take a form out of the catalogue. */
  onRemove: (form: CrfForm) => void;
}

/**
 * Renders the reference forms as a table. A failed fetch shows the
 * error rather than an empty table, so that the absence of rows is
 * never mistaken for the answer.
 */
export function CrfReferenceFormTable({
  rows,
  loading,
  error,
  onRetry,
  onOpenDetail,
  canManage,
  onAdd,
  onRemove,
}: CrfReferenceFormTableProps) {
  const { t } = useI18n();

  if (error) {
    return (
      <Box sx={{ display: "flex", flexDirection: "column", gap: 1 }}>
        <Alert severity="error">
          {t("reference.crf.loadFailed", { message: errorMessage(error) })}
        </Alert>
        <Box>
          <Button onClick={onRetry}>{t("common.retry")}</Button>
        </Box>
      </Box>
    );
  }

  const showSpinner = loading && rows.length === 0;

  return (
    <Box sx={{ display: "flex", flexDirection: "column", gap: 2 }}>
      <TableContainer component={Paper} sx={{ maxHeight: "calc(100vh - 200px)" }}>
        <Table size="small" stickyHeader>
          <TableHead>
            <TableRow>
              <TableCell>{t("crf.table.column.code")}</TableCell>
              <TableCell>{t("crf.table.column.name")}</TableCell>
              <TableCell>{t("reference.crf.table.project")}</TableCell>
              <TableCell>{t("reference.crf.table.version")}</TableCell>
              <TableCell align="right">
                {canManage ? (
                  <Tooltip title={t("reference.crf.add.open")}>
                    <IconButton
                      size="small"
                      aria-label={t("reference.crf.add.open")}
                      onClick={onAdd}
                    >
                      <AddIcon fontSize="small" />
                    </IconButton>
                  </Tooltip>
                ) : null}
              </TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
            {rows.map((row) => (
              <TableRow key={row.form.id} hover>
                <TableCell>{row.form.code}</TableCell>
                <TableCell>{row.form.name}</TableCell>
                <TableCell>{row.projectCode ?? ""}</TableCell>
                <TableCell>{row.versionName ?? ""}</TableCell>
                <TableCell align="right">
                  <Tooltip title={t("crf.table.action.openDetail")}>
                    <IconButton
                      size="small"
                      aria-label={t("crf.table.action.openDetail")}
                      onClick={() => onOpenDetail(row.form)}
                    >
                      <LaunchIcon fontSize="small" />
                    </IconButton>
                  </Tooltip>
                  {canManage ? (
                    <Tooltip title={t("reference.crf.remove.open")}>
                      <IconButton
                        size="small"
                        color="error"
                        aria-label={t("reference.crf.remove.open")}
                        onClick={() => onRemove(row.form)}
                      >
                        <DeleteIcon fontSize="small" />
                      </IconButton>
                    </Tooltip>
                  ) : null}
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </TableContainer>

      {showSpinner && (
        <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
          <CircularProgress />
        </Box>
      )}
      {!showSpinner && rows.length === 0 && (
        <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
          <Typography color="textSecondary">
            {t("reference.crf.empty")}
          </Typography>
        </Box>
      )}
    </Box>
  );
}
