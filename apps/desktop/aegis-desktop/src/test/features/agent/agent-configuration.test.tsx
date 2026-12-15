import "@testing-library/jest-dom/vitest";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AegisI18nProvider } from "@aegis/ui/i18n";
import { AegisThemeProvider } from "@aegis/ui/theme";

vi.mock("@tauri-apps/api/core", () => ({
  // The real `Channel` asks the Tauri runtime to register a callback,
  // so the test stands one in: the chat subscribes to the turns that
  // are running.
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
  invoke: vi.fn(),
}));

import { renderWithFullRouter } from "../../helpers/file-route-utils";
import { mockCommands, mockInvoke } from "../../helpers/tauri-mock";
import { TestQueryProvider } from "../../helpers/test-query-provider";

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

const adminUser = {
  id: 1,
  code: "alice",
  name: "Alice",
  role: "admin",
  active: true,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

const generalUser = { ...adminUser, id: 2, code: "bob", name: "Bob", role: "general" as const };

beforeEach(() => {
  mockInvoke.mockReset();
  vi.unstubAllGlobals();
  vi.stubGlobal("localStorage", createMemoryStorage());
});

afterEach(() => cleanup());

function renderRoot(initialEntries: string[]) {
  return renderWithFullRouter({
    initialEntries,
    wrapper: ({ children }) => (
      <AegisThemeProvider>
        <TestQueryProvider>
          <AegisI18nProvider>{children}</AegisI18nProvider>
        </TestQueryProvider>
      </AegisThemeProvider>
    ),
  });
}

describe("/agent", () => {
  it("lists the agent's entries with a count of each", async () => {
    mockCommands({
      is_logged_in: () => true,
      current_user: () => adminUser,
      list_agent_credentials: () => [
        {
          id: "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11",
          name: "local",
          baseUrl: "http://localhost:11434",
          apiKey: null,
          modelId: "gpt-oss:20b",
          contextWindow: 4096,
          isActive: true,
          createdAt: "2026-01-01T00:00:00Z",
          updatedAt: "2026-01-01T00:00:00Z",
        },
      ],
      list_agent_custom_agents: () => [
        {
          code: "crf-builder",
          description: "builds crf forms",
          preamble: "You build CRF forms.",
          tools: [],
          createdAt: "2026-01-01T00:00:00Z",
          updatedAt: "2026-01-01T00:00:00Z",
        },
        {
          code: "crf-reviewer",
          description: "reviews crf forms",
          preamble: "You review CRF forms.",
          tools: [],
          createdAt: "2026-01-01T00:00:00Z",
          updatedAt: "2026-01-01T00:00:00Z",
        },
      ],
      list_agent_registered_tools: () => [],
    });

    await renderRoot(["/agent"]);

    expect(
      await screen.findByRole("heading", { name: /agent configurations/i }),
    ).toBeInTheDocument();

    const credentials = (await screen.findByText(/agent credentials/i))
      .closest<HTMLElement>(".MuiCard-root")!;
    expect(within(credentials).getByText("1")).toBeInTheDocument();

    const customAgents = screen
      .getByText(/custom agents/i)
      .closest<HTMLElement>(".MuiCard-root")!;
    expect(within(customAgents).getByText("2")).toBeInTheDocument();
  });

  it("opens a list when its card is clicked", async () => {
    mockCommands({
      is_logged_in: () => true,
      current_user: () => adminUser,
      list_agent_credentials: () => [],
      list_agent_custom_agents: () => [],
      list_agent_registered_tools: () => [],
    });

    const { router } = await renderRoot(["/agent"]);

    await userEvent.click(
      await screen.findByText(/custom agents/i),
    );

    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/agent/custom-agents"),
    );
  });

  it("redirects to / when a general user navigates directly", async () => {
    mockCommands({
      is_logged_in: () => true,
      current_user: () => generalUser,
    });

    const { router } = await renderRoot(["/agent"]);

    await waitFor(() => expect(router.state.location.pathname).toBe("/"));
  });
});
