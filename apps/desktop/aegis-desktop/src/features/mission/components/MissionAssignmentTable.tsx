import { Fragment } from "react";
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
  AssignmentInd as AssignmentIndIcon,
  Delete as DeleteIcon,
} from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";

import type { MissionViewResponse } from "../../../shared/api";

export interface MissionAssignmentTableProps {
  /** The missions to list, in the order they are to be shown. */
  missions: MissionViewResponse[];
  /** The name a person's code is shown under. */
  resolveName: (userCode: string) => string;
  /** Whether the reader may change the missions. */
  canManage: boolean;
  /** A mission is to be made. */
  onCreate: () => void;
  /** The mission's people are to be changed. */
  onAssign: (mission: MissionViewResponse) => void;
  /** The mission is to be removed. */
  onDelete: (mission: MissionViewResponse) => void;
}

/**
 * The table of a project's missions.
 *
 * A mission carries its people in a role each, so the roles are the
 * columns: who is building it, and who is checking it. The mission's
 * code is the first column — a mission names the work it is, and the
 * work's own name belongs to the thing the work is about.
 *
 * The operations column belongs to a leader of the project alone. Its
 * header makes a mission; its cells staff one and remove one. The
 * table is shown even when it has no rows, because the header is where
 * the control that makes the first mission lives.
 */
export function MissionAssignmentTable({
  missions,
  resolveName,
  canManage,
  onCreate,
  onAssign,
  onDelete,
}: MissionAssignmentTableProps) {
  const { t } = useI18n();

  return (
    <TableContainer component={Paper} variant="outlined" sx={{ maxHeight: "calc(90vh - 100px)" }}>
      <Table stickyHeader size="small">
        <TableHead>
          <TableRow>
            <TableCell>{t("missionAssignment.table.column.code")}</TableCell>
            <TableCell>{t("missionAssignment.table.column.dev")}</TableCell>
            <TableCell>{t("missionAssignment.table.column.qc")}</TableCell>
            {canManage && (
              <TableCell align="right">
                <Tooltip title={t("missionAssignment.action.create")}>
                  <IconButton
                    size="small"
                    aria-label={t("missionAssignment.action.create")}
                    onClick={onCreate}
                  >
                    <AddIcon />
                  </IconButton>
                </Tooltip>
              </TableCell>
            )}
          </TableRow>
        </TableHead>
        <TableBody>
          {missions.length === 0 && (
            <TableRow>
              <TableCell colSpan={canManage ? 4 : 3} align="center">
                <Box sx={{ py: 3, color: "text.secondary" }}>
                  {t("common.noData")}
                </Box>
              </TableCell>
            </TableRow>
          )}
          {missions.map((mission) => (
            <TableRow key={mission.id}>
              <TableCell>{mission.missionCode}</TableCell>
              <TableCell>
                <Assignees
                  mission={mission}
                  role="dev"
                  resolveName={resolveName}
                />
              </TableCell>
              <TableCell>
                <Assignees
                  mission={mission}
                  role="qc"
                  resolveName={resolveName}
                />
              </TableCell>
              {canManage && (
                <TableCell align="right">
                  <Tooltip title={t("missionAssignment.action.assign")}>
                    <IconButton
                      size="small"
                      aria-label={t("missionAssignment.action.assign")}
                      onClick={() => onAssign(mission)}
                    >
                      <AssignmentIndIcon />
                    </IconButton>
                  </Tooltip>
                  <Tooltip title={t("missionAssignment.action.delete")}>
                    <IconButton
                      size="small"
                      color="error"
                      aria-label={t("missionAssignment.action.delete")}
                      onClick={() => onDelete(mission)}
                    >
                      <DeleteIcon />
                    </IconButton>
                  </Tooltip>
                </TableCell>
              )}
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </TableContainer>
  );
}

/**
 * The people on a mission in one role.
 *
 * The names are plain text: the column already says which role they
 * hold, so a chip would say it twice. Each name stands in its own
 * element, so a reader — and a test — can tell one name from another.
 *
 * A mission with nobody in the role says so, rather than showing a
 * column with nothing in it.
 */
function Assignees({
  mission,
  role,
  resolveName,
}: {
  mission: MissionViewResponse;
  role: "dev" | "qc";
  resolveName: (userCode: string) => string;
}) {
  const { t } = useI18n();
  const assignees = mission.assignees.filter((assignee) => assignee.role === role);

  if (assignees.length === 0) {
    return (
      <Box sx={{ color: "text.secondary", fontSize: 12 }}>
        {t("missionAssignment.table.noAssignees")}
      </Box>
    );
  }

  return (
    <Box>
      {assignees.map((assignee, index) => (
        <Fragment key={assignee.id}>
          {index > 0 && ", "}
          <span>{resolveName(assignee.userCode)}</span>
        </Fragment>
      ))}
    </Box>
  );
}
