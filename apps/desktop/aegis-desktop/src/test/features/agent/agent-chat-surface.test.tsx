import "@testing-library/jest-dom/vitest";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { AegisI18nProvider } from "@aegis/ui/i18n";
import { AegisThemeProvider } from "@aegis/ui/theme";

// The real `Channel` asks the Tauri runtime to register a callback, so
// the test stands one in.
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

import { AgentChat } from "../../../features/agent";
import type { AgentSubscriptionEvent } from "../../../shared/api";
import { mockInvoke, theChannelFor } from "../../helpers/tauri-mock";
import { TestQueryProvider } from "../../helpers/test-query-provider";

/** The id of the conversation the server holds. */
const CONVERSATION_ID = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id of a conversation that holds nothing. */
const EMPTY_CONVERSATION_ID = "7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The title of that conversation: the first thing said in it. */
const TITLE = "how do I model a trial?";

/** A conversation as the server's list sends it. */
const held = {
  id: CONVERSATION_ID,
  title: TITLE,
  preview: null,
  currentLeafTurnId: null,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

/**
 * The subscription the desktop holds the running turns on.
 *
 * The store opens it once, and it outlives the view that opened it — so
 * it is opened once for the whole file, and the test keeps hold of it
 * across the tests that follow.
 */
function theSubscription():
  | { onmessage: (event: AgentSubscriptionEvent) => void }
  | undefined {
  return theChannelFor<AgentSubscriptionEvent>("agent_subscribe_turns");
}

/** The chat surface, with the given props. */
function renderChat(props: Record<string, unknown> = {}) {
  const result = render(
    <AegisThemeProvider>
      <AegisI18nProvider>
        <TestQueryProvider>
          <AgentChat {...props} />
        </TestQueryProvider>
      </AegisI18nProvider>
    </AegisThemeProvider>,
  );
  // The store opens the subscription when the chat mounts; take hold of
  // it while the record of it is still there.
  theSubscription();
  // The store outlives the chat, so a test does not begin with the last
  // test's reply still arriving.
  theSubscription()?.onmessage({ type: "snapshot", turns: [] });
  return result;
}

/** The control that starts a new conversation. */
function newConversationControl(): HTMLElement | null {
  return screen.queryByRole("button", { name: /new conversation/i });
}

beforeEach(() => {
  mockInvoke.mockReset();
  mockInvoke.mockImplementation(
    (command: string, args?: Record<string, unknown>) => {
      if (command === "list_agent_conversations") {
        return Promise.resolve([held]);
      }
      if (command === "get_agent_conversation") {
        const id = String(args?.conversationId);
        // The conversation that holds nothing.
        if (id === EMPTY_CONVERSATION_ID) {
          return Promise.resolve({
            id,
            ownerCode: "u1",
            title: "a conversation that holds nothing",
            currentLeafTurnId: null,
            createdAt: "2026-01-01T00:00:00Z",
            updatedAt: "2026-01-01T00:00:00Z",
            turns: [],
            activePath: [],
            summaries: [],
          });
        }
        return Promise.resolve({
          id,
          ownerCode: "u1",
          title: TITLE,
          currentLeafTurnId: "turn-1",
          createdAt: "2026-01-01T00:00:00Z",
          updatedAt: "2026-01-01T00:00:00Z",
          turns: [
            {
              id: "turn-1",
              parentTurnId: null,
              role: "user",
              createdAt: "2026-01-01T00:00:00Z",
              parts: [
                {
                  id: "part-1",
                  ordinal: 0,
                  kind: "text",
                  text: "the first thing said",
                  data: null,
                },
              ],
            },
          ],
          activePath: ["turn-1"],
          summaries: [],
        });
      }
      return Promise.resolve({});
    },
  );
});

afterEach(() => {
  cleanup();
  mockInvoke.mockReset();
});

describe("what the chat surface offers", () => {
  it("shows the list of the user's conversations and a composer by default", async () => {
    renderChat();

    expect(await screen.findByText(TITLE)).toBeInTheDocument();
    expect(newConversationControl()).not.toBeNull();
    // The composer is offered: the user can talk to the agent.
    expect(screen.getByRole("textbox")).toBeInTheDocument();
  });

  it("shows no list of the user's conversations when it is told not to", async () => {
    renderChat({
      conversationId: CONVERSATION_ID,
      showConversationList: false,
    });

    // The thread is there: the conversation it names was read.
    await waitFor(() => {
      expect(
        mockInvoke.mock.calls.some(
          ([command]) => command === "get_agent_conversation",
        ),
      ).toBe(true);
    });
    expect(await screen.findByText("the first thing said")).toBeInTheDocument();

    // The list of the user's conversations is not beside it.
    expect(newConversationControl()).toBeNull();
    expect(screen.queryByText(TITLE)).not.toBeInTheDocument();
    // And it was never fetched: the list is the user's own sidebar, and
    // this page has one of its own.
    expect(
      mockInvoke.mock.calls.some(
        ([command]) => command === "list_agent_conversations",
      ),
    ).toBe(false);
  });

  it("names no conversation of its own when it is told not to show the list", async () => {
    renderChat({ showConversationList: false });

    // Nothing names a conversation, so none is opened: the thread is
    // empty rather than showing the conversation that was last used.
    expect(await screen.findByText("No messages yet")).toBeInTheDocument();
    expect(screen.queryByText("the first thing said")).not.toBeInTheDocument();
  });

  it("offers no composer when it is told not to", async () => {
    renderChat({
      conversationId: CONVERSATION_ID,
      showComposer: false,
    });

    // The thread is there: the conversation it names was read.
    await waitFor(() => {
      expect(
        mockInvoke.mock.calls.some(
          ([command]) => command === "get_agent_conversation",
        ),
      ).toBe(true);
    });

    // There is no way to write into this conversation: the composer is
    // not there at all.
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    expect(
      screen.queryByPlaceholderText("Type a message"),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /send message/i }),
    ).not.toBeInTheDocument();
  });

  it("says nothing about typing when it offers no composer", async () => {
    renderChat({
      conversationId: EMPTY_CONVERSATION_ID,
      showComposer: false,
    });

    // The conversation is empty, and the empty state says so.
    expect(await screen.findByText("No messages yet")).toBeInTheDocument();
    // It does not point at a composer this panel does not have.
    expect(
      screen.queryByText("Type a message to get started"),
    ).not.toBeInTheDocument();
  });
});

describe("what the chat surface can be driven to do", () => {
  /** The prompt the chat was asked to send. */
  const PROMPT = "Assign crf missions for project AEGIS-1";

  /** The turns the chat asked the desktop to run. */
  function theTurns(): { command: string; args?: Record<string, unknown> }[] {
    return mockInvoke.mock.calls
      .filter(([command]) => command === "agent_send_message")
      .map(([command, args]) => ({
        command,
        args: args as Record<string, unknown> | undefined,
      }));
  }

  it("sends the first prompt it is given when it opens with no conversation", async () => {
    renderChat({ initialPrompt: PROMPT });

    await waitFor(() => {
      expect(theTurns().length).toBe(1);
    });

    expect(theTurns()[0]?.args?.text).toBe(PROMPT);
  });

  it("sends no first prompt when it is given a conversation to continue", async () => {
    renderChat({ conversationId: CONVERSATION_ID, initialPrompt: PROMPT });

    // The thread is there: the conversation it names was read.
    await waitFor(() => {
      expect(
        mockInvoke.mock.calls.some(
          ([command]) => command === "get_agent_conversation",
        ),
      ).toBe(true);
    });

    expect(theTurns().length).toBe(0);
  });

  it("sends no first prompt when it is given none", async () => {
    renderChat();

    expect(await screen.findByText(TITLE)).toBeInTheDocument();
    expect(theTurns().length).toBe(0);
  });

  it("runs its turns under the custom agent it is told to name", async () => {
    renderChat({ initialPrompt: PROMPT, customAgentCode: "mission-assignor" });

    await waitFor(() => {
      expect(theTurns().length).toBe(1);
    });

    expect(theTurns()[0]?.args?.customAgentCode).toBe("mission-assignor");
  });

  it("names no custom agent when it is told to name none", async () => {
    renderChat({ initialPrompt: PROMPT });

    await waitFor(() => {
      expect(theTurns().length).toBe(1);
    });

    expect(theTurns()[0]?.args?.customAgentCode).toBeUndefined();
  });
});
