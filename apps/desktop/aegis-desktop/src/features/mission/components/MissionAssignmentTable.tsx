import {
  Box,
  Paper,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import type { MissionViewResponse } from "../../../shared/api";
import { AssigneeChip } from "../../../shared/components/AssigneeChip";

export interface MissionAssignmentTableProps {
  /** The missions to list, in the order they are to be shown. */
  missions: MissionViewResponse[];
  /** The name a person's code is shown under. */
  resolveName: (userCode: string) => string;
}

/**
 * The table of a project's missions.
 *
 * A mission carries its people in a role each, so the roles are the
 * columns: who is building it, and who is checking it. The mission's
 * code is the first column — a mission names the work it is, and the
 * work's own name belongs to the thing the work is about.
 */
export function MissionAssignmentTable({
  missions,
  resolveName,
}: MissionAssignmentTableProps) {
  const { t } = useI18n();

  return (
    <TableContainer component={Paper} variant="outlined">
      <Table size="small">
        <TableHead>
          <TableRow>
            <TableCell>{t("missionAssignment.table.column.code")}</TableCell>
            <TableCell>{t("missionAssignment.table.column.dev")}</TableCell>
            <TableCell>{t("missionAssignment.table.column.qc")}</TableCell>
          </TableRow>
        </TableHead>
        <TableBody>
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
    <Box sx={{ display: "flex", flexWrap: "wrap", gap: 0.5 }}>
      {assignees.map((assignee) => (
        <AssigneeChip
          key={assignee.id}
          role={assignee.role}
          name={resolveName(assignee.userCode)}
        />
      ))}
    </Box>
  );
}
