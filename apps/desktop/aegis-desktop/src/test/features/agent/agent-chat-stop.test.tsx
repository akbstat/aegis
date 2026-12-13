import "@testing-library/jest-dom/vitest";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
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
import type { AgentChatEvent, AgentSubscriptionEvent } from "../../../shared/api";
import { mockInvoke } from "../../helpers/tauri-mock";
import { TestQueryProvider } from "../../helpers/test-query-provider";

/** The id the server gave the conversation it created. */
const CONVERSATION_ID = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id the desktop gave the reply's turn. */
const REPLY_TURN_ID = "7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The title of another conversation the server holds. */
const OTHER_TITLE = "what studies exist?";

type MockChannel = { onmessage: (event: AgentChatEvent) => void };
type SubscriptionChannel = {
  onmessage: (event: AgentSubscriptionEvent) => void;
};

/**
 * The subscription the desktop holds the running turns on.
 *
 * The store opens it once, and it outlives the view that opened it —
 * so it is opened once for the whole file, and the test keeps hold of
 * it across the tests that follow.
 */
let subscription: SubscriptionChannel | undefined;

function theSubscription(): SubscriptionChannel {
  if (subscription !== undefined) return subscription;
  const call = mockInvoke.mock.calls.find(
    ([command]) => command === "agent_subscribe_turns",
  );
  const args = call?.[1] as Record<string, unknown> | undefined;
  subscription = args?.channel as SubscriptionChannel;
  return subscription;
}

/**
 * Render the chat, and start from nothing.
 *
 * The store outlives the chat, so the turns it is holding have to be
 * cleared: a test does not begin with the last test's reply arriving.
 */
function renderChat() {
  const result = render(
    <AegisThemeProvider>
      <AegisI18nProvider>
        <TestQueryProvider>
          <AgentChat />
        </TestQueryProvider>
      </AegisI18nProvider>
    </AegisThemeProvider>,
  );
  theSubscription().onmessage({ type: "snapshot", turns: [] });
  return result;
}

/** The channel the turn streams into. */
function theChannel(): MockChannel {
  const call = mockInvoke.mock.calls.find(
    ([command]) => command === "agent_send_message",
  );
  const args = call?.[1] as Record<string, unknown> | undefined;
  return args?.channel as MockChannel;
}

/** The id the turn is named by: the id of the message that began it. */
function theTurnId(): string {
  const call = mockInvoke.mock.calls.find(
    ([command]) => command === "agent_send_message",
  );
  const args = call?.[1] as Record<string, unknown> | undefined;
  return args?.turnId as string;
}

/**
 * Say that a reply is arriving in the conversation.
 *
 * The desktop is what knows: the turn is running, and the reply is on
 * its way.
 */
function aReplyIsArriving(): void {
  theSubscription().onmessage({
    type: "snapshot",
    turns: [
      {
        turnId: theTurnId(),
        replyTurnId: REPLY_TURN_ID,
        conversationId: CONVERSATION_ID,
        status: "streaming",
        parts: [],
      },
    ],
  });
}

beforeEach(() => {
  mockInvoke.mockReset();
  mockInvoke.mockImplementation((command: string) => {
    if (command === "list_agent_conversations") {
      return Promise.resolve([
        {
          id: CONVERSATION_ID,
          title: "how do I model a trial?",
          preview: null,
          currentLeafTurnId: null,
          createdAt: "2026-01-01T00:00:00Z",
          updatedAt: "2026-01-01T00:00:00Z",
        },
        {
          id: "7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
          title: OTHER_TITLE,
          preview: null,
          currentLeafTurnId: null,
          createdAt: "2026-01-01T00:00:00Z",
          updatedAt: "2026-01-01T00:00:00Z",
        },
      ]);
    }
    // The turn is still running: the command resolves when it ends.
    if (command === "agent_send_message") {
      return new Promise<never>(() => undefined);
    }
    return Promise.resolve({});
  });
});

afterEach(() => {
  cleanup();
});

describe("the reply can be stopped", () => {
  it("turns the send button into a stop button while the reply arrives", async () => {
    const user = userEvent.setup();
    renderChat();

    await user.type(screen.getByRole("textbox"), "hello");
    await user.click(screen.getByRole("button", { name: /send message/i }));
    await waitFor(() => expect(theChannel()).toBeDefined());
    theChannel().onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    aReplyIsArriving();

    // The reply is arriving, so the button is a stop.
    const stop = await screen.findByRole("button", { name: /stop the reply/i });
    expect(stop).toBeEnabled();
    expect(
      screen.queryByRole("button", { name: /send message/i }),
    ).not.toBeInTheDocument();
  });

  it("asks the desktop to cancel the turn when the stop is pressed", async () => {
    const user = userEvent.setup();
    renderChat();

    await user.type(screen.getByRole("textbox"), "hello");
    await user.click(screen.getByRole("button", { name: /send message/i }));
    await waitFor(() => expect(theChannel()).toBeDefined());
    theChannel().onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    aReplyIsArriving();

    const stopBtn = await screen.findByRole("button", { name: /stop the reply/i });
    await user.click(stopBtn);

    // The turn is named by the id of the message that began it — the
    // id the runtime minted and the desktop sent.
    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("agent_cancel_turn", {
        turnId: theTurnId(),
      });
    });
  });

  it("keeps the reply running when the chat is left", async () => {
    const user = userEvent.setup();
    const { unmount } = renderChat();

    await user.type(screen.getByRole("textbox"), "hello");
    await user.click(screen.getByRole("button", { name: /send message/i }));
    await waitFor(() => expect(theChannel()).toBeDefined());
    theChannel().onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    aReplyIsArriving();
    // The reply is arriving.
    await screen.findByRole("button", { name: /stop the reply/i });

    // The user looks away: the chat goes away.
    unmount();

    // The reply is not stopped. The model keeps writing it, and the
    // reply is persisted when it ends — so looking away does not cost
    // the user the answer.
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "agent_cancel_turn",
      expect.anything(),
    );
  });

  it("keeps the reply running when another conversation is chosen", async () => {
    const user = userEvent.setup();
    renderChat();

    await user.type(screen.getByRole("textbox"), "hello");
    await user.click(screen.getByRole("button", { name: /send message/i }));
    await waitFor(() => expect(theChannel()).toBeDefined());
    theChannel().onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    aReplyIsArriving();
    // The reply is arriving, so the runtime tears the stream down when
    // another conversation is chosen.
    await screen.findByRole("button", { name: /stop the reply/i });

    // The user looks at another conversation.
    await user.click(await screen.findByText(OTHER_TITLE));

    // The reply is not stopped either. Choosing another conversation
    // stops the *reading* of the reply, and nothing else.
    await waitFor(() => {
      expect(mockInvoke).not.toHaveBeenCalledWith(
        "agent_cancel_turn",
        expect.anything(),
      );
    });
  });

  it("offers a send, not a stop, in a conversation with no reply arriving", async () => {
    const user = userEvent.setup();
    renderChat();

    await user.type(screen.getByRole("textbox"), "hello");
    await user.click(screen.getByRole("button", { name: /send message/i }));
    await waitFor(() => expect(theChannel()).toBeDefined());
    theChannel().onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: REPLY_TURN_ID,
    });
    aReplyIsArriving();
    await screen.findByRole("button", { name: /stop the reply/i });

    // The user looks at another conversation: the reply that is
    // arriving is none of that conversation's business.
    await user.click(await screen.findByText(OTHER_TITLE));

    expect(
      await screen.findByRole("button", { name: /send message/i }),
    ).toBeInTheDocument();
  });
});
