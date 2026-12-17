import {
  Box,
  CircularProgress,
  List,
  ListItemButton,
  ListItemText,
  Typography,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import type { AgentMissionView } from "../../../shared/api";

import { AgentMissionStateChip } from "./AgentMissionStateChip";

export interface AgentMissionListProps {
  /** The missions to list. */
  rows: AgentMissionView[];
  /** Whether the list is being read. */
  loading: boolean;
  /** The mission that is selected, if one is. */
  selectedId?: number | null;
  /** The mission was selected. */
  onSelect?: (mission: AgentMissionView) => void;
}

/**
 * The list of the agent missions of a project and a kind.
 *
 * Each row shows the mission's code and how its work stands: not started,
 * queued, running, done or failed. The absence of rows is never the
 * answer to a failed read — a spinner holds the place until the list
 * arrives.
 */
export function AgentMissionList({
  rows,
  loading,
  selectedId,
  onSelect,
}: AgentMissionListProps) {
  const { t } = useI18n();

  if (loading && rows.length === 0) {
    return (
      <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
        <CircularProgress />
      </Box>
    );
  }

  if (rows.length === 0) {
    return (
      <Typography color="text.secondary">{t("agentMission.list.empty")}</Typography>
    );
  }

  return (
    <List dense disablePadding>
      {rows.map((row) => (
        <ListItemButton
          key={row.id}
          selected={selectedId === row.id}
          onClick={onSelect ? () => onSelect(row) : undefined}
        >
          <ListItemText primary={row.missionCode} />
          <AgentMissionStateChip state={row.state} />
        </ListItemButton>
      ))}
    </List>
  );
}
