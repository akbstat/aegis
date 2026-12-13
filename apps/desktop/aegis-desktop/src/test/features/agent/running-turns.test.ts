import { QueryClient } from "@tanstack/react-query";
import { beforeEach, describe, expect, it, vi } from "vitest";

// The real `Channel` asks the Tauri runtime to register a callback, so
// the test stands one in. The stand-in keeps the handler the desktop
// hands it, which is how the test delivers what the desktop says.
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
} from "../../../features/agent";
import type { AgentSubscriptionEvent } from "../../../shared/api";
import { mockCommands, mockInvoke } from "../../helpers/tauri-mock";

/** The id the runtime minted for the user's message. */
const TURN_ID = "3f6c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id the server gave the conversation it created. */
const CONVERSATION_ID = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id the desktop gave the reply's turn. */
const REPLY_TURN_ID = "7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";

type MockChannel = { onmessage: (event: AgentSubscriptionEvent) => void };

/**
 * The subscription the store opened.
 *
 * The store opens it once, and it outlives the view that opened it —
 * so it is opened once for the whole file, and the test keeps hold of
 * it across the tests that follow.
 */
let subscription: MockChannel | undefined;

function theSubscription(): MockChannel {
  if (subscription !== undefined) return subscription;
  const call = mockInvoke.mock.calls.find(
    ([command]) => command === "agent_subscribe_turns",
  );
  const args = call?.[1] as Record<string, unknown> | undefined;
  subscription = args?.channel as MockChannel;
  return subscription;
}

/**
 * Say that a reply is still arriving in a conversation.
 *
 * The reply is named by the id of the message that began it, and the
 * reply's own turn id is the id it is recorded under.
 */
function aReplyIsArriving(text: string): void {
  theSubscription().onmessage({
    type: "snapshot",
    turns: [
      {
        turnId: TURN_ID,
        replyTurnId: REPLY_TURN_ID,
        conversationId: CONVERSATION_ID,
        status: "streaming",
        parts: [{ kind: "text", text, data: null }],
      },
    ],
  });
}

function makeAdapter(): AgentChatAdapter {
  return createAgentChatAdapter({
    queryClient: new QueryClient({ defaultOptions: { queries: { retry: false } } }),
    fallbackErrorMessage: () => "the turn failed",
  });
}

beforeEach(() => {
  mockInvoke.mockReset();
  mockInvoke.mockImplementation(() => Promise.resolve({}));
  // Open the subscription, and take an empty snapshot, so that the
  // store starts from nothing.
  runningTurns.subscribe(() => undefined);
  theSubscription().onmessage({ type: "snapshot", turns: [] });
});

describe("the turns that are running", () => {
  it("holds the reply the desktop says is arriving", () => {
    aReplyIsArriving("half an answer");

    expect(runningTurns.in(CONVERSATION_ID)).toMatchObject({
      turnId: TURN_ID,
      replyTurnId: REPLY_TURN_ID,
    });
  });

  it("holds what the reply has said so far", () => {
    aReplyIsArriving("half an answer");

    expect(runningTurns.in(CONVERSATION_ID)?.parts).toEqual([
      { kind: "text", text: "half an answer", data: null },
    ]);
  });

  it("an update replaces the reply it is about", () => {
    aReplyIsArriving("half an answer");

    theSubscription().onmessage({
      type: "update",
      turnId: TURN_ID,
      replyTurnId: REPLY_TURN_ID,
      conversationId: CONVERSATION_ID,
      status: "streaming",
      parts: [{ kind: "text", text: "rather more of an answer", data: null }],
    });

    expect(runningTurns.in(CONVERSATION_ID)?.parts).toEqual([
      { kind: "text", text: "rather more of an answer", data: null },
    ]);
  });

  it("a conversation with no reply arriving has none", () => {
    aReplyIsArriving("half an answer");

    expect(runningTurns.in("some other conversation")).toBeUndefined();
  });

  it("a snapshot is the whole of what is running", () => {
    aReplyIsArriving("half an answer");

    theSubscription().onmessage({ type: "snapshot", turns: [] });

    expect(runningTurns.in(CONVERSATION_ID)).toBeUndefined();
  });
});

/**
 * A conversation as the server sends it back: a conversation with no
 * turns yet, so that the reply that is still arriving is the only
 * thing in the thread.
 */
function conversationBody() {
  return {
    id: CONVERSATION_ID,
    ownerCode: "u1",
    title: "hello",
    currentLeafTurnId: null,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
    turns: [],
    activePath: [],
    summaries: [],
  };
}

describe("a conversation that is opened", () => {
  it("shows the reply that is still arriving", async () => {
    aReplyIsArriving("half an answer");
    mockCommands({ get_agent_conversation: () => conversationBody() });
    const adapter = makeAdapter();

    const result = await adapter.listMessages?.({
      conversationId: CONVERSATION_ID,
    });

    // The reply that is still arriving is in the thread, marked as
    // arriving rather than as finished.
    expect(result?.messages).toHaveLength(1);
    expect(result?.messages[0]).toMatchObject({
      id: REPLY_TURN_ID,
      conversationId: CONVERSATION_ID,
      role: "assistant",
      status: "streaming",
    });
    expect(result?.messages[0].parts).toEqual([
      { type: "text", text: "half an answer", state: "streaming" },
    ]);
  });

  it("shows nothing extra when no reply is arriving", async () => {
    mockCommands({ get_agent_conversation: () => conversationBody() });
    const adapter = makeAdapter();

    const result = await adapter.listMessages?.({
      conversationId: CONVERSATION_ID,
    });

    expect(result?.messages).toHaveLength(0);
  });
});
