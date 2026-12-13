import { createContext, useContext } from "react";
import { IconButton } from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";
import { Stop } from "@aegis/ui/icons";
import { ChatComposerSendButton, type ChatComposerSendButtonProps } from "@aegis/ui/chat";
import { useChat } from "@aegis/ui/chat/core";

import type { AgentChatAdapter } from "../data/agentChat";
import { runningTurns } from "../data/runningTurns";

/**
 * The adapter the chat is driven by.
 *
 * The runtime's stop is not the desktop's stop. The runtime's abort
 * stops the **reading** of a reply, and the model keeps working — so
 * the reply would go on being written to a transcript nobody was
 * watching. The desktop's stop stops the turn itself, and it needs
 * the adapter to reach it.
 */
const AgentAdapterContext = createContext<AgentChatAdapter | undefined>(
  undefined,
);

export const AgentAdapterProvider = AgentAdapterContext.Provider;

/** The adapter the chat is driven by, when the chat has one. */
export function useAgentAdapter(): AgentChatAdapter | undefined {
  return useContext(AgentAdapterContext);
}

/**
 * The composer's button: send, and — while a reply is arriving in this
 * conversation — stop.
 *
 * The chat runtime ships **no stop control**: its send button is
 * merely disabled while a reply is streaming, so there is nothing on
 * the screen to press. The stop is the desktop's own, and it is two
 * things: the view stops reading the reply, and the model stops
 * working on it.
 *
 * Only this control stops the turn. Leaving the page, and choosing
 * another conversation, stop the reading and nothing else — so a reply
 * that is on its way is still on its way when the user comes back.
 *
 * The button is keyed off **this conversation's** reply rather than off
 * the runtime's streaming flag, which is global: a reply arriving in
 * another conversation is none of this one's business, and this one's
 * own reply is stopped here even after the user has been away.
 */
export function AgentSendButton(props: ChatComposerSendButtonProps) {
  const { t } = useI18n();
  const { activeConversationId, stopStreaming } = useChat();
  const adapter = useAgentAdapter();

  const arriving =
    activeConversationId === undefined
      ? undefined
      : runningTurns.in(activeConversationId);
  const isArriving = arriving !== undefined && arriving.status === "streaming";

  if (!isArriving) {
    return <ChatComposerSendButton {...props} />;
  }

  const stop = (): void => {
    // Stop the work, then stop the reading: the turn is named, and the
    // command that names it is the desktop's own.
    adapter?.cancelTurn?.(arriving.turnId);
    stopStreaming();
  };

  return (
    <IconButton
      onClick={stop}
      aria-label={t("agent.chat.composer.stop")}
      sx={(theme) => ({
        display: "inline-flex",
        alignItems: "center",
        justifyContent: "center",
        width: 36,
        height: 36,
        border: "none",
        borderRadius: "50%",
        backgroundColor: theme.palette.primary.main,
        color: theme.palette.primary.contrastText,
        cursor: "pointer",
        flexShrink: 0,
        marginInlineStart: "auto",
        "&:hover": { backgroundColor: theme.palette.primary.dark },
        "&:focus-visible": {
          outline: `2px solid ${theme.palette.primary.main}`,
          outlineOffset: 2,
        },
      })}
    >
      <Stop fontSize="inherit" />
    </IconButton>
  );
}
