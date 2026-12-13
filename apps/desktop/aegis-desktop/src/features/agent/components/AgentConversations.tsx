import { useCallback, useMemo, useState, type ComponentProps } from "react";
import {
  Box,
  Button,
  Dialog,
  DialogActions,
  DialogContent,
  DialogContentText,
  DialogTitle,
  IconButton,
  Tooltip,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";
import { Add, DeleteOutlined } from "@aegis/ui/icons";
import { ChatConversationList, type ChatConversationListProps } from "@aegis/ui/chat";

import { errorMessage } from "../../../shared/api/error";

import { useDeleteConversation, type ChatConversation } from "../data/conversations";
import { runningTurns } from "../data/runningTurns";

/** The props the chat runtime hands the conversation list's actions. */
type ItemActionsProps = ComponentProps<
  NonNullable<
    NonNullable<ChatConversationListProps["slots"]>["itemActions"]
  >
>;

/** The props the chat runtime hands the conversation list's badge. */
type UnreadBadgeProps = ComponentProps<
  NonNullable<
    NonNullable<ChatConversationListProps["slots"]>["unreadBadge"]
  >
>;

export interface AgentConversationsProps {
  /**
   * The list's own props, as the chat runtime hands them over.
   *
   * The runtime lays the pane out — beside the thread on a wide
   * window, and over it on a narrow one — so the list takes the props
   * it is given rather than laying itself out.
   */
  listProps: ChatConversationListProps;
  /**
   * Start a new conversation.
   *
   * Nothing is created on the server: the conversation comes into being
   * when something is said in it.
   */
  onNewConversation: () => void;
  /**
   * A conversation was removed. The open one may have to move.
   */
  onConversationRemoved: (conversationId: string) => void;
}

/**
 * The conversation list.
 *
 * The list is the chat runtime's — it holds the conversations, marks
 * the open one and selects another. This pane adds the two things the
 * runtime's list does not have: the control that starts a new
 * conversation, and the control that removes one.
 */
export function AgentConversations({
  listProps,
  onNewConversation,
  onConversationRemoved,
}: AgentConversationsProps) {
  const { t } = useI18n();
  const remove = useDeleteConversation();
  const [pendingRemoval, setPendingRemoval] = useState<ChatConversation | null>(
    null,
  );

  const requestRemoval = useCallback((conversation: ChatConversation) => {
    setPendingRemoval(conversation);
  }, []);

  const confirmRemoval = useCallback(() => {
    const conversation = pendingRemoval;
    setPendingRemoval(null);
    if (conversation === null) return;
    remove.mutate(conversation.id, {
      onSuccess: () => onConversationRemoved(conversation.id),
    });
  }, [onConversationRemoved, pendingRemoval, remove]);

  // The remove control sits in the row's actions, which the list
  // reveals on hover or focus.
  const itemActions = useMemo(
    () =>
      function RemoveConversationAction(props: ItemActionsProps) {
        // A conversation cannot be removed while a reply is still
        // arriving in it: the reply would have nowhere to land.
        const live = runningTurns.in(props.conversation.id);
        const busy = live !== undefined && live.status === "streaming";
        return (
          <Tooltip title={t("agent.conversations.remove")}>
            <span>
              <IconButton
                size="small"
                aria-label={t("agent.conversations.remove")}
                disabled={busy}
                onClick={(event) => {
                  // The row is a button too: the removal must not
                  // also select the conversation.
                  event.stopPropagation();
                  requestRemoval(props.conversation);
                }}
              >
                <DeleteOutlined fontSize="inherit" />
              </IconButton>
            </span>
          </Tooltip>
        );
      },
    [requestRemoval, t],
  );

  // The badge on a conversation whose reply is still arriving.
  //
  // The runtime's own badge is for a conversation with something
  // unread in it. This is the same idea — something is happening here
  // that the user has not seen — and the reply that is arriving is
  // what the badge is saying.
  const arrivingBadge = useMemo(
    () =>
      function ArrivingBadge(props: UnreadBadgeProps) {
        const live = runningTurns.in(props.conversation.id);
        if (live === undefined || live.status !== "streaming") return null;
        return (
          <Box
            role="status"
            aria-label={t("agent.conversations.arriving")}
            sx={{
              width: 8,
              height: 8,
              borderRadius: "50%",
              flexShrink: 0,
              bgcolor: "primary.main",
            }}
          />
        );
      },
    [t],
  );

  return (
    <Box
      sx={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
      }}
    >
      <Box sx={{ p: 1 }}>
        <Button
          fullWidth
          startIcon={<Add />}
          onClick={onNewConversation}
        >
          {t("agent.conversations.new")}
        </Button>
      </Box>
      <ChatConversationList
        {...listProps}
        // The row carries the conversation's title and nothing else.
        variant="compact"
        slots={{ ...listProps.slots, itemActions, unreadBadge: arrivingBadge }}
      />
      <Dialog
        open={pendingRemoval !== null}
        onClose={() => setPendingRemoval(null)}
      >
        <DialogTitle>{t("agent.conversations.remove.title")}</DialogTitle>
        <DialogContent>
          <DialogContentText>
            {t("agent.conversations.remove.confirm", {
              name: pendingRemoval?.title ?? "",
            })}
          </DialogContentText>
          {Boolean(remove.error) && (
            <DialogContentText sx={{ mt: 2, color: "error.main" }}>
              {t("agent.conversations.remove.failed", {
                message: errorMessage(remove.error),
              })}
            </DialogContentText>
          )}
        </DialogContent>
        <DialogActions>
          <Button onClick={() => setPendingRemoval(null)} disabled={remove.isPending}>
            {t("common.cancel")}
          </Button>
          <Button
            color="error"
            onClick={confirmRemoval}
            disabled={remove.isPending}
          >
            {t("common.confirm")}
          </Button>
        </DialogActions>
      </Dialog>
    </Box>
  );
}
