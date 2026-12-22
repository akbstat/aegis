import { useMemo, useState, type ReactNode } from "react";
import { Alert, Box, Button, Chip, Paper, Typography } from "@aegis/ui/mui";
import { useI18n, type TranslationKey } from "@aegis/ui/i18n";
import { useNavigate, useParams, useSearch } from "@tanstack/react-router";

import { AgentChat, PageBackButton, useAgentConversation } from "../../agent";
import { useCurrentUser } from "../../auth";
import { errorMessage } from "../../../shared/api/error";
import type {
  AgentMissionAttemptViewResponse,
  AgentMissionKind,
  ApiError,
} from "../../../shared/api";

import { AgentMissionList } from "../components";
import {
  useAgentMissionAttempts,
  useAgentMissions,
  useInterruptAgentMission,
  useStartAgentMission,
  useStartAgentMissions,
  useStopAgentMissions,
} from "../data";

/**
 * The refusals the desktop's own controller makes.
 *
 * The desktop refuses a run the server's rules would refuse, and it names
 * the refusal with a code the page knows — so the page says it in the
 * reader's own words. Everything else, the server's own failures, is left
 * as it comes: it is the server's words about its own work.
 */
const REFUSALS: Record<string, TranslationKey> = {
  agent_mission_may_not_run: "agentMission.error.mayNotRun",
  agent_mission_may_not_lead: "agentMission.error.mayNotLead",
};

/**
 * The agent mission page.
 *
 * The page is scoped to a project and to a kind of mission, and it says
 * which kind it is showing. The missions down the left are that project's
 * missions of that kind, each with the state of its work; the pane on the
 * right is the conversation the agent had about the mission that is
 * selected.
 */
export function AgentMissionPage() {
  const { projectCode } = useParams({ strict: false }) as {
    projectCode: string;
  };
  const search = useSearch({ strict: false }) as { kind?: AgentMissionKind };
  const kind: AgentMissionKind = search.kind ?? "crf";
  const navigate = useNavigate();
  const { t } = useI18n();

  const missionsQuery = useAgentMissions(projectCode, kind);
  const missions = useMemo(
    () => missionsQuery.data ?? [],
    [missionsQuery.data],
  );

  const [selectedId, setSelectedId] = useState<string | null>(null);
  const selected =
    missions.find((mission) => mission.id === selectedId) ?? null;

  // The conversation is found through the attempt: the attempt is the
  // record of work actually done, and it names the conversation the work
  // happened in. Only the mission that is selected is asked about, so the
  // page stays quick however many forms the project has.
  const attemptsQuery = useAgentMissionAttempts(selectedId);
  const attempts = useMemo(
    () => attemptsQuery.data ?? [],
    [attemptsQuery.data],
  );
  const currentUser = useCurrentUser();
  const conversationId = useMemo(
    () => conversationOf(attempts, currentUser.data?.code),
    [attempts, currentUser.data?.code],
  );

  // The conversation is read here as well as by the chat surface, so that
  // the page can say that it could not be read. It is the chat surface's
  // own read — the same query, under the same key — so the conversation
  // is fetched once.
  const conversationQuery = useAgentConversation(conversationId);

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

  /**
   * What the page says about a failure.
   *
   * The desktop's own refusals are named by a code the page knows, so
   * they are said in the reader's own words. Everything else — the
   * server's own failures — is left as it comes: it is the server's
   * words about its own work.
   */
  const whatTheFailureSays = (error: ApiError): string => {
    const refusal = error.kind === "http" ? REFUSALS[error.code] : undefined;
    return refusal ? t(refusal) : errorMessage(error);
  };

  /**
   * What the page says about the selected mission, when there is no
   * conversation to show.
   *
   * A mission with no attempt has not been started, and the chat
   * surface's own empty state would read as an empty transcript rather
   * than as a mission that has not begun — so the page says it in its
   * own words.
   */
  const whatThePageSays = ((): ReactNode => {
    if (selected === null) {
      return (
        <Typography color="text.secondary">
          {t("agentMission.conversation.noMission")}
        </Typography>
      );
    }
    if (selected.failure != null) {
      // The mission could not be worked on at all: the desktop says
      // what is missing and who has to make it right.
      return <Alert severity="error">{selected.failure}</Alert>;
    }
    if (conversationId == null) {
      return (
        <Typography color="text.secondary">
          {t("agentMission.conversation.notStarted")}
        </Typography>
      );
    }
    if (conversationQuery.isError) {
      return (
        <Alert severity="error">
          {errorMessage(conversationQuery.error)}
        </Alert>
      );
    }
    return null;
  })();

  /**
   * The pane beside the list.
   *
   * The chat surface brings its own frame, so the pane that shows the
   * page's own words brings one too: the two read as the same kind of
   * thing beside each other.
   */
  const thePane =
    whatThePageSays === null ? (
      <AgentChat
        conversationId={conversationId}
        // The mission list is the sidebar on this page, and the
        // mission's conversation is the agent's record of what it did —
        // not the user's to write in.
        showConversationList={false}
        showComposer={false}
      />
    ) : (
      <Paper variant="outlined" sx={{ p: 2, flex: 1 }}>
        {whatThePageSays}
      </Paper>
    );

  return (
    <Box
      sx={{
        p: 4,
        display: "flex",
        flexDirection: "column",
        gap: 2,
        // The chat surface scrolls its transcript inside itself, so the
        // pane it sits in needs a height of its own — and the page is
        // what gives it one.
        height: "100vh",
        minHeight: 0,
      }}
    >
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
      {startError && (
        <Alert severity="error">{whatTheFailureSays(startError)}</Alert>
      )}

      <Box sx={{ display: "flex", gap: 2, flex: 1, minHeight: 0 }}>
        <Paper
          variant="outlined"
          sx={{ p: 1, width: 360, overflowY: "auto" }}
        >
          <AgentMissionList
            rows={missions}
            loading={missionsQuery.isFetching}
            selectedId={selectedId}
            onSelect={(mission) => setSelectedId(mission.id)}
            onStart={(mission) => {
              // Starting a mission brings its conversation into view:
              // the pane follows the work the user has just asked for.
              setSelectedId(mission.id);
              startMission.mutate(mission.id);
            }}
            onInterrupt={(mission) => interruptMission.mutate(mission.id)}
          />
        </Paper>

        <Box
          sx={{
            flex: 1,
            minHeight: 0,
            display: "flex",
            flexDirection: "column",
          }}
        >
          {thePane}
        </Box>
      </Box>
    </Box>
  );
}

/**
 * The conversation the mission's work happened in.
 *
 * The attempt names it. When the mission carries attempts from more than
 * one owner, the current user's own attempt is the one the user is
 * reading about, and the newest is the one to fall back on.
 */
function conversationOf(
  attempts: AgentMissionAttemptViewResponse[],
  userCode: string | undefined,
): string | undefined {
  if (attempts.length === 0) {
    return undefined;
  }
  const own = userCode
    ? attempts.find((attempt) => attempt.owner === userCode)
    : undefined;
  if (own) {
    return own.conversationId;
  }
  const newest = attempts.reduce((latest, attempt) =>
    attempt.createdAt > latest.createdAt ? attempt : latest,
  );
  return newest.conversationId;
}
