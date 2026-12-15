import {
  Alert,
  Box,
  Button,
  Chip,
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
import type { RegisteredToolView } from "../../../shared/api";

export interface RegisteredToolTableProps {
  rows: RegisteredToolView[];
  loading: boolean;
  error: unknown;
  onRetry: () => void;
  onCreate: () => void;
  onEdit: (row: RegisteredToolView) => void;
  onDelete: (row: RegisteredToolView) => void;
  /** The codes this build of the desktop implements. */
  implementedCodes: string[];
}

/**
 * The register of registered tools: each tool's code, which is what
 * names it, and the description the register holds for it.
 */
export function RegisteredToolTable({
  rows,
  loading,
  error,
  onRetry,
  onCreate,
  onEdit,
  onDelete,
  implementedCodes,
}: RegisteredToolTableProps) {
  const { t } = useI18n();

  if (error) {
    return (
      <Box sx={{ display: "flex", flexDirection: "column", gap: 1 }}>
        <Alert severity="error">
          {t("agent.registeredTool.loadFailed", {
            message: errorMessage(error),
          })}
        </Alert>
        <Box>
          <Button onClick={onRetry}>{t("common.retry")}</Button>
        </Box>
      </Box>
    );
  }

  const showSpinner = loading && rows.length === 0;

  return (
    <TableContainer component={Paper}  sx={{maxHeight: "calc(100vh - 120px)"}}>
      <Table size="small" stickyHeader>
        <TableHead>
          <TableRow>
            <TableCell>{t("agent.registeredTool.col.code")}</TableCell>
            <TableCell>{t("agent.registeredTool.col.description")}</TableCell>
            <TableCell align="right" width={100}>
              <Tooltip title={t("agent.registeredTool.action.create")}>
                <IconButton
                  size="small"
                  aria-label={t("agent.registeredTool.action.create")}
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
              <TableCell>
                <Box sx={{ display: "flex", alignItems: "center", gap: 1 }}>
                  <span>{row.code}</span>
                  {implementedCodes.includes(row.code) && (
                    <Chip size="small" label={t("agent.tool.implemented")} />
                  )}
                </Box>
              </TableCell>
              <TableCell>{row.description}</TableCell>
              <TableCell align="right" width={100}>
                <IconButton
                  size="small"
                  aria-label={t("agent.registeredTool.action.edit")}
                  onClick={() => onEdit(row)}
                >
                  <EditIcon fontSize="small" />
                </IconButton>
                <IconButton
                  size="small"
                  color="error"
                  aria-label={t("agent.registeredTool.action.delete")}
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
            {t("agent.registeredTool.empty")}
          </Typography>
        </Box>
      )}
    </TableContainer>
  );
}
