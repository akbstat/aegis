import {
  Box,
  IconButton,
  Paper,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  Tooltip,
} from "@aegis/ui/mui";
import {
  Add as AddIcon,
  Delete as DeleteIcon,
  FilterList as FilterListIcon,
  Launch as LaunchIcon,
} from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";

import type { ProjectSdtmDomainView } from "../../../shared/api";
import { useIsProjectLeader } from "../../mission";

import { ProjectSdtmStatusChip } from "./ProjectSdtmStatusChip";

interface Props {
  rows: ProjectSdtmDomainView[];
  projectCode: string;
  language: string;
  loading: boolean;
  error: unknown;
  canAddFilter: boolean;
  onAdd: () => void;
  onFilter: () => void;
  onDelete: (row: ProjectSdtmDomainView) => void;
  onOpenDetail: (row: ProjectSdtmDomainView) => void;
}

/**
 * The description shown for a domain.
 *
 * A domain carries one description per language. The project's
 * language wins; when the domain has no description in that language
 * the first available one is used, so the column is never blank for a
 * domain that has a description at all.
 */
export function pickDescription(
  domain: ProjectSdtmDomainView,
  language: string,
): string {
  const match = domain.descriptions.find((d) => d.lang === language);
  const chosen = match ?? domain.descriptions[0];
  return chosen?.details.description ?? "";
}

export function ProjectSdtmDomainTable({
  rows,
  projectCode,
  language,
  loading,
  error,
  canAddFilter,
  onAdd,
  onFilter,
  onDelete,
  onOpenDetail,
}: Props) {
  const { t } = useI18n();
  const isLeader = useIsProjectLeader(projectCode);

  // Leader gate: hide the mutation icons entirely while loading
  // (`null`) and for non-leaders (`false`). Server-side enforcement is
  // the authority; this just controls the UI affordance.
  const canMutate = isLeader === true;

  return (
    <TableContainer component={Paper} sx={{ maxHeight: "calc(100vh - 120px)" }}>
      <Table size="small" stickyHeader>
        <TableHead>
          <TableRow>
            <TableCell>{t("projectSdtm.table.column.code")}</TableCell>
            <TableCell>{t("projectSdtm.table.column.description")}</TableCell>
            <TableCell>{t("projectSdtm.table.column.status")}</TableCell>
            <TableCell align="right">
              {canMutate && (
                <Tooltip title={t("projectSdtm.table.action.addDomain")}>
                  <IconButton
                    size="small"
                    aria-label={t("projectSdtm.table.action.addDomain")}
                    onClick={onAdd}
                  >
                    <AddIcon />
                  </IconButton>
                </Tooltip>
              )}
              <Tooltip title={t("projectSdtm.table.action.filter")}>
                <IconButton
                  size="small"
                  aria-label={t("projectSdtm.table.action.filter")}
                  onClick={onFilter}
                  disabled={!canAddFilter}
                >
                  <FilterListIcon />
                </IconButton>
              </Tooltip>
            </TableCell>
          </TableRow>
        </TableHead>
        <TableBody>
          {rows.length === 0 && !loading && !error && (
            <TableRow>
              <TableCell colSpan={4} align="center">
                <Box sx={{ py: 3, color: "text.secondary" }}>
                  {t("common.noData")}
                </Box>
              </TableCell>
            </TableRow>
          )}
          {rows.map((row) => (
            <TableRow key={row.id} hover>
              <TableCell>{row.domainCode}</TableCell>
              <TableCell sx={{ minWidth: 220 }}>
                {pickDescription(row, language)}
              </TableCell>
              <TableCell>
                <ProjectSdtmStatusChip />
              </TableCell>
              <TableCell align="right">
                {canMutate && (
                  <Tooltip title={t("projectSdtm.table.action.delete")}>
                    <IconButton
                      size="small"
                      color="error"
                      aria-label={t("projectSdtm.table.action.delete")}
                      onClick={() => onDelete(row)}
                    >
                      <DeleteIcon />
                    </IconButton>
                  </Tooltip>
                )}
                <Tooltip title={t("projectSdtm.table.action.openDetail")}>
                  <IconButton
                    size="small"
                    aria-label={t("projectSdtm.table.action.openDetail")}
                    onClick={() => onOpenDetail(row)}
                  >
                    <LaunchIcon />
                  </IconButton>
                </Tooltip>
              </TableCell>
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </TableContainer>
  );
}
