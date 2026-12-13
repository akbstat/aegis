import { QueryClient } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";

// The real `Channel` asks the Tauri runtime to register a callback, so
// the test stands one in. The stand-in keeps the handler the adapter
// hands it, which is how the test delivers the turn's events.
vi.mock("@tauri-apps/api/core", () => {
  class Channel<T> {
    onmessage: (response: T) => void = () => undefined;
    constructor(onmessage?: (response: T) => void) {
      if (onmessage) {
        this.onmessage = onmessage;
      }
    }
    toJSON(): string {
      return "__CHANNEL__:1";
    }
  }
  return { invoke: vi.fn(), Channel };
});

import {
  createAgentChatAdapter,
  runningTurns,
  type AgentChatAdapter,
  type ChatAdapter,
} from "../../../features/agent";
import type { AgentChatEvent } from "../../../shared/api";
import { mockCommands, mockInvoke } from "../../helpers/tauri-mock";

/** The id the runtime minted for the user's message. */
const TURN_ID = "3f6c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id the server gave the conversation it created. */
const CONVERSATION_ID = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id the desktop gave the reply's turn. */
const REPLY_TURN_ID = "7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id of the system turn that roots the conversation's tree. */
const SYSTEM_TURN_ID = "11111111-1111-4111-8111-111111111111";
/** The id of the user's turn on the active branch. */
const USER_TURN_ID = "22222222-2222-4222-8222-222222222222";
/** The id of the agent's turn on the active branch. */
const AGENT_TURN_ID = "33333333-3333-4333-8333-333333333333";

type SendInput = Parameters<ChatAdapter["sendMessage"]>[0];
type MockChannel = { onmessage: (event: AgentChatEvent) => void };

/**
 * The query client the adapter reads a conversation's tree through.
 *
 * It is a fresh one per test, so that one test's conversation does not
 * answer another's.
 */
function makeQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
}

function makeAdapter(): AgentChatAdapter {
  return createAgentChatAdapter({
    queryClient: makeQueryClient(),
    fallbackErrorMessage: () => "the turn failed",
  });
}

function sendInput(
  text: string,
  signal?: AbortSignal,
  conversationId?: string,
): SendInput {
  return {
    ...(conversationId === undefined ? {} : { conversationId }),
    message: {
      id: TURN_ID,
      role: "user",
      parts: [{ type: "text", text }],
      createdAt: "2026-01-01T00:00:00.000Z",
    } as SendInput["message"],
    messages: [],
    signal: signal ?? new AbortController().signal,
  };
}

/**
 * Start a turn. The command is invoked synchronously, so the channel
 * the adapter handed to it is there to be picked up.
 */
function startTurn(adapter: ChatAdapter, text = "hello") {
  const promise = adapter.sendMessage(sendInput(text));
  const args = mockInvoke.mock.calls[mockInvoke.mock.calls.length - 1][1] as
    | Record<string, unknown>
    | undefined;
  return { promise, args, channel: args?.channel as MockChannel };
}

async function readAll(
  stream: ReadableStream<unknown>,
): Promise<Record<string, unknown>[]> {
  const reader = stream.getReader();
  const chunks: Record<string, unknown>[] = [];
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value as Record<string, unknown>);
  }
  return chunks;
}

/**
 * A conversation as the server sends it back: the system turn that
 * roots the tree, the user's turn below it, and the agent's reply.
 */
function conversationBody() {
  return {
    id: CONVERSATION_ID,
    ownerCode: "u1",
    title: "hello",
    currentLeafTurnId: AGENT_TURN_ID,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:02:00Z",
    turns: [
      {
        id: SYSTEM_TURN_ID,
        parentTurnId: null,
        role: "system",
        createdAt: "2026-01-01T00:00:00Z",
        parts: [
          {
            id: "44444444-4444-4444-8444-444444444444",
            ordinal: 0,
            kind: "text",
            text: "Be brief.",
            data: null,
          },
        ],
      },
      {
        id: USER_TURN_ID,
        parentTurnId: SYSTEM_TURN_ID,
        role: "user",
        createdAt: "2026-01-01T00:01:00Z",
        parts: [
          {
            id: "55555555-5555-4555-8555-555555555555",
            ordinal: 0,
            kind: "text",
            text: "hello",
            data: null,
          },
        ],
      },
      {
        id: AGENT_TURN_ID,
        parentTurnId: USER_TURN_ID,
        role: "agent",
        createdAt: "2026-01-01T00:02:00Z",
        parts: [
          {
            id: "66666666-6666-4666-8666-666666666666",
            ordinal: 0,
            kind: "text",
            text: "the answer",
            data: null,
          },
          {
            id: "77777777-7777-4777-8777-777777777777",
            ordinal: 1,
            kind: "tool_call",
            text: null,
            data: { callId: "call-1", name: "list_projects", arguments: {} },
          },
          {
            id: "88888888-8888-4888-8888-888888888888",
            ordinal: 2,
            kind: "tool_result",
            text: null,
            data: { callId: "call-1", name: "list_projects", output: "[]" },
          },
        ],
      },
    ],
    activePath: [SYSTEM_TURN_ID, USER_TURN_ID, AGENT_TURN_ID],
    summaries: [],
  };
}

beforeEach(() => {
  mockInvoke.mockReset();
  // The turn is still running: the command resolves when it ends.
  mockInvoke.mockReturnValue(new Promise<never>(() => undefined));
});

describe("the agent's chat adapter", () => {
  it("sends the user's text with the runtime's own message id as the turn id", () => {
    const adapter = makeAdapter();
    startTurn(adapter, "hello");

    expect(mockInvoke).toHaveBeenCalledWith(
      "agent_send_message",
      expect.objectContaining({
        turnId: TURN_ID,
        text: "hello",
      }),
    );
    // No conversation yet: the server creates it with the first message.
    const args = mockInvoke.mock.calls[0][1] as Record<string, unknown>;
    expect(args.conversationId).toBeUndefined();
  });

  it("sends into the conversation the runtime hands it", () => {
    const adapter = makeAdapter();
    const promise = adapter.sendMessage(
      sendInput("again", undefined, CONVERSATION_ID),
    );
    const args = mockInvoke.mock.calls[0][1] as Record<string, unknown>;

    expect(args.conversationId).toBe(CONVERSATION_ID);
    void promise;
  });

  it("turns the started event into the runtime's start chunk, first in the stream", async () => {
    const adapter = makeAdapter();
    const { promise, channel } = startTurn(adapter);

    channel.onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    const stream = await promise;
    channel.onmessage({ type: "completed", turnId: REPLY_TURN_ID });
    const chunks = await readAll(stream);

    expect(chunks[0]).toEqual({
      type: "start",
      messageId: REPLY_TURN_ID,
      conversationId: CONVERSATION_ID,
    });
  });

  it("turns the text deltas into the runtime's text chunks, in order", async () => {
    const adapter = makeAdapter();
    const { promise, channel } = startTurn(adapter);

    channel.onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    const stream = await promise;
    channel.onmessage({ type: "textDelta", text: "Hello" });
    channel.onmessage({ type: "textDelta", text: " world" });
    channel.onmessage({ type: "completed", turnId: REPLY_TURN_ID });
    const chunks = await readAll(stream);

    expect(chunks.map((chunk) => chunk.type)).toEqual([
      "start",
      "text-start",
      "text-delta",
      "text-delta",
      "text-end",
      "finish",
    ]);
    expect(chunks[2]).toMatchObject({ delta: "Hello" });
    expect(chunks[3]).toMatchObject({ delta: " world" });
  });

  it("turns the reasoning deltas into the runtime's reasoning chunks", async () => {
    const adapter = makeAdapter();
    const { promise, channel } = startTurn(adapter);

    channel.onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    const stream = await promise;
    channel.onmessage({ type: "reasoningDelta", text: "thinking" });
    channel.onmessage({ type: "completed", turnId: REPLY_TURN_ID });
    const chunks = await readAll(stream);

    expect(chunks.map((chunk) => chunk.type)).toEqual([
      "start",
      "reasoning-start",
      "reasoning-delta",
      "reasoning-end",
      "finish",
    ]);
    expect(chunks[2]).toMatchObject({ delta: "thinking" });
  });

  it("turns a tool call into the runtime's tool chunks, and its result into the output", async () => {
    const adapter = makeAdapter();
    const { promise, channel } = startTurn(adapter);

    channel.onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    const stream = await promise;
    channel.onmessage({
      type: "toolCallStarted",
      callId: "call-1",
      name: "list_projects",
      arguments: { limit: 10 },
    });
    channel.onmessage({
      type: "toolCallFinished",
      callId: "call-1",
      name: "list_projects",
      output: "[]",
    });
    channel.onmessage({ type: "completed", turnId: REPLY_TURN_ID });
    const chunks = await readAll(stream);

    // The call arrives the way the model wrote it: the call starts,
    // the arguments come in pieces, and then they are all there.
    expect(chunks.map((chunk) => chunk.type)).toEqual([
      "start",
      "tool-input-start",
      "tool-input-delta",
      "tool-input-available",
      "tool-output-available",
      "finish",
    ]);
    expect(chunks[1]).toMatchObject({
      toolCallId: "call-1",
      toolName: "list_projects",
    });
    // The arguments travel as the JSON the model wrote: the runtime
    // draws the call's section only when the input is there.
    expect(chunks[3]).toMatchObject({
      toolCallId: "call-1",
      toolName: "list_projects",
      input: '{"limit":10}',
    });
    expect(chunks[4]).toMatchObject({ toolCallId: "call-1", output: "[]" });
  });

  it("fails the stream when the turn reports a failure", async () => {
    const adapter = makeAdapter();
    const { promise, channel } = startTurn(adapter);

    channel.onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    const stream = await promise;
    channel.onmessage({ type: "failed", message: "the model gave up" });

    await expect(readAll(stream)).rejects.toThrow("the model gave up");
  });

  it("turns the cancelled event into the runtime's abort chunk", async () => {
    const adapter = makeAdapter();
    const { promise, channel } = startTurn(adapter);

    channel.onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    const stream = await promise;
    channel.onmessage({ type: "cancelled", turnId: REPLY_TURN_ID });
    const chunks = await readAll(stream);

    // A stop is not a failure: the reply ends as cancelled.
    expect(chunks.map((chunk) => chunk.type)).toEqual(["start", "abort"]);
    expect(chunks[1]).toMatchObject({ messageId: REPLY_TURN_ID });
  });

  it("asks the desktop to cancel the turn when the desktop stops it", () => {
    const adapter = makeAdapter();
    startTurn(adapter);

    adapter.cancelTurn?.(TURN_ID);

    expect(mockInvoke).toHaveBeenCalledWith("agent_cancel_turn", {
      turnId: TURN_ID,
    });
  });

  it("keeps the turn running when the runtime stops reading", () => {
    const adapter = makeAdapter();
    startTurn(adapter);

    // The runtime's teardown — the chat unmounting, or another
    // conversation being chosen — ends up here. It stops the reading
    // of the reply, and nothing else: the model keeps working, and the
    // reply is persisted when the turn ends.
    adapter.stop?.();

    expect(mockInvoke).not.toHaveBeenCalledWith(
      "agent_cancel_turn",
      expect.anything(),
    );
  });

  it("reads a conversation's turns as the runtime's messages", async () => {
    mockCommands({
      get_agent_conversation: () => conversationBody(),
    });
    const adapter = makeAdapter();

    const result = await adapter.listMessages?.({
      conversationId: CONVERSATION_ID,
    });

    expect(result?.messages).toHaveLength(2);
    // The system turn holds the instructions, not something that was
    // said: it is not a message.
    expect(result?.messages[0]).toMatchObject({
      id: USER_TURN_ID,
      role: "user",
      conversationId: CONVERSATION_ID,
    });
    expect(result?.messages[1]).toMatchObject({
      id: AGENT_TURN_ID,
      role: "assistant",
    });
    // The agent's reply keeps its parts: the text it said and the tool
    // it called, with the tool's result.
    expect(result?.messages[1].parts).toEqual([
      { type: "text", text: "the answer", state: "done" },
      {
        type: "dynamic-tool",
        toolInvocation: {
          toolCallId: "call-1",
          toolName: "list_projects",
          state: "output-available",
          input: "{}",
          output: "[]",
        },
      },
    ]);
  });

  it("leaves the branches the conversation does not point at out", async () => {
    const body = conversationBody();
    // A second branch: a sibling of the agent's turn, off the user's.
    body.turns.push({
      id: "99999999-9999-4999-8999-999999999999",
      parentTurnId: USER_TURN_ID,
      role: "agent",
      createdAt: "2026-01-01T00:03:00Z",
      parts: [
        {
          id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
          ordinal: 0,
          kind: "text",
          text: "the other answer",
          data: null,
        },
      ],
    });
    mockCommands({ get_agent_conversation: () => body });
    const adapter = makeAdapter();

    const result = await adapter.listMessages?.({
      conversationId: CONVERSATION_ID,
    });

    expect(result?.messages.map((message) => message.id)).toEqual([
      USER_TURN_ID,
      AGENT_TURN_ID,
    ]);
  });

  it("rejects the send when the turn fails before it produced anything", async () => {
    mockInvoke.mockReturnValue(
      Promise.reject(new Error("no active credential")),
    );
    const adapter = makeAdapter();

    await expect(adapter.sendMessage(sendInput("hello"))).rejects.toThrow(
      "no active credential",
    );
  });

  it("stops enqueuing once the runtime has aborted the turn", async () => {
    const adapter = makeAdapter();
    const controller = new AbortController();
    const promise = adapter.sendMessage(sendInput("hello", controller.signal));
    const channel = mockInvoke.mock.calls[0][1].channel as MockChannel;

    channel.onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    const stream = await promise;
    controller.abort();
    channel.onmessage({ type: "textDelta", text: "too late" });

    const chunks = await readAll(stream);
    expect(chunks.map((chunk) => chunk.type)).toEqual(["start"]);
  });

  it("reads the conversation list again when the turn ends", async () => {
    // The turn's command resolves when the turn ends, and that is how
    // the desktop learns of it: the runtime does not always say so,
    // because it tears its stream down when the user looks away.
    let endTheTurn: (() => void) | undefined;
    mockInvoke.mockImplementation((command: string) => {
      if (command === "agent_send_message") {
        return new Promise((resolve) => {
          endTheTurn = () => resolve({});
        });
      }
      return Promise.resolve({});
    });
    const queryClient = makeQueryClient();
    const invalidate = vi.spyOn(queryClient, "invalidateQueries");
    const adapter = createAgentChatAdapter({
      queryClient,
      fallbackErrorMessage: () => "the turn failed",
    });
    const { promise, channel } = startTurn(adapter);

    channel.onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    const stream = await promise;
    channel.onmessage({ type: "completed", turnId: REPLY_TURN_ID });
    await readAll(stream);
    endTheTurn?.();
    await vi.waitFor(() =>
      expect(invalidate).toHaveBeenCalledWith(
        expect.objectContaining({ queryKey: expect.anything() }),
      ),
    );

    // The conversation is new to the list, so the list is read again.
    const keys = invalidate.mock.calls.map((call) => call[0]?.queryKey);
    expect(keys).toContainEqual(["agent", "conversations"]);
  });

  it("keeps the recorded reply when the desktop holds a preview of it", async () => {
    mockCommands({
      get_agent_conversation: () => conversationBody(),
    });
    // The desktop is holding a reply for the conversation: it is the
    // preview of one that is still arriving.
    runningTurns.subscribe(() => undefined);
    const subscription = mockInvoke.mock.calls.find(
      ([command]) => command === "agent_subscribe_turns",
    )?.[1]?.channel as { onmessage: (event: unknown) => void };
    subscription?.onmessage({
      type: "snapshot",
      turns: [
        {
          turnId: TURN_ID,
          replyTurnId: AGENT_TURN_ID,
          conversationId: CONVERSATION_ID,
          status: "streaming",
          parts: [{ kind: "text", text: "the answer", data: null }],
        },
      ],
    });
    const adapter = makeAdapter();

    const result = await adapter.listMessages?.({
      conversationId: CONVERSATION_ID,
    });

    // The recorded reply is the record: the desktop's preview does not
    // stand in front of it, and the reply is not shown twice.
    expect(result?.messages.map((message) => message.id)).toEqual([
      USER_TURN_ID,
      AGENT_TURN_ID,
    ]);
    expect(result?.messages[1].parts).toEqual([
      { type: "text", text: "the answer", state: "done" },
      {
        type: "dynamic-tool",
        toolInvocation: {
          toolCallId: "call-1",
          toolName: "list_projects",
          state: "output-available",
          input: "{}",
          output: "[]",
        },
      },
    ]);
  });
});
