import { Channel } from "@tauri-apps/api/core";
import type { QueryClient } from "@tanstack/react-query";
import type { ChatBoxProps } from "@aegis/ui/chat";

import { api, type AgentChatEvent } from "../../../shared/api";
import { queryKeys } from "../../../shared/query";

import { toChatMessages, withRunningReply } from "./conversations";
import { runningTurns } from "./runningTurns";

// The adapter the chat runtime drives.
//
// `ChatBox` is not a presentational component: it is the Material skin
// over a headless chat runtime that owns the transcript, the streaming
// state and the composer. The runtime is driven by an **adapter** — the
// object that connects the chat to the backend — and `sendMessage` is the
// only method it requires.
//
// The desktop does not depend on `@mui/x-chat-headless` directly: the
// shared UI package re-exports `@mui/x-chat`, and the adapter contract
// and the chunk vocabulary are both reachable from the `ChatBox`'s own
// prop type. Reading them off `ChatBoxProps` keeps the two halves from
// drifting apart.

/** The chat runtime's adapter contract. */
export type ChatAdapter = NonNullable<ChatBoxProps["adapter"]>;

/**
 * The desktop's adapter: the runtime's contract, and the one thing the
 * desktop adds to it.
 *
 * The runtime's contract can stop *reading* a reply, but it cannot stop
 * the turn itself: the runtime does not know that a turn is running, or
 * what it is called. The desktop's stop is a command that names the
 * turn, so the adapter carries it.
 */
export interface AgentChatAdapter extends ChatAdapter {
  /**
   * Stop the turn with this id.
   *
   * The turn is named by the id of the message that began it — the id
   * the runtime minted and the desktop sent — so a stop can be routed
   * even before the model has produced anything.
   *
   * The turn is named by the caller rather than remembered here: more
   * than one reply may be on its way at once, and the caller knows
   * which one it means.
   */
  cancelTurn?: (turnId: string) => void;
}

/**
 * One chunk of the runtime's chunk vocabulary, read off the adapter's own
 * signature. The runtime reads a stream of these out of `sendMessage`.
 */
export type ChatChunk = Awaited<
  ReturnType<ChatAdapter["sendMessage"]>
> extends ReadableStream<infer Chunk>
  ? Chunk
  : never;

/** The runtime's message, as the adapter receives it. */
export type ChatRuntimeMessage = Parameters<
  ChatAdapter["sendMessage"]
>[0]["message"];

export interface AgentChatAdapterOptions {
  /**
   * Called with the conversation's id as soon as the server names it.
   *
   * The conversation is the runtime's: the id it hands the adapter is
   * the one the turn belongs to, and the id the server names comes
   * back in the turn's first event.
   */
  onConversationId?: (conversationId: string) => void;
  /**
   * The message shown when a turn fails without a message of its own.
   *
   * It is read lazily rather than captured, so a locale change does not
   * have to rebuild the adapter — and with it, the conversation. It is
   * required because it is a user-visible string, and every one of those
   * is translated.
   */
  fallbackErrorMessage: () => string;
  /**
   * The custom agent the turns run under, by its code.
   *
   * Absent means the turns run under no custom agent: they apply no
   * preamble and are offered every tool the desktop implements. A code
   * names the custom agent, and the custom agent's preamble and tools
   * are the ones the turn runs with.
   *
   * It is read late rather than captured, so that a change to it does
   * not have to rebuild the adapter — and with it, the conversation.
   */
  customAgentCode?: () => string | undefined;
  /**
   * The query client the conversation's tree is read through, so that
   * the tree is fetched once and the removal of a conversation takes
   * its cached copy with it.
   */
  queryClient: QueryClient;
}

/**
 * The adapter the chat runtime drives.
 *
 * It owns one thing: the mapping from the desktop's events to the
 * runtime's chunk vocabulary. Everything else — the transcript, the
 * streaming state, the composer — belongs to the runtime.
 */
export function createAgentChatAdapter(
  options: AgentChatAdapterOptions,
): AgentChatAdapter {
  // The conversation the turn runs in.
  //
  // The runtime owns the conversation: the id it hands the adapter says
  // which conversation the turn belongs to, and the id the server names
  // comes back in the turn's first event.
  let currentConversationId: string | undefined;

  return {
    async listMessages({ conversationId }) {
      const conversation = await options.queryClient.fetchQuery({
        queryKey: queryKeys.agent.conversation(conversationId),
        queryFn: () => api.getAgentConversation(conversationId),
        // A conversation is read once and kept: the page that shows it
        // and the runtime that renders it read the same one, and it
        // would be read twice if the client's own staleness decided.
        staleTime: Infinity,
      });
      const messages = toChatMessages(conversation);
      // A reply that is still arriving is not in the transcript yet: it
      // is in the desktop's hands, and it is handed over here so that
      // the thread shows what has been said so far.
      //
      // It is folded in the way it is folded in everywhere else, so
      // that the recorded reply — which is the record — is not replaced
      // by the desktop's preview of it.
      const live = runningTurns.in(conversationId);
      return { messages: withRunningReply(messages, live) };
    },

    async sendMessage(input) {
      // The runtime mints the message id with `crypto.randomUUID()`, so
      // it is already a UUID and can be sent straight through as the
      // turn id the server stores: the rendered message and the
      // persisted turn are one row.
      const turnId = input.message.id;
      const text = messageText(input.message);
      // The conversation the turn belongs to. The runtime hands it over
      // as the active conversation; absent means "create one", and the
      // server names it in the turn's first event.
      const conversationId = input.conversationId;
      // The custom agent the turn runs under, when it runs under one.
      // The chat surface owns it and may change it, so it is read here
      // rather than captured when the adapter was built.
      const customAgentCode = options.customAgentCode?.();

      let controller: ReadableStreamDefaultController<ChatChunk>;
      let closed = false;
      const stream = new ReadableStream<ChatChunk>({
        start(c) {
          controller = c;
        },
        cancel() {
          closed = true;
        },
      });

      // The runtime's text and reasoning runs are open between their
      // start and end chunks. The desktop's events carry no "the text is
      // finished" marker, so a run is closed by whatever comes next.
      let textRun: string | undefined;
      let reasoningRun: string | undefined;
      let runCount = 0;
      const nextRunId = (prefix: string): string => {
        runCount += 1;
        return `${prefix}-${runCount}`;
      };

      // `ready` settles once the stream carries its first chunk — the
      // reply has started — or when the turn fails before producing
      // anything. The runtime waits for it before it reads the stream,
      // so a turn that never starts is reported against the user's own
      // message instead of vanishing.
      let opened = false;
      let resolveReady: () => void = () => undefined;
      let rejectReady: (reason: unknown) => void = () => undefined;
      const ready = new Promise<void>((resolve, reject) => {
        resolveReady = resolve;
        rejectReady = reject;
      });

      const enqueue = (chunk: ChatChunk): void => {
        if (closed) return;
        try {
          controller.enqueue(chunk);
        } catch {
          closed = true;
          return;
        }
        if (!opened) {
          opened = true;
          resolveReady();
        }
      };

      const closeTextRun = (): void => {
        if (textRun === undefined) return;
        const id = textRun;
        textRun = undefined;
        enqueue({ type: "text-end", id });
      };

      const closeReasoningRun = (): void => {
        if (reasoningRun === undefined) return;
        const id = reasoningRun;
        reasoningRun = undefined;
        enqueue({ type: "reasoning-end", id });
      };

      // The stream ends here: the turn is over, or the runtime's stop
      // button was pressed and no reply is coming.
      const close = (): void => {
        if (closed) return;
        closed = true;
        controller.close();
      };

      // The runtime's chunk vocabulary has no "error" chunk: a failure is
      // the stream itself failing, exactly as the reference AI SDK
      // adapter reports it. The runtime then marks the reply as failed
      // and shows the message under it.
      const fail = (error: Error): void => {
        if (closed) return;
        closed = true;
        controller.error(error);
      };

      const handleEvent = (event: AgentChatEvent): void => {
        switch (event.type) {
          case "started":
            currentConversationId = event.conversationId;
            options.onConversationId?.(event.conversationId);
            enqueue({
              type: "start",
              messageId: event.turnId,
              conversationId: event.conversationId,
            });
            break;
          case "textDelta": {
            closeReasoningRun();
            let id = textRun;
            if (id === undefined) {
              id = nextRunId("text");
              textRun = id;
              enqueue({ type: "text-start", id });
            }
            enqueue({ type: "text-delta", id, delta: event.text });
            break;
          }
          case "reasoningDelta": {
            closeTextRun();
            let id = reasoningRun;
            if (id === undefined) {
              id = nextRunId("reasoning");
              reasoningRun = id;
              enqueue({ type: "reasoning-start", id });
            }
            enqueue({ type: "reasoning-delta", id, delta: event.text });
            break;
          }
          case "toolCallStarted":
            closeTextRun();
            closeReasoningRun();
            enqueue({
              type: "tool-input-start",
              toolCallId: event.callId,
              toolName: event.name,
              dynamic: true,
            });
            // The arguments travel as the JSON the model wrote, and
            // they arrive the way it wrote them: in pieces, before the
            // call is complete. The text is what the call's summary
            // line shows while the section is collapsed, and a
            // collapsed section is a section that costs the row no
            // height — which is what keeps the card short enough for
            // the transcript to follow it.
            const argumentsText = JSON.stringify(event.arguments);
            for (const piece of splitText(argumentsText)) {
              enqueue({
                type: "tool-input-delta",
                toolCallId: event.callId,
                inputTextDelta: piece,
              });
            }
            enqueue({
              type: "tool-input-available",
              toolCallId: event.callId,
              toolName: event.name,
              input: argumentsText,
            });
            break;
          case "toolCallFinished":
            enqueue({
              type: "tool-output-available",
              toolCallId: event.callId,
              output: event.output,
            });
            break;
          case "completed":
            closeTextRun();
            closeReasoningRun();
            enqueue({ type: "finish", messageId: event.turnId });
            close();
            break;
          case "cancelled":
            // A stop is not a failure: the reply ends as cancelled, and
            // the answer that had arrived stays in the transcript.
            closeTextRun();
            closeReasoningRun();
            enqueue({ type: "abort", messageId: event.turnId });
            close();
            break;
          case "failed":
            closeTextRun();
            closeReasoningRun();
            fail(new Error(event.message));
            break;
        }
      };

      const channel = new Channel<AgentChatEvent>(handleEvent);

      /**
       * The turn is over.
       *
       * The turn added to the transcript, so the conversation's cached
       * tree is stale and is read again next time it is opened. The
       * conversation itself is new to the list — a conversation is made
       * by the first thing said in it — so the list is stale too.
       *
       * The list is read again here rather than when the runtime says
       * the turn is over, because the runtime does not always say so:
       * it tears its stream down when the user looks away, and a turn
       * that ends after that is never announced.
       */
      const forgetTurn = (): void => {
        const conversation = currentConversationId;
        currentConversationId = undefined;
        void options.queryClient.invalidateQueries({
          queryKey: queryKeys.agent.conversations(),
        });
        if (conversation !== undefined) {
          void options.queryClient.invalidateQueries({
            queryKey: queryKeys.agent.conversation(conversation),
          });
        }
      };

      void api
        .sendAgentMessage({
          ...(conversationId === undefined ? {} : { conversationId }),
          ...(customAgentCode === undefined
            ? {}
            : { customAgentCode }),
          turnId,
          text,
          channel,
        })
        .then(
          () => {
            // The turn is over. The `completed` event has closed the
            // stream; releasing `ready` only unblocks a caller that is
            // still waiting for the reply to start.
            forgetTurn();
            resolveReady();
          },
          (error: unknown) => {
            forgetTurn();
            const failure = toError(error, options);
            if (opened) {
              fail(failure);
            } else {
              // The turn failed before it produced anything.
              rejectReady(failure);
            }
          },
        );

      if (input.signal.aborted) {
        close();
        resolveReady();
      } else {
        input.signal.addEventListener(
          "abort",
          () => {
            close();
            resolveReady();
          },
          { once: true },
        );
      }

      await ready;
      return stream;
    },

    stop() {
      // Stopping the **reading** of a reply is the runtime's business:
      // it aborts the stream it is reading, and this is called after
      // it. The turn itself keeps working — the model is still writing
      // the answer, and the answer is persisted when the turn ends.
      //
      // Leaving the page and choosing another conversation both end up
      // here, and neither of them should cost the user the reply. So
      // the turn is not stopped here: `cancelTurn` stops it, and only
      // the desktop's own stop control calls that.
    },

    cancelTurn(turnId) {
      // The turn is named by the id of the message that began it — the
      // id the runtime minted and the desktop sent — so that a stop can
      // be routed even before the model has produced anything.
      void api.cancelAgentTurn(turnId).catch(() => undefined);
    },
  };
}

/** The text of the user's message, joined over its text parts. */
function messageText(message: ChatRuntimeMessage): string {
  let text = "";
  for (const part of message.parts) {
    if (part.type === "text") {
      text += part.text;
    }
  }
  return text;
}

/**
 * The text in pieces, the way a model writes it.
 *
 * Each piece is a word with the space that follows it, so the pieces
 * read as the text they came from.
 */
function splitText(text: string): string[] {
  return text.match(/\S+\s*/g) ?? [];
}

/**
 * The failure as an `Error`.
 *
 * The desktop's own error type is a tagged object carrying a `message`,
 * and the runtime reads an `Error`'s message — so the message is carried
 * over rather than dropped.
 */
function toError(
  error: unknown,
  options: AgentChatAdapterOptions,
): Error {
  if (error instanceof Error) return error;
  if (
    typeof error === "object" &&
    error !== null &&
    "message" in error &&
    typeof (error as { message: unknown }).message === "string"
  ) {
    return new Error((error as { message: string }).message);
  }
  return new Error(options.fallbackErrorMessage());
}
