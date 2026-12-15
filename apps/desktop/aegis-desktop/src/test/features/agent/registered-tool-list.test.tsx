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

const listProjects = {
  code: "list_projects",
  description: "List the projects in the workspace.",
  client: "aegis-desktop",
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

const anotherAppTool = {
  code: "another_app_tool",
  description: "A tool another client app registered.",
  client: "another-app",
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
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
    list_agent_registered_tools: () => [listProjects, anotherAppTool],
    list_local_agent_tools: () => [
      { code: "list_projects", description: "List the projects in the workspace." },
    ],
    ...handlers,
  });
  return renderRoot(["/agent/tools"]);
}

describe("RegisteredToolListPage", () => {
  it("lists the registered tools with their code and description", async () => {
    await renderList();

    const row = (await screen.findByText("list_projects")).closest("tr")!;
    expect(
      within(row).getByText("List the projects in the workspace."),
    ).toBeInTheDocument();

    const other = screen.getByText("another_app_tool").closest("tr")!;
    expect(
      within(other).getByText("A tool another client app registered."),
    ).toBeInTheDocument();
  });

  it("marks the tools this build implements", async () => {
    await renderList();

    const row = (await screen.findByText("list_projects")).closest("tr")!;
    expect(within(row).getByText(/implemented/i)).toBeInTheDocument();

    const other = screen.getByText("another_app_tool").closest("tr")!;
    expect(within(other).queryByText(/implemented/i)).not.toBeInTheDocument();
  });

  it("says that the register is filled in by hand when it is empty", async () => {
    await renderList({ list_agent_registered_tools: () => [] });

    expect(
      await screen.findByText(/filled in by hand/i),
    ).toBeInTheDocument();
  });

  it("records a tool with the client app fixed to the desktop", async () => {
    await renderList({
      create_agent_registered_tool: () => listProjects,
    });

    await userEvent.click(
      await screen.findByRole("button", { name: /create tool/i }),
    );
    await userEvent.type(
      await screen.findByRole("combobox", { name: /^code$/i }),
      "list_projects",
    );
    await userEvent.type(
      screen.getByRole("textbox", { name: /^description$/i }),
      "List the projects in the workspace.",
    );
    await userEvent.click(screen.getByRole("button", { name: /^save$/i }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("create_agent_registered_tool", {
        body: {
          code: "list_projects",
          description: "List the projects in the workspace.",
          client: "aegis-desktop",
        },
      });
    });
  });

  it("does not show the client app", async () => {
    await renderList();

    // Neither the table nor the drawer carries a column or a field for
    // it: the client app is the desktop's, and it is not asked of.
    expect(
      screen.queryByRole("columnheader", { name: /client app/i }),
    ).not.toBeInTheDocument();

    await userEvent.click(
      await screen.findByRole("button", { name: /create tool/i }),
    );

    expect(
      screen.queryByRole("textbox", { name: /client app/i }),
    ).not.toBeInTheDocument();
  });

  it("shows the code but will not let it change when editing", async () => {
    await renderList();

    const row = (await screen.findByText("list_projects")).closest("tr")!;
    await userEvent.click(within(row).getByRole("button", { name: /edit tool/i }));

    const code = await screen.findByRole("combobox", { name: /^code$/i });
    expect(code).toBeDisabled();
    expect(code).toHaveValue("list_projects");
  });

  it("changes only the description, and never the client app", async () => {
    await renderList({
      update_agent_registered_tool: () => listProjects,
    });

    const row = (await screen.findByText("list_projects")).closest("tr")!;
    await userEvent.click(within(row).getByRole("button", { name: /edit tool/i }));

    const description = await screen.findByRole("textbox", {
      name: /^description$/i,
    });
    await userEvent.clear(description);
    await userEvent.type(description, "List the projects.");
    await userEvent.click(screen.getByRole("button", { name: /^save$/i }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("update_agent_registered_tool", {
        code: "list_projects",
        body: { description: "List the projects." },
      });
    });
  });

  it("goes back to the hub with the back control", async () => {
    const { router } = await renderList();

    await userEvent.click(await screen.findByRole("button", { name: /^back$/i }));

    expect(router.state.location.pathname).toBe("/agent");
  });

  it("starts the description from the catalogue's own when a code is picked", async () => {
    await renderList({
      list_local_agent_tools: () => [
        {
          code: "list_projects",
          description: "List the projects in the workspace.",
        },
      ],
    });

    await userEvent.click(
      await screen.findByRole("button", { name: /create tool/i }),
    );
    await userEvent.click(
      await screen.findByRole("combobox", { name: /^code$/i }),
    );
    await userEvent.click(
      await screen.findByRole("option", { name: "list_projects" }),
    );

    expect(
      screen.getByRole("textbox", { name: /^description$/i }),
    ).toHaveValue("List the projects in the workspace.");
  });

  it("leaves a description the administrator wrote alone", async () => {
    await renderList({
      list_local_agent_tools: () => [
        {
          code: "list_projects",
          description: "List the projects in the workspace.",
        },
      ],
    });

    await userEvent.click(
      await screen.findByRole("button", { name: /create tool/i }),
    );
    const description = await screen.findByRole("textbox", {
      name: /^description$/i,
    });
    await userEvent.type(description, "my own words");
    await userEvent.click(
      screen.getByRole("combobox", { name: /^code$/i }),
    );
    await userEvent.click(
      await screen.findByRole("option", { name: "list_projects" }),
    );

    expect(description).toHaveValue("my own words");
  });

  it("asks before it removes a tool, and names it", async () => {
    await renderList();

    const row = (await screen.findByText("list_projects")).closest("tr")!;
    await userEvent.click(
      within(row).getByRole("button", { name: /delete tool/i }),
    );

    const dialog = await screen.findByRole("dialog", { name: /delete tool/i });
    expect(dialog).toHaveTextContent("list_projects");
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "delete_agent_registered_tool",
      expect.anything(),
    );
  });

  it("removes the tool once the confirmation is accepted", async () => {
    await renderList({ delete_agent_registered_tool: () => undefined });

    const row = (await screen.findByText("list_projects")).closest("tr")!;
    await userEvent.click(
      within(row).getByRole("button", { name: /delete tool/i }),
    );
    const dialog = await screen.findByRole("dialog", { name: /delete tool/i });
    await userEvent.click(
      within(dialog).getByRole("button", { name: /^confirm$/i }),
    );

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("delete_agent_registered_tool", {
        code: "list_projects",
      });
    });
  });

  it("reports a code the server refuses", async () => {
    await renderList({
      create_agent_registered_tool: () => {
        throw httpError(409, "duplicate_code", "the code is taken");
      },
    });

    await userEvent.click(
      await screen.findByRole("button", { name: /create tool/i }),
    );
    await userEvent.type(
      await screen.findByRole("combobox", { name: /^code$/i }),
      "list_projects",
    );
    await userEvent.type(
      screen.getByRole("textbox", { name: /^description$/i }),
      "List the projects.",
    );
    await userEvent.click(screen.getByRole("button", { name: /^save$/i }));

    expect(await screen.findByRole("alert")).toHaveTextContent(/duplicate_code/);
  });
});
