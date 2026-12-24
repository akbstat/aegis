import { useCallback, useMemo, useRef, useState } from "react";
import {
  Alert,
  Box,
  CircularProgress,
  Drawer,
  IconButton,
  Typography,
} from "@aegis/ui/mui";
import { Close as CloseIcon } from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";

import type { MissionKind } from "../../../shared/api";
import { errorMessage } from "../../../shared/api/error";
import { AgentChat } from "../../agent";

import {
  ASSIGNMENT_AGENT,
  ASSIGNMENT_OWNER,
  isNotFound,
  useAssignmentAgentMission,
  useAssignmentAttempts,
  useRecordAssignment,
} from "../data/assignments";
import { useIsProjectLeader } from "../data/leader";

interface MissionAssignmentDrawerProps {
  open: boolean;
  projectCode: string;
  /** The kind of mission the assignment is about. */
  kind: MissionKind;
  onClose: () => void;
}

/**
 * The drawer that asks the agent to staff the project's missions.
 *
 * It holds the chat surface, with the composer on — the leader keeps
 * talking to the agent — and with the list of the user's conversations
 * off, because the drawer is about this assignment and nothing else.
 *
 * The conversation is recorded, so that the leader comes back to it
 * rather than starting again: the assignment is an agent mission of
 * the assignment kind, and the conversation's id is on an attempt of
 * it. The assignment never reaches the agent mission controller — it is
 * a conversation the leader is having, not work in the controller's
 * queue.
 */
export function AutoMissionAssignmentDrawer({
  open,
  projectCode,
  kind,
  onClose,
}: MissionAssignmentDrawerProps) {
  const { t } = useI18n();

  // The drawer is the leader's: the staffing is the leader's to ask
  // for, and the server refuses the writes to anyone else.
  const isLeader = useIsProjectLeader(projectCode);
  const canAssign = isLeader === true;

  // The assignment that is already recorded, and the conversation it
  // happened in.
  const assignmentQuery = useAssignmentAgentMission(
    projectCode,
    kind,
    open && canAssign,
  );
  const attemptsQuery = useAssignmentAttempts(
    assignmentQuery.data?.id ?? null,
    open && canAssign,
  );

  /**
   * Whether the assignment has been recorded at all.
   *
   * The assignment may not be there yet, and that is not a failure: it
   * is the ordinary state of a project nobody has asked the agent to
   * staff.
   */
  const notRecorded = isNotFound(assignmentQuery.error);
  const failed = assignmentQuery.isError && !notRecorded;

  /**
   * The conversation the assignment is on.
   *
   * The attempt names the conversation the work happened in, so that is
   * where it is found.
   */
  const recovered = useMemo(
    () =>
      attemptsQuery.data?.find(
        (attempt) => attempt.owner === ASSIGNMENT_OWNER,
      )?.conversationId,
    [attemptsQuery.data],
  );

  const [chatConversationId, setChatConversationId] = useState<
    string | undefined
  >(undefined);
  const recorded = useRef<string | null>(null);
  const record = useRecordAssignment(projectCode, kind);

  const conversationId = chatConversationId ?? recovered;

  /**
   * The prompt the chat sends for itself.
   *
   * It is sent once, when the assignment is opened and there is no
   * conversation to continue.
   */
  const firstPrompt = useMemo(
    () =>
      t("missionAssignment.auto.prompt", {
        missionKind: kind,
        projectCode,
      }),
    [kind, projectCode, t],
  );

  /**
   * The chat named a conversation.
   *
   * A conversation that is not the one that was recovered is a new one:
   * it is the assignment's, and it is recorded.
   */
  const handleConversationChange = useCallback(
    (id: string | undefined) => {
      if (id === undefined) return;
      setChatConversationId(id);
      if (id === recovered) return;
      if (recorded.current === id) return;
      recorded.current = id;
      record.mutate(id);
    },
    [recovered, record],
  );

  /** Whether the drawer has settled: the assignment is known or not there. */
  const settled =
    assignmentQuery.isError ||
    (assignmentQuery.data !== undefined && attemptsQuery.data !== undefined);

  return (
    <Drawer
      anchor="right"
      open={open}
      onClose={onClose}
      slotProps={{ paper: { sx: { width: 640 } } }}
    >
      <Box
        sx={{
          p: 3,
          height: "100%",
          display: "flex",
          flexDirection: "column",
          gap: 2,
        }}
      >
        <Box
          sx={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
          }}
        >
          <Typography variant="h6">
            {t("missionAssignment.auto.title")}
          </Typography>
          <IconButton
            size="small"
            aria-label={t("common.close")}
            onClick={onClose}
          >
            <CloseIcon />
          </IconButton>
        </Box>

        {failed && (
          <Alert severity="error">
            {t("missionAssignment.auto.loadFailed", {
              message: errorMessage(assignmentQuery.error),
            })}
          </Alert>
        )}
        {record.isError && (
          <Alert severity="warning">
            {t("missionAssignment.auto.notRecorded", {
              message: errorMessage(record.error),
            })}
          </Alert>
        )}

        {!settled && !failed && (
          <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
            <CircularProgress />
          </Box>
        )}

        {settled && !failed && (
          <AgentChat
            conversationId={conversationId}
            onConversationChange={handleConversationChange}
            showConversationList={false}
            customAgentCode={ASSIGNMENT_AGENT}
            initialPrompt={conversationId === undefined ? firstPrompt : undefined}
          />
        )}
      </Box>
    </Drawer>
  );
}
