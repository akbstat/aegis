import "@testing-library/jest-dom/vitest";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, screen, waitFor } from "@testing-library/react";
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
 invoke: vi.fn() }));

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

describe("/agent/credentials", () => {
  it("renders the credentials page for an admin user", async () => {
    mockCommands({
      is_logged_in: () => true,
      current_user: () => adminUser,
      list_agent_credentials: () => [],
    });
    const { router } = await renderRoot(["/agent/credentials"]);

    expect(
      await screen.findByRole("heading", { name: /agent credentials/i }),
    ).toBeInTheDocument();
    expect(router.state.location.pathname).toBe("/agent/credentials");
  });

  it("redirects to / when a general user navigates directly", async () => {
    mockCommands({
      is_logged_in: () => true,
      current_user: () => generalUser,
    });
    const { router } = await renderRoot(["/agent/credentials"]);

    await waitFor(() => expect(router.state.location.pathname).toBe("/"));
  });

  it("goes back to the hub with the back control", async () => {
    mockCommands({
      is_logged_in: () => true,
      current_user: () => adminUser,
      list_agent_credentials: () => [],
    });
    const { router } = await renderRoot(["/agent/credentials"]);

    await userEvent.click(await screen.findByRole("button", { name: /^back$/i }));

    expect(router.state.location.pathname).toBe("/agent");
  });

  it("is reached through the agent's entry in the management section", async () => {
    mockCommands({
      is_logged_in: () => true,
      current_user: () => adminUser,
      list_agent_credentials: () => [],
      list_agent_custom_agents: () => [],
      list_agent_registered_tools: () => [],
    });
    const { router } = await renderRoot(["/"]);

    await userEvent.click(await screen.findByText("Management"));
    await userEvent.click(await screen.findByText("Agent"));

    // The entry opens the hub, and the hub is the way in to the three
    // lists under it.
    expect(router.state.location.pathname).toBe("/agent");
    expect(await screen.findByText(/agent credentials/i)).toBeInTheDocument();
  });
});
