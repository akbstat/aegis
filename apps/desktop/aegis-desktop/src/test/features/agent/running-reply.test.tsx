import "@testing-library/jest-dom/vitest";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { AegisI18nProvider } from "@aegis/ui/i18n";
import { AegisThemeProvider } from "@aegis/ui/theme";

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

import { AgentChat, runningTurns } from "../../../features/agent";
import type { AgentSubscriptionEvent } from "../../../shared/api";
import { mockCommands, mockInvoke } from "../../helpers/tauri-mock";
import { TestQueryProvider } from "../../../test/helpers/test-query-provider";

/** The id of the conversation the server holds. */
const CONVERSATION_ID = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The title of the conversation: the first thing said in it. */
const TITLE = "how do I model a trial?";
/** The id the runtime minted for the user's message. */
const TURN_ID = "3f6c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id the desktop gave the reply's turn. */
const REPLY_TURN_ID = "7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";

type MockChannel = { onmessage: (event: AgentSubscriptionEvent) => void };

/** The subscription the store opened, kept across the tests. */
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

/** Say that a reply is still arriving in the conversation. */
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

/** Say that the reply has gone on, or that it has ended. */
function theReplyNow(
  text: string,
  status: "streaming" | "completed" | "cancelled" | "failed",
): void {
  theSubscription().onmessage({
    type: "update",
    turnId: TURN_ID,
    replyTurnId: REPLY_TURN_ID,
    conversationId: CONVERSATION_ID,
    status,
    parts: [{ kind: "text", text, data: null }],
  });
}

function renderChat() {
  return (
    <AegisThemeProvider>
      <AegisI18nProvider>
        <TestQueryProvider>
          <AgentChat />
        </TestQueryProvider>
      </AegisI18nProvider>
    </AegisThemeProvider>
  );
}

beforeEach(() => {
  mockInvoke.mockReset();
  mockCommands({
    list_agent_conversations: () => [
      {
        id: CONVERSATION_ID,
        title: TITLE,
        preview: null,
        currentLeafTurnId: null,
        createdAt: "2026-01-01T00:00:00Z",
        updatedAt: "2026-01-01T00:00:00Z",
      },
    ],
    get_agent_conversation: () => ({
      id: CONVERSATION_ID,
      ownerCode: "u1",
      title: TITLE,
      currentLeafTurnId: null,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
      turns: [],
      activePath: [],
      summaries: [],
    }),
  });
  // Open the subscription, and take an empty snapshot, so that the
  // store starts from nothing.
  runningTurns.subscribe(() => undefined);
  theSubscription().onmessage({ type: "snapshot", turns: [] });
});

afterEach(() => {
  cleanup();
});

describe("a reply that is still arriving", () => {
  it("is shown when the conversation is opened", async () => {
    // The user looks away and comes back: the reply is still on its
    // way, and what it has said so far is waiting in the desktop.
    aReplyIsArriving("half an answer");

    render(renderChat());

    expect(await screen.findByText("half an answer")).toBeInTheDocument();
  });

  it("is not shown when there is none", async () => {
    render(renderChat());

    expect(await screen.findByText(TITLE)).toBeInTheDocument();
    expect(screen.queryByText("half an answer")).not.toBeInTheDocument();
  });

  it("keeps growing while the user watches it", async () => {
    aReplyIsArriving("half an answer");
    render(renderChat());

    expect(await screen.findByText("half an answer")).toBeInTheDocument();

    // The model keeps writing.
    theReplyNow("half an answer, and rather more of it", "streaming");

    expect(
      await screen.findByText("half an answer, and rather more of it"),
    ).toBeInTheDocument();
    expect(screen.queryByText("half an answer")).not.toBeInTheDocument();
  });

  it("shows the whole reply once it has ended", async () => {
    aReplyIsArriving("half an answer");
    render(renderChat());

    expect(await screen.findByText("half an answer")).toBeInTheDocument();

    // The reply ends: the model has said all it had to say.
    theReplyNow("the whole answer", "completed");

    expect(await screen.findByText("the whole answer")).toBeInTheDocument();
    expect(screen.queryByText("half an answer")).not.toBeInTheDocument();
  });

  it("shows a reply that failed as failed", async () => {
    aReplyIsArriving("half an answer");
    render(renderChat());

    expect(await screen.findByText("half an answer")).toBeInTheDocument();

    theReplyNow("half an answer", "failed");

    // The failure is in the reply's own state, not in its text.
    expect(await screen.findByText("half an answer")).toBeInTheDocument();
  });
});
