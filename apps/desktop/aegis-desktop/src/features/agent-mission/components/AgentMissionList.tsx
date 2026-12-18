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
  /** The mission is to be started. */
  onStart?: (mission: AgentMissionView) => void;
  /** The mission is to be interrupted. */
  onInterrupt?: (mission: AgentMissionView) => void;
}

/**
 * The list of the agent missions of a project and a kind.
 *
 * Each row shows the mission's code and how its work stands: not started,
 * queued, running, done or failed. A mission the agent worked on is left
 * with the agent's own account of what it did, and a mission that could
 * not be worked on at all says why — so the reader sees either of them
 * without opening the conversation. A mission the agent is working on, or
 * waiting to work on, offers no way to start it again; the one it is
 * working on offers a way to stop it.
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
        // The mission's account of what happened: the agent's own words
        // when it worked on the mission, the reason when it could not.
        const account = row.note ?? row.failure;
        return (
          <ListItemButton
            key={row.id}
            selected={selectedId === row.id}
            onClick={onSelect ? () => onSelect(row) : undefined}
          >
            <ListItemText
              primary={row.missionCode}
              secondary={
                account ? (
                  <Typography
                    variant="body2"
                    color="text.secondary"
                    sx={{
                      overflow: "hidden",
                      display: "-webkit-box",
                      WebkitLineClamp: 2,
                      WebkitBoxOrient: "vertical",
                    }}
                  >
                    {account}
                  </Typography>
                ) : undefined
              }
            />
            <AgentMissionStateChip state={row.state} />
            {onStart && !inFlight && (
              <Tooltip title={t("agentMission.start")}>
                <IconButton
                  size="small"
                  aria-label={t("agentMission.start")}
                  onClick={(event) => {
                    // The row itself selects the mission — a start must
                    // not also trigger that.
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
