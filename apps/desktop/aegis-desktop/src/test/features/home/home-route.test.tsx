import "@testing-library/jest-dom/vitest";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, screen, waitFor } from "@testing-library/react";
import { AegisI18nProvider } from "@aegis/ui/i18n";
import { AegisThemeProvider } from "@aegis/ui/theme";
import userEvent from "@testing-library/user-event";
import { renderInRouter } from "../../../test/helpers/file-route-utils";
import { TestQueryProvider } from "../../../test/helpers/test-query-provider";
import { HomePage } from "../../../features/home/pages/HomePage";
import { homeSearch } from "../../../routes/_authed/_layout/index";
import { mockInvoke } from "../../helpers/tauri-mock";

// The chat subscribes to the turns that are running, and the
// subscription is a channel. The real `Channel` asks the Tauri runtime
// to register a callback, so the test stands one in.
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn((command: string) =>
    Promise.resolve(command === "list_agent_conversations" ? [] : {}),
  ),
  Channel: class {
    onmessage: (response: unknown) => void = () => undefined;
    constructor(onmessage?: (response: unknown) => void) {
      if (onmessage) {
        this.onmessage = onmessage;
      }
    }
    toJSON(): string {
      return "__CHANNEL__:1";
    }
  },
}));

function createMemoryStorage(): Storage {
  const data = new Map<string, string>();
  return {
    get length() {
      return data.size;
    },
    clear() {
      data.clear();
    },
    getItem(key: string) {
      return data.has(key) ? data.get(key)! : null;
    },
    key(index: number) {
      return Array.from(data.keys())[index] ?? null;
    },
    removeItem(key: string) {
      data.delete(key);
    },
    setItem(key: string, value: string) {
      data.set(key, value);
    },
  } as unknown as Storage;
}

/** The id of the first conversation the server holds. */
const CONVERSATION_1 = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
/** The id of the second conversation the server holds. */
const CONVERSATION_2 = "7a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";

beforeEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  vi.stubGlobal("localStorage", createMemoryStorage());
  mockInvoke.mockReset();
  mockInvoke.mockImplementation((command: string) => {
    if (command === "list_agent_conversations") {
      return Promise.resolve([
        {
          id: CONVERSATION_1,
          title: "how do I model a trial?",
          preview: null,
          currentLeafTurnId: null,
          createdAt: "2026-01-01T00:00:00Z",
          updatedAt: "2026-01-01T00:00:00Z",
        },
        {
          id: CONVERSATION_2,
          title: "what studies exist?",
          preview: null,
          currentLeafTurnId: null,
          createdAt: "2026-01-01T00:00:00Z",
          updatedAt: "2026-01-01T00:00:00Z",
        },
      ]);
    }
    return Promise.resolve({});
  });
});

afterEach(() => {
  cleanup();
});

function renderHome(
  defaultLocale: "en" | "zh-CN" = "en",
  initialEntries: string[] = ["/"],
) {
  return renderInRouter(
    <AegisThemeProvider>
      <AegisI18nProvider defaultLocale={defaultLocale}>
        <TestQueryProvider>
          <HomePage />
        </TestQueryProvider>
      </AegisI18nProvider>
    </AegisThemeProvider>,
    { initialEntries, validateSearch: homeSearch },
  );
}

describe("HomePage", () => {
  it("renders the welcome heading", async () => {
    await renderHome();
    expect(
      screen.getByRole("heading", { level: 4, name: /home/i }),
    ).toBeInTheDocument();
  });
});

describe("the conversation the chat is showing", () => {
  it("is the one the address names", async () => {
    await renderHome("en", [`/?conversation=${CONVERSATION_2}`]);

    // The chat reads the conversation the address names.
    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("get_agent_conversation", {
        conversationId: CONVERSATION_2,
      });
    });
  });

  it("is named by the address when the user picks another", async () => {
    const user = userEvent.setup();
    const { router } = await renderHome();

    await screen.findByText("how do I model a trial?");
    await user.click(screen.getByText("what studies exist?"));

    await waitFor(() => {
      expect(router.state.location.search).toEqual({
        conversation: CONVERSATION_2,
      });
    });
  });

  it("is the most recently used one when the address names none", async () => {
    await renderHome();

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("get_agent_conversation", {
        conversationId: CONVERSATION_1,
      });
    });
  });

  it("is named by the address when a new conversation is started", async () => {
    const user = userEvent.setup();
    const { router } = await renderHome("en", [`/?conversation=${CONVERSATION_1}`]);

    await screen.findByText("how do I model a trial?");
    await user.click(
      screen.getByRole("button", { name: /new conversation/i }),
    );

    await waitFor(() => {
      expect(router.state.location.search).toEqual({ conversation: undefined });
    });
  });
});