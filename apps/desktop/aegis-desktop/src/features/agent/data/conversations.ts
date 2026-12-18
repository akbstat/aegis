import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { ChatBoxProps } from "@aegis/ui/chat";

import {
  api,
  type ApiError,
  type ConversationSummary,
  type ConversationView,
  type PartView,
  type RunningTurnView,
  type TurnStatus,
} from "../../../shared/api";
import { queryKeys } from "../../../shared/query";

// The conversations the server owns, and the chat runtime's vocabulary
// for them.
//
// The runtime's own entities are not exported by name from the chat
// package, so they are read off the adapter contract — the same way the
// adapter reads its chunk vocabulary off it. That keeps the two halves
// from drifting apart.

type ChatAdapter = NonNullable<ChatBoxProps["adapter"]>;

/** A conversation as the chat runtime holds it. */
export type ChatConversation = Awaited<
  ReturnType<NonNullable<ChatAdapter["listConversations"]>>
>["conversations"][number];

/** A message as the chat runtime holds it. */
export type ChatMessage = Awaited<
  ReturnType<NonNullable<ChatAdapter["listMessages"]>>
>["messages"][number];

/** One part of a message, as the chat runtime holds it. */
export type ChatMessagePart = ChatMessage["parts"][number];

/**
 * The conversations the server holds, most recently used first.
 *
 * The list is the server's: the desktop reads it and hands it to the
 * chat runtime, rather than holding a second copy of its own.
 *
 * It is not read at all when the caller has no use for it. The list is
 * the user's own sidebar, and a page with a sidebar of its own does not
 * show it beside the thread.
 */
export function useListConversations(enabled = true) {
  return useQuery<ConversationSummary[], ApiError>({
    queryKey: queryKeys.agent.conversations(),
    queryFn: () => api.listAgentConversations(),
    enabled,
  });
}

/**
 * A conversation, read by its id.
 *
 * The read is the chat surface's own: the adapter fetches the
 * conversation under this key, so a page that reads it as well shares
 * the one read rather than making a second.
 */
export function useAgentConversation(conversationId?: string | null) {
  return useQuery<ConversationView, ApiError>({
    queryKey: queryKeys.agent.conversation(conversationId ?? ""),
    queryFn: () => api.getAgentConversation(conversationId!),
    enabled: conversationId != null && conversationId !== "",
  });
}

/**
 * Remove a conversation, with its turns, its parts and its summaries.
 *
 * The conversation's own entry goes with it, so that reopening it does
 * not read a tree that is no longer there.
 */
export function useDeleteConversation() {
  const qc = useQueryClient();
  return useMutation<void, ApiError, string>({
    mutationFn: (id) => api.deleteAgentConversation(id),
    onSuccess: (_data, id) => {
      qc.invalidateQueries({ queryKey: queryKeys.agent.conversations() });
      qc.removeQueries({ queryKey: queryKeys.agent.conversation(id) });
    },
  });
}

/**
 * A conversation as the chat runtime holds it.
 *
 * The runtime's conversation carries a **title**, and the title is the
 * conversation's name — the first thing said in it. The server owns that
 * name, so the desktop reads it rather than computing one.
 */
export function toChatConversation(
  summary: ConversationSummary,
  live?: RunningTurnView,
): ChatConversation {
  const arriving = live !== undefined && live.status === "streaming";
  return {
    id: summary.id,
    title: summary.title,
    // The last thing said: what the reply that is still arriving has
    // said so far, so that the list shows there is something to come
    // back to.
    subtitle: arriving ? livePreview(live) : undefined,
    lastMessageAt: summary.updatedAt,
  };
}

/**
 * The last thing a reply that is still arriving has said.
 *
 * The last block of text is the last thing said, which is what the
 * server's own preview holds for a conversation that is not answering.
 */
export function livePreview(turn: RunningTurnView): string {
  const text = turn.parts
    .filter((part) => part.kind === "text" && part.text !== null)
    .map((part) => part.text ?? "")
    .join(" ")
    .trim();
  return text.length > 120 ? `${text.slice(0, 120)}…` : text;
}

/**
 * A conversation's turns as the chat runtime's messages.
 *
 * Only the conversation's **active branch** is read: the branch is the
 * line of talk the conversation points at, and its other branches stay
 * out of sight.
 *
 * The system turn holds the conversation's instructions rather than
 * something that was said, so it is not a message.
 */
export function toChatMessages(conversation: ConversationView): ChatMessage[] {
  const turns = new Map(conversation.turns.map((turn) => [turn.id, turn]));
  const messages: ChatMessage[] = [];

  for (const turnId of conversation.activePath) {
    const turn = turns.get(turnId);
    if (turn === undefined) continue;
    if (turn.role === "system") continue;
    messages.push({
      id: turn.id,
      conversationId: conversation.id,
      role: turn.role === "user" ? "user" : "assistant",
      parts: toChatParts(turn.parts),
      createdAt: turn.createdAt,
      status: turn.parts.some((part) => part.kind === "error")
        ? "error"
        : "sent",
    });
  }

  return messages;
}

/**
 * A part as the transcript holds it, and as a running reply holds it.
 *
 * The two are the same shape: a running reply's parts are the ones the
 * server would store.
 */
type PartLike = Pick<PartView, "kind" | "text" | "data">;

/**
 * A turn's parts as the chat runtime's parts.
 *
 * The transcript keeps a tool call and its result as two parts, and the
 * runtime keeps one part per call — the call and then its result. So
 * the two are folded together here, into the one part the runtime
 * renders.
 *
 * A reply that is still arriving is marked as streaming, so that it
 * reads as arriving rather than as finished.
 */
function toChatParts(
  parts: readonly PartLike[],
  streaming = false,
): ChatMessagePart[] {
  const mapped: ChatMessagePart[] = [];
  // Where each call's part sits, so that the result can complete it.
  const calls = new Map<string, number>();

  for (const part of parts) {
    switch (part.kind) {
      case "text":
        if (part.text !== null && part.text !== undefined) {
          mapped.push({
            type: "text",
            text: part.text,
            state: streaming ? "streaming" : "done",
          });
        }
        break;
      case "reasoning":
        if (part.text !== null && part.text !== undefined) {
          mapped.push({
            type: "reasoning",
            text: part.text,
            state: streaming ? "streaming" : "done",
          });
        }
        break;
      case "tool_call": {
        const call = toolCallOf(part);
        if (call === undefined) break;
        calls.set(call.callId, mapped.length);
        mapped.push({
          type: "dynamic-tool",
          toolInvocation: {
            toolCallId: call.callId,
            toolName: call.name,
            state: streaming ? "input-streaming" : "input-available",
            input: JSON.stringify(call.arguments ?? {}),
          },
        });
        break;
      }
      case "tool_result": {
        const result = toolResultOf(part);
        if (result === undefined) break;
        const index = calls.get(result.callId);
        if (index === undefined) break;
        const call = mapped[index];
        if (call.type !== "dynamic-tool") break;
        mapped[index] = {
          type: "dynamic-tool",
          toolInvocation: {
            ...call.toolInvocation,
            state: "output-available",
            output: result.output,
          },
        };
        break;
      }
      case "error": {
        // An error part is not the model's words, so it is not folded
        // into its bubble: the message carries the failure in its
        // status, and the message says what went wrong.
        const message = errorMessageOf(part);
        if (message !== undefined) {
          mapped.push({ type: "text", text: message, state: "done" });
        }
        break;
      }
    }
  }

  return mapped;
}

/**
 * A reply that is still arriving, as the chat runtime holds it.
 *
 * It is an ordinary message — the same shape a recorded reply has — so
 * that it renders as one: the same bubble, the same tool cards, the
 * same reasoning. It is marked as still arriving, so that the user can
 * tell it apart from a reply that is done.
 */
export function toRunningMessage(turn: RunningTurnView): ChatMessage {
  return {
    id: turn.replyTurnId ?? turn.turnId,
    conversationId: turn.conversationId ?? "",
    role: "assistant",
    parts: toChatParts(turn.parts, turn.status === "streaming"),
    status: liveMessageStatus(turn.status),
  };
}

/**
 * How a reply that was still arriving is marked once it has ended.
 *
 * A reply that is running is still arriving; one that finished is sent;
 * one that was stopped was cancelled; one that failed failed.
 */
function liveMessageStatus(status: TurnStatus): ChatMessage["status"] {
  switch (status) {
    case "streaming":
      return "streaming";
    case "cancelled":
      return "cancelled";
    case "failed":
      return "error";
    default:
      return "sent";
  }
}

/**
 * The thread's messages: the runtime's own, with the reply that is
 * still arriving folded in.
 *
 * The reply is the desktop's copy of it — the one the desktop keeps up
 * to date as the model writes — and it is folded in **in place** of
 * whatever the runtime is showing for that reply, so that the two
 * never appear side by side.
 *
 * The thread's own copy wins unless the desktop's is ahead of it: a
 * reply that has been written down is the record, and a preview of it
 * does not stand in front of the record.
 */
export function withRunningReply(
  messages: ChatMessage[],
  live: RunningTurnView | undefined,
): ChatMessage[] {
  if (live === undefined) return messages;
  const reply = toRunningMessage(live);
  const index = messages.findIndex((message) => message.id === reply.id);
  if (index === -1) return [...messages, reply];
  if (!isAhead(reply, messages[index])) return messages;
  const next = [...messages];
  next[index] = reply;
  return next;
}

/**
 * Whether the reply that is still arriving is ahead of the one the
 * thread already holds.
 *
 * It is ahead when it holds more of the reply: more parts, or the same
 * parts and more of the prose. The runtime's own copy is the one being
 * written into this very moment while the reply streams, and it is
 * never behind — so it wins until the desktop's copy overtakes it.
 */
function isAhead(reply: ChatMessage, held: ChatMessage): boolean {
  if (reply.parts.length !== held.parts.length) {
    return reply.parts.length > held.parts.length;
  }
  return proseLength(reply) > proseLength(held);
}

/**
 * How much a message has to say.
 *
 * Only the prose counts: it is what the model is writing, and it is
 * what says whether one copy of a reply is ahead of another.
 */
function proseLength(message: ChatMessage): number {
  return message.parts.reduce((total, part) => {
    if (part.type !== "text" && part.type !== "reasoning") return total;
    return total + part.text.length;
  }, 0);
}

/** The payload of a tool call's part. */
interface ToolCallPayload {
  callId: string;
  name: string;
  arguments?: unknown;
}

/** The payload of a tool result's part. */
interface ToolResultPayload {
  callId: string;
  name: string;
  output: string;
}

/** The payload of an error's part. */
interface ErrorPayload {
  message: string;
}

function toolCallOf(part: PartLike): ToolCallPayload | undefined {
  const data = part.data as Partial<ToolCallPayload> | null | undefined;
  if (data === null || data === undefined) return undefined;
  if (typeof data.callId !== "string" || typeof data.name !== "string") {
    return undefined;
  }
  return { callId: data.callId, name: data.name, arguments: data.arguments };
}

function toolResultOf(part: PartLike): ToolResultPayload | undefined {
  const data = part.data as Partial<ToolResultPayload> | null | undefined;
  if (data === null || data === undefined) return undefined;
  if (typeof data.callId !== "string" || typeof data.name !== "string") {
    return undefined;
  }
  return {
    callId: data.callId,
    name: data.name,
    output: typeof data.output === "string" ? data.output : "",
  };
}

function errorMessageOf(part: PartLike): string | undefined {
  const data = part.data as Partial<ErrorPayload> | null | undefined;
  if (data === null || data === undefined) return undefined;
  return typeof data.message === "string" ? data.message : undefined;
}
