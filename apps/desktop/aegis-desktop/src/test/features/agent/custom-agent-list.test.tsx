import "@testing-library/jest-dom/vitest";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AegisI18nProvider } from "@aegis/ui/i18n";
import { AegisThemeProvider } from "@aegis/ui/theme";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { renderWithFullRouter } from "../../helpers/file-route-utils";
import { httpError, mockCommands, mockInvoke } from "../../helpers/tauri-mock";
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

const builder = {
  code: "crf-builder",
  description: "builds crf forms",
  preamble: "You build CRF forms.",
  tools: ["create_crf_annotation"],
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-02T00:00:00Z",
};

const reviewer = {
  code: "crf-reviewer",
  description: "reviews crf forms",
  preamble: "You review CRF forms.",
  tools: [],
  createdAt: "2026-02-01T00:00:00Z",
  updatedAt: "2026-02-03T00:00:00Z",
};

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

async function renderList(handlers: Record<string, unknown> = {}) {
  mockCommands({
    is_logged_in: () => true,
    current_user: () => adminUser,
    list_agent_custom_agents: () => [builder, reviewer],
    list_agent_registered_tools: () => [],
    ...handlers,
  });
  return renderRoot(["/agent/custom-agents"]);
}

describe("CustomAgentListPage", () => {
  it("lists the custom agents with their code and description", async () => {
    await renderList();

    const row = (await screen.findByText("crf-builder")).closest("tr")!;
    expect(within(row).getByText("builds crf forms")).toBeInTheDocument();

    const other = screen.getByText("crf-reviewer").closest("tr")!;
    expect(within(other).getByText("reviews crf forms")).toBeInTheDocument();
  });

  it("shows an empty state when there are no custom agents", async () => {
    await renderList({ list_agent_custom_agents: () => [] });

    expect(await screen.findByText(/no custom agents yet/i)).toBeInTheDocument();
  });

  it("puts the create action in the table header", async () => {
    await renderList();

    const header = (await screen.findByText("crf-builder"))
      .closest("table")!
      .querySelector("thead")!;
    expect(
      within(header).getByRole("button", { name: /create custom agent/i }),
    ).toBeInTheDocument();
  });

  it("opens the creation page from the header", async () => {
    const { router } = await renderList();

    await userEvent.click(
      await screen.findByRole("button", { name: /create custom agent/i }),
    );

    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/agent/custom-agents/new"),
    );
  });

  it("opens the modification page from a row", async () => {
    const { router } = await renderList();

    const row = (await screen.findByText("crf-builder")).closest("tr")!;
    await userEvent.click(within(row).getByRole("button", { name: /edit/i }));

    await waitFor(() =>
      expect(router.state.location.pathname).toBe(
        "/agent/custom-agents/crf-builder",
      ),
    );
  });

  it("goes back to the hub with the back control", async () => {
    const { router } = await renderList();

    await userEvent.click(await screen.findByRole("button", { name: /^back$/i }));

    expect(router.state.location.pathname).toBe("/agent");
  });

  it("asks before it removes a custom agent, and names it", async () => {
    await renderList();

    const row = (await screen.findByText("crf-builder")).closest("tr")!;
    await userEvent.click(
      within(row).getByRole("button", { name: /delete custom agent/i }),
    );

    const dialog = await screen.findByRole("dialog", {
      name: /delete custom agent/i,
    });
    expect(dialog).toHaveTextContent("crf-builder");
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "delete_agent_custom_agent",
      expect.anything(),
    );
  });

  it("removes the custom agent once the confirmation is accepted", async () => {
    await renderList({ delete_agent_custom_agent: () => undefined });

    const row = (await screen.findByText("crf-builder")).closest("tr")!;
    await userEvent.click(
      within(row).getByRole("button", { name: /delete custom agent/i }),
    );

    const dialog = await screen.findByRole("dialog", {
      name: /delete custom agent/i,
    });
    await userEvent.click(
      within(dialog).getByRole("button", { name: /^confirm$/i }),
    );

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("delete_agent_custom_agent", {
        code: "crf-builder",
      });
    });
  });

  it("reports a removal that failed", async () => {
    await renderList({
      delete_agent_custom_agent: () => {
        throw httpError(500, "repository_error", "boom");
      },
    });

    const row = (await screen.findByText("crf-builder")).closest("tr")!;
    await userEvent.click(
      within(row).getByRole("button", { name: /delete custom agent/i }),
    );
    const dialog = await screen.findByRole("dialog", {
      name: /delete custom agent/i,
    });
    await userEvent.click(
      within(dialog).getByRole("button", { name: /^confirm$/i }),
    );

    expect(await screen.findByText(/repository_error: boom/)).toBeInTheDocument();
  });
});
