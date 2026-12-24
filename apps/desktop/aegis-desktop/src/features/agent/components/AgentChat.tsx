import { forwardRef, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Box } from "@aegis/ui/mui";
import { useI18n, type TranslationKey } from "@aegis/ui/i18n";
import { ChatBox, type ChatConversationListProps } from "@aegis/ui/chat";

import { queryKeys, useQueryClient } from "../../../shared/query";
import type { RunningTurnView } from "../../../shared/api";

import { createAgentChatAdapter } from "../data/agentChat";
import {
  toChatConversation,
  useListConversations,
  withRunningReply,
  type ChatMessage,
} from "../data/conversations";
import { runningTurnIn, runningTurns } from "../data/runningTurns";

import { AgentConversations } from "./AgentConversations";
import { AgentAdapterProvider, AgentSendButton } from "./AgentSendButton";
import { ChatThreadPane, FirstPromptProvider } from "./FirstPromptSender";

/**
 * The chat runtime labels a message's status and a tool call's state
 * through functions, so the catalogue is reached through a map rather
 * than through a key built at runtime.
 */
const MESSAGE_STATUS_LABEL: Record<string, TranslationKey> = {
  pending: "agent.chat.message.status.pending",
  sending: "agent.chat.message.status.sending",
  streaming: "agent.chat.message.status.streaming",
  sent: "agent.chat.message.status.sent",
  read: "agent.chat.message.status.read",
  error: "agent.chat.message.status.error",
  cancelled: "agent.chat.message.status.cancelled",
};

const TOOL_STATE_LABEL: Record<string, TranslationKey> = {
  "input-streaming": "agent.chat.toolState.running",
  "input-available": "agent.chat.toolState.running",
  "approval-requested": "agent.chat.toolState.awaitingApproval",
  "approval-responded": "agent.chat.toolState.running",
  "output-available": "agent.chat.toolState.completed",
  "output-error": "agent.chat.toolState.failed",
  "output-denied": "agent.chat.toolState.denied",
};

/**
 * The composer, withheld.
 *
 * The runtime renders its composer unconditionally, and it offers no flag
 * and no mode that takes it away. But the slot that holds the composer's
 * root takes a component — and a component that renders nothing is a
 * component that renders nothing. So a panel that is a reader has no
 * composer at all, rather than one that is there and out of the way.
 */
const NoComposer = forwardRef(function NoComposer() {
  return null;
});

export interface AgentChatProps {
  /**
   * The conversation the page names, if it names one.
   *
   * The page that mounts the chat is what names the conversation: the
   * address it is on does. The chat follows it, so that the user comes
   * back to the conversation they left.
   */
  conversationId?: string;
  /**
   * The conversation changed, and the page is to name it.
   */
  onConversationChange?: (conversationId: string | undefined) => void;
  /**
   * Whether the list of the user's conversations is shown beside the
   * thread.
   *
   * The list is the user's own sidebar. A page that has a sidebar of its
   * own does not want it beside the thread, and does not read it at all.
   */
  showConversationList?: boolean;
  /**
   * Whether the composer is offered.
   *
   * A panel that is a reader offers no composer: the conversation it
   * shows is a record of what was said, not a thread the user writes in.
   */
  showComposer?: boolean;
  /**
   * The custom agent the chat's turns run under, by its code.
   *
   * Absent means the turns run under no custom agent: they apply no
   * preamble and are offered every tool the desktop implements. A code
   * names the custom agent, and the turn runs with that agent's preamble
   * and that agent's tools.
   */
  customAgentCode?: string;
  /**
   * The prompt the chat sends for itself.
   *
   * A page that wants the agent to begin the work says what it wants
   * said, and the chat sends it as the turn's user message. A page that
   * names a conversation is continuing one, so the prompt is not sent.
   */
  initialPrompt?: string;
}

/**
 * The chat surface.
 *
 * The component owns the **adapter** it gives the runtime and the
 * conversation the runtime is showing. The runtime owns the transcript,
 * the streaming state and the composer; the page that mounts it owns
 * nothing but where it sits.
 *
 * The conversation list is the runtime's own list: the desktop hands it
 * the conversations the server holds and lets it select one. The
 * desktop's part is the pane around it — the control that starts a new
 * conversation and the control that removes one.
 */
export function AgentChat({
  conversationId,
  onConversationChange,
  showConversationList = true,
  showComposer = true,
  customAgentCode,
  initialPrompt,
}: AgentChatProps = {}) {
  const { t } = useI18n();
  const queryClient = useQueryClient();
  const { data: conversations } = useListConversations(showConversationList);

  // The conversation the runtime is showing. It is the server's own
  // conversation once one exists: the turn's first event names it, and
  // the list selects it.
  //
  // The page names the conversation when it names one — the address is
  // what the user came back to — and the chat keeps its own when the
  // page names none.
  const [ownConversationId, setOwnConversationId] = useState<
    string | undefined
  >(undefined);
  const activeConversationId = conversationId ?? ownConversationId;

  /** The conversation changed, and the page is to name it. */
  const selectConversation = useCallback(
    (id: string | undefined) => {
      setOwnConversationId(id);
      onConversationChange?.(id);
    },
    [onConversationChange],
  );

  // The adapter is built once: rebuilding it would drop the
  // conversation, and the conversation lives for the whole session.
  // `t` changes with the locale, so the one string the adapter reads
  // late is kept in a ref instead of being captured.
  const fallbackErrorMessage = useRef(t("agent.chat.error.generic"));
  useEffect(() => {
    fallbackErrorMessage.current = t("agent.chat.error.generic");
  }, [t]);

  // The custom agent is read late too, so that a change to it does not
  // rebuild the adapter — and with it, the conversation.
  const customAgentCodeRef = useRef(customAgentCode);
  useEffect(() => {
    customAgentCodeRef.current = customAgentCode;
  }, [customAgentCode]);

  const adapter = useMemo(
    () =>
      createAgentChatAdapter({
        queryClient,
        onConversationId: (conversationId) => {
          selectConversation(conversationId);
        },
        fallbackErrorMessage: () => fallbackErrorMessage.current,
        customAgentCode: () => customAgentCodeRef.current,
      }),
    [queryClient, selectConversation],
  );

  // The prompt the chat sends for itself. A page that names a
  // conversation is continuing one, so it is not sent.
  const firstPrompt = conversationId === undefined ? initialPrompt : undefined;

  // The conversation that was last used opens with the application, so
  // that the user resumes rather than starts over.
  const openedRef = useRef(false);
  useEffect(() => {
    if (openedRef.current) return;
    // The list is what chooses the conversation when nothing else names
    // one. With no list, nothing names one.
    if (!showConversationList) return;
    if (conversations === undefined) return;
    openedRef.current = true;
    // The address names the conversation: the user came back to it,
    // and it is not ours to choose.
    if (conversationId !== undefined) return;
    selectConversation(conversations[0]?.id);
  }, [conversationId, conversations, selectConversation, showConversationList]);

  // The turns that are running, and the replies they are answering.
  //
  // The store outlives this view: the reply carries on whether the
  // user is looking at it or not.
  const [turns, setTurns] = useState<RunningTurnView[]>([]);
  useEffect(() => {
    const read = (): void => setTurns(runningTurns.running());
    read();
    return runningTurns.subscribe(read);
  }, []);

  // The conversations the runtime holds. The server's order is the one
  // the user sees: the most recently used first.
  //
  // A conversation whose reply is still arriving says so, and shows
  // what that reply has said so far.
  const chatConversations = useMemo(
    () =>
      (conversations ?? []).map((summary) =>
        toChatConversation(summary, runningTurnIn(turns, summary.id)),
      ),
    [conversations, turns],
  );

  // The transcript is **ours**, not the runtime's: a reply that is
  // still arriving is folded into it, and the runtime is told what the
  // thread holds.
  const [runtimeMessages, setRuntimeMessages] = useState<ChatMessage[]>([]);

  // The thread follows the conversation.
  //
  // The thread is ours, and the runtime does not empty it for us: it
  // loads a conversation's messages and leaves the rest to whoever
  // holds the thread. So the messages that belong to another
  // conversation are dropped here — otherwise the previous
  // conversation's transcript would sit in the thread until the new one
  // arrived.
  //
  // A message the user has just sent belongs to the conversation that
  // is being opened: it has no conversation of its own yet, and the
  // turn names it when it starts. So it is kept.
  //
  // A layout effect, so that the thread is emptied before the runtime
  // reads anything: the read is asynchronous, and an ordinary effect
  // would run after it.
  useLayoutEffect(() => {
    setRuntimeMessages((current) =>
      current.every(
        (message) =>
          message.conversationId === activeConversationId ||
          message.conversationId === undefined,
      )
        ? current
        : [],
    );
  }, [activeConversationId]);

  // The reply that is still arriving in the open conversation.
  const liveReply = useMemo(
    () =>
      activeConversationId === undefined
        ? undefined
        : runningTurnIn(turns, activeConversationId),
    [turns, activeConversationId],
  );

  const messages = useMemo(
    () => withRunningReply(runtimeMessages, liveReply),
    [runtimeMessages, liveReply],
  );

  // Read through a ref, so that the pane and the list inside it keep
  // their identity while a turn runs.
  const conversationsRef = useRef(conversations);
  useEffect(() => {
    conversationsRef.current = conversations;
  }, [conversations]);

  /**
   * Start a new conversation.
   *
   * Nothing is created on the server: the conversation comes into being
   * when something is said in it, and it takes that first message as
   * its title.
   */
  const startNewConversation = useCallback(() => {
    selectConversation(undefined);
  }, [selectConversation]);

  /**
   * A conversation was removed. When it was the open one, the next
   * conversation opens in its place — or a fresh, empty conversation
   * when none remains.
   */
  const handleConversationRemoved = useCallback(
    (removedId: string) => {
      if (activeConversationId !== removedId) return;
      const next = conversationsRef.current?.find(
        (conversation) => conversation.id !== removedId,
      );
      selectConversation(next?.id);
    },
    [activeConversationId, selectConversation],
  );

  /**
   * The turn is over. The conversation's title and its place in the
   * list have both moved, so both are read again.
   */
  const handleFinish = useCallback(() => {
    void queryClient.invalidateQueries({
      queryKey: queryKeys.agent.conversations(),
    });
  }, [queryClient]);

  const conversationsPane = useCallback(
    (listProps: ChatConversationListProps) => (
      <AgentConversations
        listProps={listProps}
        onNewConversation={startNewConversation}
        onConversationRemoved={handleConversationRemoved}
      />
    ),
    [handleConversationRemoved, startNewConversation],
  );

  const slots = useMemo(
    () => ({
      conversationList: conversationsPane,
      // The runtime ships no stop control, so the composer's button is
      // the desktop's own: it sends, and it stops while a reply is
      // streaming.
      composerSendButton: AgentSendButton,
      // A panel that is a reader offers no composer at all.
      ...(showComposer ? {} : { composerRoot: NoComposer }),
      // The thread pane carries the sender of the first prompt, so
      // that the prompt goes out through the runtime.
      threadPane: ChatThreadPane,
    }),
    [conversationsPane, showComposer],
  );

  return (
    <Box
      sx={{
        display: "flex",
        flexDirection: "column",
        // The chat takes the room the page leaves it, and no more: the
        // transcript scrolls inside it and the composer stays put.
        // A percentage height against an auto-height parent is `auto`,
        // so a chat that is not given a height grows with its
        // transcript instead of scrolling inside it.
        flex: 1,
        height: "100%",
        minHeight: 0,
        border: 1,
        borderColor: "divider",
        borderRadius: 1,
        overflow: "hidden",
      }}
    >
      <FirstPromptProvider value={firstPrompt}>
      <AgentAdapterProvider value={adapter}>
          <ChatBox
            adapter={adapter}
            variant="compact"
            density="compact"
            // The thread is ours: the runtime is told what it holds,
            // and the reply that is still arriving is folded into it.
            messages={messages}
            onMessagesChange={setRuntimeMessages}
            // The runtime scopes a reply to the active conversation, so the
            // id the server named is handed to it as soon as it is known.
            activeConversationId={activeConversationId}
            onActiveConversationChange={selectConversation}
            onFinish={handleFinish}
            conversations={chatConversations}
            slots={slots}
            features={{
              // The conversation list is the runtime's own: it holds the
              // conversations and selects one. The desktop's pane adds the
              // control that starts a new one and the one that removes it.
              // A page with a sidebar of its own has no use for it, and the
              // runtime omits the pane entirely when it is off.
              conversationList: showConversationList,
              // This feature has no attachment pipeline.
              attachments: false,
              // The header titles the conversation, and the conversation does
              // not exist until the first message — so it would be an empty
              // bar over the empty state. Its actions belong to a
              // conversation list this feature does not have.
              conversationHeader: false,
              // The reply is in flight from the moment the user sends, which
              // is before the runtime knows that an assistant is replying.
              streamingIndicator: true,
              // There are no prompt suggestions to offer.
              suggestions: false,
            }}
            localeText={{
              composerInputPlaceholder: t("agent.chat.composer.placeholder"),
              composerInputAriaLabel: t("agent.chat.composer.ariaLabel"),
              composerSendButtonLabel: t("agent.chat.composer.send"),
              composerLandmarkLabel: t("agent.chat.composer.landmark"),
              threadLandmarkLabel: t("agent.chat.thread.landmark"),
              threadNoMessagesLabel: t("agent.chat.thread.empty"),
              // The empty state points the reader at the composer — and a
              // panel that is a reader has no composer to point at.
              threadNoMessagesHelperText: showComposer
                ? t("agent.chat.thread.emptyHelper")
                : t("agent.chat.thread.emptyHelper.readOnly"),
              messageListLabel: t("agent.chat.message.listLabel"),
              messageLabel: t("agent.chat.message.label"),
              messageActionsLabel: t("agent.chat.message.actionsLabel"),
              messageCopyButtonLabel: t("agent.chat.message.copy"),
              retryButtonLabel: t("agent.chat.message.retry"),
              messageAuthorUserLabel: t("agent.chat.message.user"),
              messageAuthorAssistantLabel: t("agent.chat.message.assistant"),
              messageAuthorSystemLabel: t("agent.chat.message.system"),
              messageReasoningLabel: t("agent.chat.message.reasoning"),
              messageReasoningStreamingLabel: t(
                "agent.chat.message.reasoningStreaming",
              ),
              messageToolInputLabel: t("agent.chat.message.toolInput"),
              messageToolOutputLabel: t("agent.chat.message.toolOutput"),
              genericErrorLabel: t("agent.chat.error.generic"),
              loadingLabel: t("agent.chat.loading"),
              scrollToBottomLabel: t("agent.chat.scrollToBottom"),
              conversationListLandmarkLabel: t("agent.conversations.list"),
              conversationListNoConversationsLabel: t(
                "agent.conversations.empty",
              ),
              conversationHeaderMenuLabel: t("agent.conversations.list"),
              messageStatusLabel: (status) => {
                const key = MESSAGE_STATUS_LABEL[status];
                return key === undefined ? status : t(key);
              },
              toolStateLabel: (state) => {
                const key = TOOL_STATE_LABEL[state];
                return key === undefined ? state : t(key);
              },
            }}
            sx={{ flex: 1, minHeight: 0 }}
          />
        </AgentAdapterProvider>
      </FirstPromptProvider>
    </Box>
  );
}
