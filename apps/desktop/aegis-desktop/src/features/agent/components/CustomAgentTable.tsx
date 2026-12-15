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
import {
  Add as AddIcon,
  Delete as DeleteIcon,
  Edit as EditIcon,
} from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";

import { errorMessage } from "../../../shared/api/error";
import type { CustomAgentView } from "../../../shared/api";

export interface CustomAgentTableProps {
  rows: CustomAgentView[];
  loading: boolean;
  error: unknown;
  onRetry: () => void;
  onCreate: () => void;
  onEdit: (row: CustomAgentView) => void;
  onDelete: (row: CustomAgentView) => void;
}

/**
 * The custom agents the application holds: each one's code, which is
 * what names it, and what it is for.
 */
export function CustomAgentTable({
  rows,
  loading,
  error,
  onRetry,
  onCreate,
  onEdit,
  onDelete,
}: CustomAgentTableProps) {
  const { t } = useI18n();

  if (error) {
    return (
      <Box sx={{ display: "flex", flexDirection: "column", gap: 1 }}>
        <Alert severity="error">
          {t("agent.customAgent.loadFailed", { message: errorMessage(error) })}
        </Alert>
        <Box>
          <Button onClick={onRetry}>{t("common.retry")}</Button>
        </Box>
      </Box>
    );
  }

  const showSpinner = loading && rows.length === 0;

  return (
    <TableContainer component={Paper}>
      <Table size="small">
        <TableHead>
          <TableRow>
            <TableCell>{t("agent.customAgent.col.code")}</TableCell>
            <TableCell>{t("agent.customAgent.col.description")}</TableCell>
            <TableCell align="right">
              <Tooltip title={t("agent.customAgent.action.create")}>
                <IconButton
                  size="small"
                  aria-label={t("agent.customAgent.action.create")}
                  onClick={onCreate}
                >
                  <AddIcon fontSize="small" />
                </IconButton>
              </Tooltip>
            </TableCell>
          </TableRow>
        </TableHead>
        <TableBody>
          {rows.map((row) => (
            <TableRow key={row.code} hover>
              <TableCell>{row.code}</TableCell>
              <TableCell>{row.description}</TableCell>
              <TableCell align="right">
                <IconButton
                  size="small"
                  aria-label={t("agent.customAgent.action.edit")}
                  onClick={() => onEdit(row)}
                >
                  <EditIcon fontSize="small" />
                </IconButton>
                <IconButton
                  size="small"
                  color="error"
                  aria-label={t("agent.customAgent.action.delete")}
                  onClick={() => onDelete(row)}
                >
                  <DeleteIcon fontSize="small" />
                </IconButton>
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
      {showSpinner && (
        <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
          <CircularProgress />
        </Box>
      )}
      {!showSpinner && rows.length === 0 && (
        <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
          <Typography color="text.secondary">
            {t("agent.customAgent.empty")}
          </Typography>
        </Box>
      )}
    </TableContainer>
  );
}
