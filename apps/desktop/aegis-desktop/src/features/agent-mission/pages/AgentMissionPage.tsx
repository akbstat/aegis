import { useMemo } from "react";
import { Alert, Box, Button, Paper, Typography } from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";
import { useNavigate, useParams, useSearch } from "@tanstack/react-router";

import { PageBackButton } from "../../agent";
import { errorMessage } from "../../../shared/api/error";
import type { MissionKind } from "../../../shared/api";

import { AgentMissionList } from "../components";
import {
  useAgentMissions,
  useStartAgentMission,
  useStartAgentMissions,
} from "../data";

/**
 * The agent mission page.
 *
 * The page is scoped to a project and to a kind of mission: the missions
 * down the left are that project's missions of that kind, each with the
 * state of its work.
 */
export function AgentMissionPage() {
  const { projectCode } = useParams({ strict: false }) as {
    projectCode: string;
  };
  const search = useSearch({ strict: false }) as { kind?: MissionKind };
  const kind: MissionKind = search.kind ?? "crf";
  const navigate = useNavigate();
  const { t } = useI18n();

  const missionsQuery = useAgentMissions(projectCode, kind);
  const missions = useMemo(
    () => missionsQuery.data ?? [],
    [missionsQuery.data],
  );

  const startMission = useStartAgentMission(projectCode, kind);
  const startMissions = useStartAgentMissions(projectCode, kind);

  const startError = startMission.error ?? startMissions.error ?? null;

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}>
      <Box sx={{ display: "flex", alignItems: "center", gap: 2 }}>
        <PageBackButton
          onBack={() =>
            navigate({
              to: "/project/$projectCode/crf",
              params: { projectCode },
            })
          }
        />
        <Typography variant="h6">{t("agentMission.title")}</Typography>
        <Box sx={{ flexGrow: 1 }} />
        <Button
          variant="contained"
          size="small"
          disabled={startMissions.isPending}
          onClick={() => startMissions.mutate()}
        >
          {t("agentMission.startAll")}
        </Button>
      </Box>

      {missionsQuery.isError && (
        <Alert severity="error">{errorMessage(missionsQuery.error)}</Alert>
      )}
      {startError && <Alert severity="error">{errorMessage(startError)}</Alert>}

      <Paper variant="outlined" sx={{ p: 1 }}>
        <AgentMissionList
          rows={missions}
          loading={missionsQuery.isFetching}
          onStart={(mission) => startMission.mutate(mission.id)}
        />
      </Paper>
    </Box>
  );
}
