import { useState } from "react";
import {
  Box,
  Collapse,
  Paper,
  Typography,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import type { ChatMessage } from "../../agent";

export interface AgentMissionConversationProps {
  /** The conversation the agent had about the mission. */
  messages: ChatMessage[];
}

/**
 * The conversation the agent had about a mission.
 *
 * The panel is a reader: the mission's conversation is the agent's record
 * of what it did, and the page does not extend it. It shows the turns,
 * the reasoning and the tools the agent called with what they answered,
 * so that the user can check the work rather than take the agent's word
 * for it.
 */
export function AgentMissionConversation({
  messages,
}: AgentMissionConversationProps) {
  const { t } = useI18n();

  if (messages.length === 0) {
    return (
      <Typography color="text.secondary">
        {t("agentMission.conversation.empty")}
      </Typography>
    );
  }

  return (
    <Box sx={{ display: "flex", flexDirection: "column", gap: 2 }}>
      {messages.map((message) => (
        <Message key={message.id} message={message} />
      ))}
    </Box>
  );
}

/**
 * One turn of the conversation, with the parts the agent produced.
 */
function Message({ message }: { message: ChatMessage }) {
  const { t } = useI18n();
  const isUser = message.role === "user";

  return (
    <Paper
      variant="outlined"
      sx={{
        p: 2,
        backgroundColor: isUser ? "action.hover" : "background.paper",
      }}
    >
      <Typography variant="overline" color="text.secondary">
        {isUser ? t("agentMission.conversation.you") : t("agentMission.conversation.agent")}
      </Typography>
      {message.parts.map((part, index) => (
        <Part key={index} part={part} />
      ))}
    </Paper>
  );
}

/**
 * One part of a turn: the agent's words, its reasoning, or a tool it
 * called.
 */
function Part({ part }: { part: ChatMessage["parts"][number] }) {
  const { t } = useI18n();

  if (part.type === "text") {
    return (
      <Typography variant="body2" sx={{ whiteSpace: "pre-wrap" }}>
        {part.text}
      </Typography>
    );
  }

  if (part.type === "reasoning") {
    return <Reasoning text={part.text} />;
  }

  if (part.type === "dynamic-tool") {
    const { output, input } = part.toolInvocation;
    const body =
      typeof output === "string"
        ? output
        : typeof input === "string"
          ? input
          : "";
    return (
      <Box sx={{ mt: 1 }}>
        <Typography variant="overline" color="text.secondary">
          {t("agentMission.conversation.tool", {
            name: part.toolInvocation.toolName,
          })}
        </Typography>
        <Typography
          variant="body2"
          component="pre"
          sx={{ whiteSpace: "pre-wrap", fontFamily: "monospace", fontSize: 12 }}
        >
          {body}
        </Typography>
      </Box>
    );
  }

  return null;
}

/**
 * The agent's reasoning: shown, but out of the way until it is asked
 * for.
 */
function Reasoning({ text }: { text: string }) {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);

  return (
    <Box sx={{ mt: 1 }}>
      <Typography
        variant="caption"
        color="text.secondary"
        sx={{ cursor: "pointer" }}
        onClick={() => setOpen((was) => !was)}
      >
        {t("agentMission.conversation.reasoning")}
      </Typography>
      <Collapse in={open}>
        <Typography
          variant="body2"
          component="pre"
          sx={{ whiteSpace: "pre-wrap", fontFamily: "monospace", fontSize: 12 }}
        >
          {text}
        </Typography>
      </Collapse>
    </Box>
  );
}
