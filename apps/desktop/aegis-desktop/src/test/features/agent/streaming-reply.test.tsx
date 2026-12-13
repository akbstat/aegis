import "@testing-library/jest-dom/vitest";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, screen, waitFor } from "@testing-library/react";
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

import { HomePage } from "../../../features/home/pages/HomePage";
import { homeSearch } from "../../../routes/_authed/_layout/index";
import type {
  AgentChatEvent,
  AgentSubscriptionEvent,
  RunningTurnView,
} from "../../../shared/api";
import { mockInvoke } from "../../helpers/tauri-mock";
import { renderInRouter } from "../../../test/helpers/file-route-utils";
import { TestQueryProvider } from "../../../test/helpers/test-query-provider";

/** The id the server gave the conversation the turn created. */
const CONVERSATION_ID = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id the desktop gave the reply's turn. */
const REPLY_TURN_ID = "7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id the runtime minted for the user's message. */
const USER_TURN_ID = "22222222-2222-4222-8222-222222222222";
/** The id the conversation's system turn carries. */
const SYSTEM_TURN_ID = "11111111-1111-4111-8111-111111111111";

type MockChannel = { onmessage: (event: AgentChatEvent) => void };
type SubscriptionChannel = {
  onmessage: (event: AgentSubscriptionEvent) => void;
};

/**
 * The subscription the desktop holds the running turns on.
 *
 * The store opens it once, and it outlives the view that opened it — so
 * it outlives the test that opened it too.
 */
let subscription: SubscriptionChannel | undefined;

/** The channel the turn streams into, for the turn being run now. */
let turnChannel: MockChannel | undefined;

/** The id the turn is named by: the id of the message that began it. */
let turnId = "";

/**
 * The desktop's registry, as the Rust side holds it.
 *
 * The desktop is the one account of a running reply: it holds what the
 * model has produced, and it says so on the subscription. The test
 * stands in for that side, so that what the user sees is what the
 * desktop would really have told it.
 */
const registry = {
  replyTurnId: undefined as string | undefined,
  conversationId: undefined as string | undefined,
  text: "",
  status: "streaming" as RunningTurnView["status"],
};

/** The turn as the registry holds it, as it stands. */
function theRunningTurn(): RunningTurnView {
  return {
    turnId,
    replyTurnId: registry.replyTurnId ?? null,
    conversationId: registry.conversationId ?? null,
    status: registry.status,
    parts:
      registry.text === ""
        ? []
        : [{ kind: "text", text: registry.text, data: null }],
  };
}

/**
 * The turn produced something, and the desktop says so.
 *
 * The event goes to the runtime on the turn's own channel, and the
 * desktop's account of the turn goes to the subscription — which is what
 * the Rust registry does with every event it records.
 */
function theTurnProduced(event: AgentChatEvent): void {
  if (event.type === "started") {
    registry.conversationId = event.conversationId;
    registry.replyTurnId = event.turnId;
  }
  if (event.type === "textDelta") {
    registry.text += event.text;
  }
  turnChannel?.onmessage(event);
  subscription?.onmessage({ type: "update", ...theRunningTurn() });
}

async function renderChat(conversationId?: string) {
  const result = await renderInRouter(
    <AegisThemeProvider>
      <AegisI18nProvider>
        <TestQueryProvider>
          <HomePage />
        </TestQueryProvider>
      </AegisI18nProvider>
    </AegisThemeProvider>,
    {
      validateSearch: homeSearch,
      // The address names the conversation, so that the user comes back
      // to the one they left.
      initialEntries:
        conversationId === undefined ? ["/"] : [`/?conversation=${conversationId}`],
    },
  );
  return result;
}

/** The conversation as the server holds it, mid-turn. */
function theServerConversation() {
  return {
    id: CONVERSATION_ID,
    ownerCode: "u1",
    title: "hello",
    currentLeafTurnId: USER_TURN_ID,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:01:00Z",
    turns: [
      {
        id: SYSTEM_TURN_ID,
        parentTurnId: null,
        role: "system",
        createdAt: "2026-01-01T00:00:00Z",
        parts: [],
      },
      {
        id: USER_TURN_ID,
        parentTurnId: SYSTEM_TURN_ID,
        role: "user",
        createdAt: "2026-01-01T00:01:00Z",
        parts: [
          {
            id: "33333333-3333-4333-8333-333333333333",
            ordinal: 0,
            kind: "text",
            text: "hello",
            data: null,
          },
        ],
      },
    ],
    activePath: [SYSTEM_TURN_ID, USER_TURN_ID],
    summaries: [],
  };
}

beforeEach(() => {
  registry.replyTurnId = undefined;
  registry.conversationId = undefined;
  registry.text = "";
  registry.status = "streaming";
  turnChannel = undefined;
  turnId = "";
  mockInvoke.mockReset();
  mockInvoke.mockImplementation(
    (command: string, args?: Record<string, unknown>) => {
      if (command === "agent_subscribe_turns") {
        // The desktop hands the subscriber the turns that are running as
        // it arrives — here, none.
        subscription = args?.channel as SubscriptionChannel;
        subscription.onmessage({ type: "snapshot", turns: [] });
        return Promise.resolve({});
      }
      if (command === "list_agent_conversations") {
        // No conversation yet: the first thing said makes one.
        return Promise.resolve([]);
      }
      if (command === "get_agent_conversation") {
        // The server is a round trip away, and its copy of the
        // conversation is behind: the reply has not been recorded yet.
        return new Promise((resolve) =>
          setTimeout(() => resolve(theServerConversation()), 50),
        );
      }
      if (command === "agent_send_message") {
        turnChannel = args?.channel as MockChannel;
        turnId = args?.turnId as string;
        // The turn is still running: the command resolves when it ends.
        return new Promise<never>(() => undefined);
      }
      return Promise.resolve({});
    },
  );
  // The store outlives the test that opened it, so the turns it holds
  // are cleared for the next one.
  subscription?.onmessage({ type: "snapshot", turns: [] });
});

afterEach(() => {
  cleanup();
});

describe("the first prompt of a new conversation", () => {
  it("shows the reply as it arrives", async () => {
    const user = userEvent.setup();
    await renderChat();

    await user.type(screen.getByRole("textbox"), "hello");
    await user.click(screen.getByRole("button", { name: /send message/i }));
    await waitFor(() => expect(turnChannel).toBeDefined());

    // The turn names the conversation it created.
    await act(async () => {
      theTurnProduced({
        type: "started",
        conversationId: CONVERSATION_ID,
        turnId: REPLY_TURN_ID,
      });
    });

    // The model takes a moment to answer, and the view has settled in
    // the meantime: the address now names the conversation, and the
    // runtime has noticed that it is showing a different one.
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 100));
    });

    // And the model answers.
    await act(async () => {
      theTurnProduced({
        type: "textDelta",
        text: "there is one project",
      });
    });

    expect(await screen.findByText("there is one project")).toBeInTheDocument();
  });

  it("shows the reply again when the user comes back", async () => {
    const user = userEvent.setup();
    const first = await renderChat();

    await user.type(screen.getByRole("textbox"), "hello");
    await user.click(screen.getByRole("button", { name: /send message/i }));
    await waitFor(() => expect(turnChannel).toBeDefined());

    await act(async () => {
      theTurnProduced({
        type: "started",
        conversationId: CONVERSATION_ID,
        turnId: REPLY_TURN_ID,
      });
    });
    await act(async () => {
      theTurnProduced({
        type: "textDelta",
        text: "there is one project",
      });
    });
    expect(await screen.findByText("there is one project")).toBeInTheDocument();

    // The user looks away, at another page.
    first.unmount();

    // And comes back, to the conversation they left.
    await renderChat(CONVERSATION_ID);

    expect(await screen.findByText("there is one project")).toBeInTheDocument();
  });
});
