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

import { AgentChat, toChatConversation, toChatMessages } from "../../../features/agent";
import type {
  AgentChatEvent,
  AgentSubscriptionEvent,
  ConversationView,
} from "../../../shared/api";
import { mockInvoke } from "../../helpers/tauri-mock";
import { TestQueryProvider } from "../../helpers/test-query-provider";

/** The id of the first conversation the server holds. */
const CONVERSATION_1 = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id of the second conversation the server holds. */
const CONVERSATION_2 = "7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The title of the first conversation: the first thing said in it. */
const TITLE_1 = "how do I model a trial?";
/** The title of the second conversation. */
const TITLE_2 = "what studies exist?";

/** A conversation as the server's list sends it. */
function conversation(id: string, title: string) {
  return {
    id,
    title,
    preview: null,
    currentLeafTurnId: null,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
  };
}

/** The id of the system turn that roots the conversation's tree. */
const SYSTEM_TURN = "11111111-1111-4111-8111-111111111111";
/** The id of the user's turn on the active branch. */
const USER_TURN = "22222222-2222-4222-8222-222222222222";
/** The id of the agent's turn on the active branch. */
const AGENT_TURN = "33333333-3333-4333-8333-333333333333";

/** A conversation and its tree, as the server sends it back. */
function conversationTree(id: string, title: string): ConversationView {
  return {
    id,
    ownerCode: "u1",
    title,
    currentLeafTurnId: AGENT_TURN,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:02:00Z",
    turns: [
      {
        id: SYSTEM_TURN,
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
        id: USER_TURN,
        parentTurnId: SYSTEM_TURN,
        role: "user",
        createdAt: "2026-01-01T00:01:00Z",
        parts: [
          {
            id: "55555555-5555-4555-8555-555555555555",
            ordinal: 0,
            kind: "text",
            text: "and their missions?",
            data: null,
          },
        ],
      },
      {
        id: AGENT_TURN,
        parentTurnId: USER_TURN,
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
        ],
      },
    ],
    activePath: [SYSTEM_TURN, USER_TURN, AGENT_TURN],
    summaries: [],
  };
}

/** The conversations the server holds, and the removals it accepted. */
let held: { id: string; title: string }[] = [];
let removed: string[] = [];

/**
 * The subscription the desktop holds the running turns on.
 *
 * The store opens it once, and it outlives the view that opened it —
 * so it is opened once for the whole file, and the test keeps hold of
 * it across the tests that follow.
 */
let subscription:
  | { onmessage: (event: AgentSubscriptionEvent) => void }
  | undefined;

function theSubscription(): {
  onmessage: (event: AgentSubscriptionEvent) => void;
} {
  if (subscription !== undefined) return subscription;
  const call = mockInvoke.mock.calls.find(
    ([command]) => command === "agent_subscribe_turns",
  );
  const args = call?.[1] as Record<string, unknown> | undefined;
  subscription = args?.channel as {
    onmessage: (event: AgentSubscriptionEvent) => void;
  };
  return subscription;
}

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
  // The store opens the subscription when the chat mounts; take hold of
  // it while the record of it is still there.
  theSubscription();
  // The store outlives the chat, so a test does not begin with the
  // last test's reply still arriving.
  theSubscription().onmessage({ type: "snapshot", turns: [] });
  return result;
}

/** The remove control on each row. */
function removeControls(): HTMLElement[] {
  return screen.getAllByRole("button", { name: /remove conversation/i });
}

beforeEach(() => {
  mockInvoke.mockReset();
  held = [conversation(CONVERSATION_1, TITLE_1), conversation(CONVERSATION_2, TITLE_2)];
  removed = [];
  mockInvoke.mockImplementation(
    (command: string, args?: Record<string, unknown>) => {
      if (command === "list_agent_conversations") {
        return Promise.resolve(held);
      }
      if (command === "delete_agent_conversation") {
        const id = String(args?.conversationId);
        removed.push(id);
        held = held.filter((conversation) => conversation.id !== id);
        return Promise.resolve(undefined);
      }
      if (command === "get_agent_conversation") {
        const id = String(args?.conversationId);
        const found = held.find((conversation) => conversation.id === id);
        return Promise.resolve(
          conversationTree(id, found?.title ?? "a conversation"),
        );
      }
      // The turn is still running: the command resolves when it ends.
      if (command === "agent_send_message") {
        return new Promise<never>(() => undefined);
      }
      return Promise.resolve({});
    },
  );
});

afterEach(() => {
  cleanup();
});

describe("the conversation list", () => {
  it("shows one row per conversation, named by its title", async () => {
    renderChat();

    expect(await screen.findByText(TITLE_1)).toBeInTheDocument();
    expect(screen.getByText(TITLE_2)).toBeInTheDocument();
  });

  it("cuts a long title off rather than letting it push the rows", async () => {
    renderChat();

    const title = await screen.findByText(TITLE_1);
    const style = window.getComputedStyle(title);
    expect(style.overflow).toBe("hidden");
    expect(style.textOverflow).toBe("ellipsis");
    expect(style.whiteSpace).toBe("nowrap");
  });

  it("offers the control that starts a new conversation", async () => {
    renderChat();

    expect(
      await screen.findByRole("button", { name: /new conversation/i }),
    ).toBeInTheDocument();
  });

  it("empties the thread when a new conversation is started", async () => {
    const user = userEvent.setup();
    renderChat();
    // The conversation that was last used is open, with its transcript.
    expect(await screen.findByText("the answer")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /new conversation/i }));

    // The thread is empty, and the conversations that exist are still
    // there.
    await waitFor(() => {
      expect(screen.queryByText("the answer")).not.toBeInTheDocument();
    });
    expect(screen.getByText(TITLE_1)).toBeInTheDocument();
    expect(screen.getByText(TITLE_2)).toBeInTheDocument();
  });

  it("opens the conversation that is clicked, and shows what was said in it", async () => {
    const user = userEvent.setup();
    renderChat();
    await screen.findByText(TITLE_1);

    await user.click(screen.getByText(TITLE_2));

    // The transcript comes back from the server, and the thread shows
    // what was said in it.
    expect(await screen.findByText("the answer")).toBeInTheDocument();
    expect(screen.getByText("and their missions?")).toBeInTheDocument();
  });

  it("asks before it removes a conversation, and then removes it", async () => {
    const user = userEvent.setup();
    renderChat();
    await screen.findByText(TITLE_1);

    await user.click(removeControls()[0]);

    // The question names the conversation, so that a mis-click does not
    // lose a transcript.
    const dialog = await screen.findByRole("dialog");
    expect(dialog).toHaveTextContent(TITLE_1);
    expect(removed).toEqual([]);

    await user.click(screen.getByRole("button", { name: /confirm/i }));

    await waitFor(() => {
      expect(removed).toEqual([CONVERSATION_1]);
    });
    await waitFor(() => {
      expect(screen.queryByText(TITLE_1)).not.toBeInTheDocument();
    });
    expect(screen.getByText(TITLE_2)).toBeInTheDocument();
  });

  it("shows that it is loading rather than empty while the transcript is read", async () => {
    const user = userEvent.setup();
    // The server is slow: the transcript is on its way.
    mockInvoke.mockImplementation((command: string) => {
      if (command === "list_agent_conversations") {
        return Promise.resolve(held);
      }
      if (command === "get_agent_conversation") {
        return new Promise<never>(() => undefined);
      }
      return Promise.resolve({});
    });
    renderChat();
    await screen.findByText(TITLE_1);

    await user.click(screen.getByText(TITLE_2));

    // The thread is loading, not empty: an empty thread would say the
    // conversation had nothing in it.
    expect(screen.queryByText(/no messages yet/i)).not.toBeInTheDocument();
  });

  it("opens another conversation when the one being read is removed", async () => {
    const user = userEvent.setup();
    renderChat();
    await screen.findByText(TITLE_1);

    // The first conversation is the open one.
    await user.click(screen.getByText(TITLE_1));
    await user.click(removeControls()[0]);
    await user.click(await screen.findByRole("button", { name: /confirm/i }));

    await waitFor(() => {
      expect(removed).toEqual([CONVERSATION_1]);
    });
    // The conversation that remains takes its place.
    expect(await screen.findByText(TITLE_2)).toBeInTheDocument();
  });

  it("does not offer to remove the conversation the model is replying in", async () => {
    const user = userEvent.setup();
    renderChat();
    await screen.findByText(TITLE_1);

    // A turn starts in the first conversation.
    await user.type(screen.getByRole("textbox"), "hello");
    await user.click(screen.getByRole("button", { name: /send message/i }));
    await waitFor(() => {
      expect(
        mockInvoke.mock.calls.some(
          ([command]) => command === "agent_send_message",
        ),
      ).toBe(true);
    });
    const call = mockInvoke.mock.calls.find(
      ([command]) => command === "agent_send_message",
    );
    const args = call?.[1] as Record<string, unknown> | undefined;
    const channel = args?.channel as {
      onmessage: (event: AgentChatEvent) => void;
    };
    channel.onmessage({
      type: "started",
      conversationId: CONVERSATION_1,
      turnId: "8a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
    });
    // The desktop is what knows the reply is in flight.
    theSubscription().onmessage({
      type: "snapshot",
      turns: [
        {
          turnId: args?.turnId as string,
          replyTurnId: "8a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
          conversationId: CONVERSATION_1,
          status: "streaming",
          parts: [],
        },
      ],
    });

    // The reply is in flight, so that conversation cannot be removed.
    await waitFor(() => {
      expect(removeControls()[0]).toBeDisabled();
    });
    expect(removeControls()[1]).toBeEnabled();
  });

  it("marks the conversation whose reply is still arriving", async () => {
    renderChat();
    await screen.findByText(TITLE_1);

    // Nothing is arriving yet.
    expect(
      screen.queryByRole("status", { name: /reply is arriving/i }),
    ).not.toBeInTheDocument();

    // The desktop says a reply is arriving in the first conversation.
    theSubscription().onmessage({
      type: "snapshot",
      turns: [
        {
          turnId: "9a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
          replyTurnId: "8a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
          conversationId: CONVERSATION_1,
          status: "streaming",
          parts: [],
        },
      ],
    });

    // The conversation is marked.
    expect(
      await screen.findByRole("status", { name: /reply is arriving/i }),
    ).toBeInTheDocument();
  });

  it("shows what the reply that is arriving has said so far", async () => {
    renderChat();
    await screen.findByText(TITLE_1);

    theSubscription().onmessage({
      type: "snapshot",
      turns: [
        {
          turnId: "9a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
          replyTurnId: "8a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
          conversationId: CONVERSATION_1,
          status: "streaming",
          parts: [{ kind: "text", text: "there is one project", data: null }],
        },
      ],
    });

    expect(await screen.findByText("there is one project")).toBeInTheDocument();
  });

  it("grows the preview as the reply grows", async () => {
    renderChat();
    await screen.findByText(TITLE_1);

    const arriving = {
      turnId: "9a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
      replyTurnId: "8a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
      conversationId: CONVERSATION_1,
      status: "streaming" as const,
      parts: [{ kind: "text" as const, text: "there is one", data: null }],
    };
    theSubscription().onmessage({ type: "snapshot", turns: [arriving] });
    expect(await screen.findByText("there is one")).toBeInTheDocument();

    theSubscription().onmessage({
      type: "update",
      ...arriving,
      parts: [
        { kind: "text", text: "there is one project, and no missions", data: null },
      ],
    });

    expect(
      await screen.findByText("there is one project, and no missions"),
    ).toBeInTheDocument();
  });

  it("stops marking a conversation whose reply has ended", async () => {
    renderChat();
    await screen.findByText(TITLE_1);

    const arriving = {
      turnId: "9a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
      replyTurnId: "8a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
      conversationId: CONVERSATION_1,
      status: "streaming" as const,
      parts: [{ kind: "text" as const, text: "there is one project", data: null }],
    };
    theSubscription().onmessage({ type: "snapshot", turns: [arriving] });
    expect(
      await screen.findByRole("status", { name: /reply is arriving/i }),
    ).toBeInTheDocument();

    // The reply ends.
    theSubscription().onmessage({
      type: "update",
      ...arriving,
      status: "completed",
    });

    await waitFor(() => {
      expect(
        screen.queryByRole("status", { name: /reply is arriving/i }),
      ).not.toBeInTheDocument();
    });
  });
});

describe("the conversation the chat runtime holds", () => {
  it("carries the server's title", () => {
    const held = toChatConversation({
      id: CONVERSATION_1,
      title: TITLE_1,
      preview: null,
      currentLeafTurnId: null,
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    });

    expect(held.id).toBe(CONVERSATION_1);
    expect(held.title).toBe(TITLE_1);
  });

  it("reads a conversation's turns as messages, and only the active branch", () => {
    const messages = toChatMessages(conversationTree(CONVERSATION_1, TITLE_1));

    // The system turn holds the instructions, not something that was
    // said: it is not a message.
    expect(messages.map((message) => message.id)).toEqual([
      USER_TURN,
      AGENT_TURN,
    ]);
    expect(messages[0]).toMatchObject({
      role: "user",
      conversationId: CONVERSATION_1,
    });
    expect(messages[1]).toMatchObject({ role: "assistant" });
    expect(messages[1].parts).toEqual([
      { type: "text", text: "the answer", state: "done" },
    ]);
  });

  it("keeps the error that ended a failed turn", () => {
    const tree = conversationTree(CONVERSATION_1, TITLE_1);
    tree.turns[2].parts.push({
      id: "77777777-7777-4777-8777-777777777777",
      ordinal: 1,
      kind: "error",
      text: null,
      data: { message: "the provider gave up" },
    });

    const messages = toChatMessages(tree);

    // The failure is marked as one, and the message says what went
    // wrong.
    expect(messages[1].status).toBe("error");
    expect(messages[1].parts).toContainEqual({
      type: "text",
      text: "the provider gave up",
      state: "done",
    });
  });
});
