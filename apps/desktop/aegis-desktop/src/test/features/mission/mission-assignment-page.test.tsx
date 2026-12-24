import "@testing-library/jest-dom/vitest";
import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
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

import { renderWithFullRouter } from "../../helpers/file-route-utils";
import { mockInvoke } from "../../helpers/tauri-mock";
import { TestQueryProvider } from "../../helpers/test-query-provider";
import type { MissionViewResponse, ProjectView, UserView } from "../../../shared/api";

/** The signed-in user. */
const user: UserView = {
  id: 1,
  code: "alice",
  name: "Alice",
  role: "general",
  active: true,
  createdAt: "",
  updatedAt: "",
};

/** The people the application knows. */
const people: UserView[] = [
  user,
  {
    id: 2,
    code: "bob",
    name: "Bob",
    role: "general",
    active: true,
    createdAt: "",
    updatedAt: "",
  },
];

/** The project the page belongs to. */
const project: ProjectView = {
  id: 7,
  code: "AEGIS-1",
  description: "",
  members: {
    leaders: [{ code: "alice", name: "Alice" }],
    workers: [{ code: "bob", name: "Bob" }],
  },
  unblindMembers: { leaders: [], workers: [] },
  configurations: { language: null, tags: [] },
  active: true,
  createdAt: "",
  updatedAt: "",
};

/** A mission, as the server holds it. */
function mission(
  id: number,
  missionCode: string,
  assignees: { userCode: string; role: "dev" | "qc" }[] = [],
): MissionViewResponse {
  return {
    id,
    projectCode: "AEGIS-1",
    missionKind: "crf",
    missionCode,
    assignees: assignees.map((assignee, index) => ({
      id: index + 1,
      userCode: assignee.userCode,
      role: assignee.role,
      createdAt: "",
      updatedAt: "",
    })),
    createdAt: "",
    updatedAt: "",
  };
}

/** The missions the desktop answers with. */
const missions: MissionViewResponse[] = [
  mission(1, "AE", [{ userCode: "alice", role: "dev" }]),
  mission(2, "DM", [
    { userCode: "bob", role: "dev" },
    { userCode: "alice", role: "qc" },
  ]),
  mission(3, "VS"),
];

async function renderPage(path = "/project/AEGIS-1/missions/crf") {
  return renderWithFullRouter({
    initialEntries: [path],
    wrapper: ({ children }) => (
      <AegisThemeProvider>
        <TestQueryProvider>
          <AegisI18nProvider>{children}</AegisI18nProvider>
        </TestQueryProvider>
      </AegisThemeProvider>
    ),
  });
}

/** The row of one mission. */
function theRow(missionCode: string): HTMLElement {
  const cell = screen.getByText(missionCode);
  const row = cell.closest("tr");
  expect(row).not.toBeNull();
  return row as HTMLElement;
}

beforeEach(() => {
  mockInvoke.mockReset();
  mockInvoke.mockImplementation(
    (command: string) => {
      if (command === "list_missions_by_project") {
        return Promise.resolve(missions);
      }
      if (command === "get_project_by_code") {
        return Promise.resolve(project);
      }
      if (command === "list_users") {
        return Promise.resolve(people);
      }
      if (command === "current_user") {
        return Promise.resolve(user);
      }
      if (command === "list_agent_conversations") {
        return Promise.resolve([]);
      }
      if (command === "agent_subscribe_turns") {
        return Promise.resolve(undefined);
      }
      // The workspace layout the page sits in reads the project's
      // branches.
      if (command === "list_project_branches") {
        return Promise.resolve([]);
      }
      return Promise.resolve({});
    },
  );
});

afterEach(() => {
  cleanup();
  mockInvoke.mockReset();
});

describe("the mission assignment page", () => {
  it("lists the project's missions of the kind the address names", async () => {
    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    expect(screen.getByText("DM")).toBeInTheDocument();
    expect(screen.getByText("VS")).toBeInTheDocument();
  });

  it("asks the desktop for the project's missions of the kind", async () => {
    await renderPage("/project/AEGIS-1/missions/sdtm");

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("list_missions_by_project", {
        projectCode: "AEGIS-1",
        kind: "sdtm",
      });
    });
  });

  it("lists the missions in mission-code order", async () => {
    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    const codes = screen
      .getAllByRole("row")
      .map((row) => within(row).queryAllByRole("cell")[0]?.textContent);
    expect(codes.slice(1)).toEqual(["AE", "DM", "VS"]);
  });

  it("shows the people on a mission under the role they hold", async () => {
    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DM")).toBeInTheDocument();
    });

    // Alice is on AE as a developer; Bob is on DM as one, and Alice is
    // on DM as the checker.
    const ae = theRow("AE");
    expect(within(ae).getByText("Alice")).toBeInTheDocument();
    expect(within(ae).queryByText("Bob")).not.toBeInTheDocument();

    const dm = theRow("DM");
    expect(within(dm).getByText("Bob")).toBeInTheDocument();
    // Alice is on DM too, in the other role.
    expect(within(dm).getAllByText("Alice")).toHaveLength(1);
  });

  it("says which kind of mission it is showing", async () => {
    await renderPage("/project/AEGIS-1/missions/sdtm");

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    const chip = document.querySelector(".MuiChip-label");
    expect(chip).toHaveTextContent("SDTM");
  });

  it("offers a way back to where the reader came from", async () => {
    const { router } = await renderPage();

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    await userEvent.click(screen.getByRole("button", { name: /^back$/i }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/project/AEGIS-1/crf");
    });
  });

  it("offers a way back to the domain list for the SDTM kind", async () => {
    const { router } = await renderPage("/project/AEGIS-1/missions/sdtm");

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    await userEvent.click(screen.getByRole("button", { name: /^back$/i }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/project/AEGIS-1/sdtm");
    });
  });

  it("narrows the list to the missions whose code matches", async () => {
    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    await userEvent.type(screen.getByRole("textbox"), "D");

    await waitFor(() => {
      expect(screen.queryByText("AE")).not.toBeInTheDocument();
    });
    expect(screen.getByText("DM")).toBeInTheDocument();
  });

  it("narrows the list to the missions a chosen person is on", async () => {
    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    await userEvent.click(screen.getByRole("combobox", { name: /assignee/i }));
    await userEvent.click(await screen.findByRole("option", { name: "Bob" }));

    await waitFor(() => {
      expect(screen.queryByText("AE")).not.toBeInTheDocument();
    });
    expect(screen.getByText("DM")).toBeInTheDocument();
  });

  it("empties both filters when the reader clears them", async () => {
    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    await userEvent.type(screen.getByRole("textbox"), "D");
    await waitFor(() => {
      expect(screen.queryByText("AE")).not.toBeInTheDocument();
    });

    await userEvent.click(screen.getByRole("button", { name: /clear/i }));

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });
    expect(screen.getByText("DM")).toBeInTheDocument();
    expect(screen.getByText("VS")).toBeInTheDocument();
  });

  it("says when there are no missions", async () => {
    mockInvoke.mockImplementation((command: string) => {
      if (command === "list_missions_by_project") return Promise.resolve([]);
      if (command === "get_project_by_code") return Promise.resolve(project);
      if (command === "list_users") return Promise.resolve(people);
      if (command === "current_user") return Promise.resolve(user);
      if (command === "list_project_branches") return Promise.resolve([]);
      return Promise.resolve({});
    });

    await renderPage();

    expect(await screen.findByText(/no missions yet/i)).toBeInTheDocument();
  });

  it("says when it could not read the missions", async () => {
    mockInvoke.mockImplementation((command: string) => {
      if (command === "list_missions_by_project") {
        return Promise.reject({ kind: "http", status: 500, code: "boom", message: "boom" });
      }
      if (command === "get_project_by_code") return Promise.resolve(project);
      if (command === "list_users") return Promise.resolve(people);
      if (command === "current_user") return Promise.resolve(user);
      if (command === "list_project_branches") return Promise.resolve([]);
      return Promise.resolve({});
    });

    await renderPage();

    expect(await screen.findByText(/could not read the missions/i)).toBeInTheDocument();
  });
});
