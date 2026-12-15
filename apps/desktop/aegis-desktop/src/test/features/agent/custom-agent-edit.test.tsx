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

const registeredTool = {
  code: "create_crf_annotation",
  description: "Write an annotation against a CRF form.",
  client: "aegis-desktop",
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

/** A custom agent that names a tool the register holds no row for. */
const withUnknownTool = {
  ...builder,
  tools: ["create_crf_annotation", "a_tool_nobody_registered"],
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

async function renderCreate(handlers: Record<string, unknown> = {}) {
  mockCommands({
    is_logged_in: () => true,
    current_user: () => adminUser,
    list_agent_registered_tools: () => [registeredTool],
    ...handlers,
  });
  return renderRoot(["/agent/custom-agents/new"]);
}

async function renderEdit(
  agent: Record<string, unknown>,
  handlers: Record<string, unknown> = {},
) {
  mockCommands({
    is_logged_in: () => true,
    current_user: () => adminUser,
    list_agent_registered_tools: () => [registeredTool],
    get_agent_custom_agent: () => agent,
    ...handlers,
  });
  return renderRoot(["/agent/custom-agents/crf-builder"]);
}

describe("CustomAgentEditPage (creating)", () => {
  it("goes back to the list with the back control", async () => {
    const { router } = await renderCreate();

    await userEvent.click(await screen.findByRole("button", { name: /^back$/i }));

    expect(router.state.location.pathname).toBe("/agent/custom-agents");
  });

  it("says that it is creating a custom agent", async () => {
    await renderCreate();

    expect(
      await screen.findByRole("heading", { name: /create custom agent/i }),
    ).toBeInTheDocument();
  });

  it("splits the form into a general tab and a preamble tab", async () => {
    await renderCreate();

    expect(await screen.findByRole("tab", { name: /general/i })).toBeInTheDocument();
    expect(
      screen.getByRole("tab", { name: /preamble/i }),
    ).toBeInTheDocument();
  });

  it("records the custom agent with its code, description, preamble and tools", async () => {
    await renderCreate({
      create_agent_custom_agent: () => builder,
    });

    await userEvent.type(
      await screen.findByRole("textbox", { name: /^code$/i }),
      "crf-builder",
    );
    await userEvent.type(
      screen.getByRole("textbox", { name: /^description$/i }),
      "builds crf forms",
    );
    await userEvent.click(
      screen.getByRole("checkbox", { name: /allow create_crf_annotation/i }),
    );
    await userEvent.click(screen.getByRole("tab", { name: /preamble/i }));
    await userEvent.type(
      screen.getByRole("textbox", { name: /^preamble$/i }),
      "You build CRF forms.",
    );
    await userEvent.click(screen.getByRole("button", { name: /^save$/i }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("create_agent_custom_agent", {
        body: {
          code: "crf-builder",
          description: "builds crf forms",
          preamble: "You build CRF forms.",
          tools: ["create_crf_annotation"],
        },
      });
    });
  });

  it("refuses to save while the code, description or preamble is empty", async () => {
    await renderCreate();

    const save = await screen.findByRole("button", { name: /^save$/i });
    expect(save).toBeDisabled();

    await userEvent.type(screen.getByRole("textbox", { name: /^code$/i }), "x");
    expect(save).toBeDisabled();
  });

  it("reports a code the server refuses", async () => {
    await renderCreate({
      create_agent_custom_agent: () => {
        throw httpError(409, "duplicate_code", "the code is taken");
      },
    });

    await userEvent.type(
      await screen.findByRole("textbox", { name: /^code$/i }),
      "crf-builder",
    );
    await userEvent.type(
      screen.getByRole("textbox", { name: /^description$/i }),
      "builds crf forms",
    );
    await userEvent.click(screen.getByRole("tab", { name: /preamble/i }));
    await userEvent.type(
      screen.getByRole("textbox", { name: /^preamble$/i }),
      "You build CRF forms.",
    );
    await userEvent.click(screen.getByRole("button", { name: /^save$/i }));

    expect(await screen.findByRole("alert")).toHaveTextContent(/duplicate_code/);
  });
});

describe("CustomAgentEditPage (modifying)", () => {
  it("says that it is modifying a custom agent", async () => {
    await renderEdit(builder);

    expect(
      await screen.findByRole("heading", { name: /modify custom agent/i }),
    ).toBeInTheDocument();
  });

  it("shows the code but will not let it change", async () => {
    await renderEdit(builder);

    const code = await screen.findByRole("textbox", { name: /^code$/i });
    expect(code).toBeDisabled();
    expect(code).toHaveValue("crf-builder");
    expect(
      screen.getByText(/the code names the custom agent/i),
    ).toBeInTheDocument();
  });

  it("saves only what may change, and never the code", async () => {
    await renderEdit(builder, {
      update_agent_custom_agent: () => builder,
    });

    const description = await screen.findByRole("textbox", {
      name: /^description$/i,
    });
    await userEvent.clear(description);
    await userEvent.type(description, "builds forms");
    await userEvent.click(screen.getByRole("button", { name: /^save$/i }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("update_agent_custom_agent", {
        code: "crf-builder",
        body: {
          description: "builds forms",
          preamble: "You build CRF forms.",
          tools: ["create_crf_annotation"],
        },
      });
    });
  });

  it("ticks the tools the custom agent already names", async () => {
    await renderEdit(builder);

    await screen.findByRole("heading", { name: /modify custom agent/i });
    expect(
      screen.getByRole("checkbox", { name: /allow create_crf_annotation/i }),
    ).toBeChecked();
  });

  it("shows a name the register does not hold, and keeps it", async () => {
    await renderEdit(withUnknownTool, {
      update_agent_custom_agent: () => withUnknownTool,
    });

    // The name the register holds no row for is on its own row, marked.
    expect(
      await screen.findByText(/not registered/i),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("checkbox", {
        name: /allow a_tool_nobody_registered/i,
      }),
    ).toBeChecked();

    await userEvent.click(screen.getByRole("button", { name: /^save$/i }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("update_agent_custom_agent", {
        code: "crf-builder",
        body: {
          description: "builds crf forms",
          preamble: "You build CRF forms.",
          tools: ["create_crf_annotation", "a_tool_nobody_registered"],
        },
      });
    });
  });

  it("drops a name the register does not hold when it is unticked", async () => {
    await renderEdit(withUnknownTool, {
      update_agent_custom_agent: () => withUnknownTool,
    });

    await screen.findByRole("heading", { name: /modify custom agent/i });
    await userEvent.click(
      screen.getByRole("checkbox", {
        name: /allow a_tool_nobody_registered/i,
      }),
    );
    await userEvent.click(screen.getByRole("button", { name: /^save$/i }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("update_agent_custom_agent", {
        code: "crf-builder",
        body: {
          description: "builds crf forms",
          preamble: "You build CRF forms.",
          tools: ["create_crf_annotation"],
        },
      });
    });
  });

  it("marks the tools this build implements", async () => {
    await renderEdit(builder, {
      list_local_agent_tools: () => [
        {
          code: "create_crf_annotation",
          description: "Write an annotation against a CRF form.",
        },
      ],
    });

    const row = (
      await screen.findByText("create_crf_annotation")
    ).closest("tr")!;
    expect(within(row).getByText(/implemented/i)).toBeInTheDocument();
  });

  it("lists every registered tool, of every client app", async () => {
    await renderEdit(builder, {
      list_agent_registered_tools: () => [
        registeredTool,
        {
          ...registeredTool,
          code: "another_app_tool",
          client: "another-app",
        },
      ],
    });

    const row = (
      await screen.findByText("another_app_tool")
    ).closest("tr")!;
    expect(within(row).getByRole("checkbox")).toBeInTheDocument();
  });
});
