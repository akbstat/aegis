import { useCallback } from "react";
import { useNavigate, useSearch } from "@tanstack/react-router";
import { Box, Typography } from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import { AgentChat } from "../../agent";

/**
 * The home page.
 *
 * The chat's conversation is named by the address: the user comes back
 * to the conversation they left, and a conversation can be linked to.
 */
export function HomePage() {
  const { t } = useI18n();
  const search = useSearch({ strict: false }) as { conversation?: string };
  const navigate = useNavigate();

  /**
   * Name the conversation the chat is showing.
   *
   * The address is changed rather than replaced, so that the browser's
   * back arrow returns to the conversation before it.
   */
  const nameConversation = useCallback(
    (conversationId: string | undefined) => {
      navigate({
        to: "/",
        search: { conversation: conversationId },
      });
    },
    [navigate],
  );
  return (
    <Box
      sx={{
        p: 4,
        // The chat fills the pane it is given, so the page needs a
        // height of its own: a percentage height against an
        // auto-height parent is `auto`, and the chat would grow with
        // its transcript instead of scrolling inside it.
        height: "100vh",
        display: "flex",
        flexDirection: "column",
        gap: 3,
        minHeight: 0,
      }}
    >
      <Box>
        <Typography variant="h4" gutterBottom>
          {t("home.heading")}
        </Typography>
        <Typography variant="body1">{t("home.welcome")}</Typography>
      </Box>
      <Typography variant="h6">{t("agent.chat.title")}</Typography>
      <AgentChat
        conversationId={search.conversation}
        onConversationChange={nameConversation}
      />
    </Box>
  );
}
