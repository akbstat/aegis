import { useMemo, useState } from "react";
import { Alert, Box, Button, Chip, Paper, Typography } from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";
import { useNavigate, useParams, useSearch } from "@tanstack/react-router";

import { PageBackButton } from "../../agent";
import { errorMessage } from "../../../shared/api/error";
import type { MissionKind } from "../../../shared/api";

import { AgentMissionConversation, AgentMissionList } from "../components";
import {
  useAgentMissionConversation,
  useAgentMissions,
  useInterruptAgentMission,
  useStartAgentMission,
  useStartAgentMissions,
  useStopAgentMissions,
} from "../data";

/**
 * The agent mission page.
 *
 * The page is scoped to a project and to a kind of mission, and it says
 * which kind it is showing. The missions down the left are that project's
 * missions of that kind, each with the state of its work and the agent's
 * own account of what it did; the pane on the right is the conversation
 * the agent had about the mission that is selected.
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

  const [selectedId, setSelectedId] = useState<number | null>(null);
  const selected =
    missions.find((mission) => mission.id === selectedId) ?? null;
  const conversationQuery = useAgentMissionConversation(
    selected?.conversationId,
  );

  const startMission = useStartAgentMission(projectCode, kind);
  const startMissions = useStartAgentMissions(projectCode, kind);
  const interruptMission = useInterruptAgentMission(projectCode, kind);
  const stopMissions = useStopAgentMissions(projectCode, kind);

  const startError =
    startMission.error ??
    startMissions.error ??
    interruptMission.error ??
    stopMissions.error ??
    null;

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
        <Chip size="small" label={t(`agentMission.kind.${kind}`)} />
        <Box sx={{ flexGrow: 1 }} />
        <Button
          variant="contained"
          size="small"
          disabled={startMissions.isPending}
          onClick={() => startMissions.mutate()}
        >
          {t("agentMission.startAll")}
        </Button>
        <Button
          variant="outlined"
          size="small"
          color="error"
          disabled={stopMissions.isPending}
          onClick={() => stopMissions.mutate()}
        >
          {t("agentMission.stopAll")}
        </Button>
      </Box>

      {missionsQuery.isError && (
        <Alert severity="error">
          {t("agentMission.list.loadFailed", {
            message: errorMessage(missionsQuery.error),
          })}
        </Alert>
      )}
      {startError && <Alert severity="error">{errorMessage(startError)}</Alert>}

      <Box sx={{ display: "flex", gap: 2, alignItems: "flex-start" }}>
        <Paper variant="outlined" sx={{ p: 1, width: 360 }}>
          <AgentMissionList
            rows={missions}
            loading={missionsQuery.isFetching}
            selectedId={selectedId}
            onSelect={(mission) => setSelectedId(mission.id)}
            onStart={(mission) => startMission.mutate(mission.id)}
            onInterrupt={(mission) => interruptMission.mutate(mission.id)}
          />
        </Paper>

        <Paper variant="outlined" sx={{ p: 2, flex: 1, minHeight: 320 }}>
          {selected === null ? (
            <Typography color="text.secondary">
              {t("agentMission.conversation.noMission")}
            </Typography>
          ) : selected.failure != null ? (
            // The mission could not be worked on at all: the desktop
            // says what is missing and who has to make it right.
            <Alert severity="error">{selected.failure}</Alert>
          ) : selected.conversationId == null ? (
            <Typography color="text.secondary">
              {t("agentMission.conversation.notStarted")}
            </Typography>
          ) : conversationQuery.isError ? (
            <Alert severity="error">
              {errorMessage(conversationQuery.error)}
            </Alert>
          ) : (
            <AgentMissionConversation
              messages={conversationQuery.data ?? []}
            />
          )}
        </Paper>
      </Box>
    </Box>
  );
}
