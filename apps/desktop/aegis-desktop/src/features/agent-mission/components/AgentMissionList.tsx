import {
  Box,
  CircularProgress,
  IconButton,
  List,
  ListItemButton,
  ListItemText,
  Tooltip,
  Typography,
} from "@aegis/ui/mui";
import {
  PlayArrow as PlayArrowIcon,
  Stop as StopIcon,
} from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";

import type { AgentMissionView } from "../../../shared/api";

import { AgentMissionStateIndicator } from "./AgentMissionStateIndicator";

export interface AgentMissionListProps {
  /** The missions to list. */
  rows: AgentMissionView[];
  /** Whether the list is being read. */
  loading: boolean;
  /** The mission that is selected, if one is. */
  selectedId?: number | null;
  /** The mission was selected. */
  onSelect?: (mission: AgentMissionView) => void;
  /** The mission is to be started. */
  onStart?: (mission: AgentMissionView) => void;
  /** The mission is to be interrupted. */
  onInterrupt?: (mission: AgentMissionView) => void;
}

/**
 * The list of the agent missions of a project and a kind.
 *
 * Each row shows the mission's code and how its work stands: not started,
 * queued, running, done or failed. Nothing else: the agent's own account
 * of what it did is prose, and prose in a list row is what makes a list
 * tall and unscannable. The account is read from the conversation, and
 * the reason a mission could not be worked on at all is read from the
 * selected mission.
 *
 * A mission the agent is working on, or waiting to work on, offers no way
 * to start it again; the one it is working on offers a way to stop it.
 *
 * The absence of rows is never the answer to a failed read — a spinner
 * holds the place until the list arrives.
 */
export function AgentMissionList({
  rows,
  loading,
  selectedId,
  onSelect,
  onStart,
  onInterrupt,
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
      <Typography color="text.secondary">
        {t("agentMission.list.empty")}
      </Typography>
    );
  }

  return (
    <List dense disablePadding>
      {rows.map((row) => {
        const running = row.state === "running";
        const inFlight = running || row.state === "queued";
        return (
          <ListItemButton
            key={row.id}
            selected={selectedId === row.id}
            onClick={onSelect ? () => onSelect(row) : undefined}
          >
            <ListItemText primary={row.missionCode} />
            <AgentMissionStateIndicator state={row.state} />
            {onStart && !inFlight && (
              <Tooltip title={t("agentMission.start")}>
                <IconButton
                  size="small"
                  aria-label={t("agentMission.start")}
                  onClick={(event) => {
                    // The control does the selecting itself — a start
                    // brings the mission's conversation into view.
                    event.stopPropagation();
                    onStart(row);
                  }}
                >
                  <PlayArrowIcon fontSize="small" />
                </IconButton>
              </Tooltip>
            )}
            {onInterrupt && running && (
              <Tooltip title={t("agentMission.interrupt")}>
                <IconButton
                  size="small"
                  aria-label={t("agentMission.interrupt")}
                  onClick={(event) => {
                    event.stopPropagation();
                    onInterrupt(row);
                  }}
                >
                  <StopIcon fontSize="small" />
                </IconButton>
              </Tooltip>
            )}
          </ListItemButton>
        );
      })}
    </List>
  );
}
