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

describe("what a leader may do on the mission assignment page", () => {
  /** A user who does not lead the project. */
  const member: UserView = { ...user, code: "carol", name: "Carol" };

  it("offers the editing controls to a leader of the project", async () => {
    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    expect(
      screen.getByRole("button", { name: /create a mission/i }),
    ).toBeInTheDocument();
    expect(
      screen.getAllByRole("button", { name: /change the assignees/i }).length,
    ).toBe(3);
    expect(
      screen.getAllByRole("button", { name: /delete the mission/i }).length,
    ).toBe(3);
  });

  it("offers no editing controls to a member who is not a leader", async () => {
    mockInvoke.mockImplementation((command: string) => {
      if (command === "list_missions_by_project") return Promise.resolve(missions);
      if (command === "get_project_by_code") return Promise.resolve(project);
      if (command === "list_users") return Promise.resolve(people);
      if (command === "current_user") return Promise.resolve(member);
      if (command === "list_project_branches") return Promise.resolve([]);
      return Promise.resolve({});
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    expect(
      screen.queryByRole("button", { name: /create a mission/i }),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /change the assignees/i }),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /delete the mission/i }),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", {
        name: /assign the missions with the agent/i,
      }),
    ).not.toBeInTheDocument();
  });

  it("keeps the create control within reach when the project has no missions", async () => {
    mockInvoke.mockImplementation((command: string) => {
      if (command === "list_missions_by_project") return Promise.resolve([]);
      if (command === "get_project_by_code") return Promise.resolve(project);
      if (command === "list_users") return Promise.resolve(people);
      if (command === "current_user") return Promise.resolve(user);
      if (command === "list_project_branches") return Promise.resolve([]);
      return Promise.resolve({});
    });

    await renderPage();

    // The page says there are nothing to show, and the control that
    // makes the first mission is still there — otherwise the kind is
    // addressable but can never be staffed.
    expect(await screen.findByText(/no missions yet/i)).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /create a mission/i }),
    ).toBeInTheDocument();
  });

  it("makes a mission with the code the leader typed", async () => {
    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    await userEvent.click(
      screen.getByRole("button", { name: /create a mission/i }),
    );
    await userEvent.type(
      screen.getByRole("textbox", { name: /mission code/i }),
      "PK",
    );
    await userEvent.click(screen.getByRole("button", { name: /^create$/i }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("create_mission", {
        projectCode: "AEGIS-1",
        missionKind: "crf",
        missionCode: "PK",
        assignees: [],
      });
    });
  });

  it("opens the drawer that staffs a mission when the reader asks for it", async () => {
    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DM")).toBeInTheDocument();
    });

    await userEvent.click(
      screen.getAllByRole("button", { name: /change the assignees/i })[1]!,
    );

    // The drawer is about the mission the reader picked.
    expect(
      await screen.findByRole("heading", { name: /assign mission/i }),
    ).toBeInTheDocument();
    expect(screen.getByText(/assignees for dm/i)).toBeInTheDocument();
  });

  it("takes a person off the mission from the drawer", async () => {
    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DM")).toBeInTheDocument();
    });

    await userEvent.click(
      screen.getAllByRole("button", { name: /change the assignees/i })[1]!,
    );
    await screen.findByRole("heading", { name: /assign mission/i });

    await userEvent.click(
      screen.getAllByRole("button", { name: /^remove$/i })[0]!,
    );

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("remove_assignee", {
        missionId: 2,
        assigneeId: 1,
      });
    });
  });

  it("asks before it removes a mission, and then removes it", async () => {
    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });

    await userEvent.click(
      screen.getAllByRole("button", { name: /delete the mission/i })[0]!,
    );

    // It asks first: the mission is named, and nothing has been sent.
    expect(
      await screen.findByText(/delete the mission "ae"/i),
    ).toBeInTheDocument();
    expect(
      mockInvoke.mock.calls.some(([command]) => command === "delete_mission"),
    ).toBe(false);

    await userEvent.click(screen.getByRole("button", { name: /^delete$/i }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("delete_mission", { id: 1 });
    });
  });
});

describe("the auto mission assignment drawer", () => {
  /** The conversation the turn opens. */
  const CONVERSATION_ID = "6f0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";
  /** The agent mission the assignment is recorded on. */
  const ASSIGNMENT_MISSION_ID = "9a0c1a3e-2f4b-4c8a-9d1e-5a7b3c9d2e11";

  /** The channel the turn streams into. */
  function theChannel(): {
    onmessage: (event: unknown) => void;
  } {
    const call = mockInvoke.mock.calls.find(
      ([command]) => command === "agent_send_message",
    );
    const args = call?.[1] as Record<string, unknown> | undefined;
    return args?.channel as { onmessage: (event: unknown) => void };
  }

  /** The turns the chat asked the desktop to run. */
  function theTurns(): { command: string; args?: Record<string, unknown> }[] {
    return mockInvoke.mock.calls
      .filter(([command]) => command === "agent_send_message")
      .map(([command, args]) => ({
        command,
        args: args as Record<string, unknown> | undefined,
      }));
  }

  beforeEach(() => {
    mockInvoke.mockImplementation(
      (command: string) => {
        if (command === "list_missions_by_project") {
          return Promise.resolve(missions);
        }
        if (command === "get_project_by_code") {
          return Promise.resolve(project);
        }
        if (command === "list_users") return Promise.resolve(people);
        if (command === "current_user") return Promise.resolve(user);
        if (command === "list_project_branches") return Promise.resolve([]);
        if (command === "list_agent_conversations") return Promise.resolve([]);
        if (command === "agent_subscribe_turns") return Promise.resolve(undefined);
        if (command === "get_agent_mission_by_natural_key") {
          // The assignment has not been recorded yet.
          return Promise.reject({
            kind: "http",
            status: 404,
            code: "not_found",
            message: "the agent mission is not there",
          });
        }
        if (command === "create_agent_mission") {
          return Promise.resolve({
            id: ASSIGNMENT_MISSION_ID,
            projectCode: "AEGIS-1",
            missionKind: "assignment",
            missionCode: "crf",
            missionSummary: null,
            createdAt: "",
            updatedAt: "",
          });
        }
        if (command === "create_agent_mission_attempt") {
          return Promise.resolve({
            id: "attempt-1",
            agentMissionId: ASSIGNMENT_MISSION_ID,
            owner: "system",
            customAgentCode: "mission-assignor",
            conversationId: CONVERSATION_ID,
            createdAt: "",
            updatedAt: "",
          });
        }
        if (command === "agent_send_message") {
          // The turn is still running: it ends when the test says so.
          return new Promise<never>(() => undefined);
        }
        return Promise.resolve({});
      },
    );
  });

  /** Open the drawer. */
  async function openTheDrawer() {
    await renderPage();
    await waitFor(() => {
      expect(screen.getByText("AE")).toBeInTheDocument();
    });
    await userEvent.click(
      screen.getByRole("button", { name: /assign the missions with the agent/i }),
    );
  }

  it("asks the agent to assign that kind of mission for that project", async () => {
    await openTheDrawer();

    await waitFor(() => {
      expect(theTurns().length).toBe(1);
    });

    expect(theTurns()[0]?.args?.text).toBe(
      "Assign crf missions for project AEGIS-1",
    );
    // The turn runs under the custom agent that does the assigning.
    expect(theTurns()[0]?.args?.customAgentCode).toBe("mission-assignor");
  });

  it("shows no list of the user's conversations", async () => {
    await openTheDrawer();

    await waitFor(() => {
      expect(theTurns().length).toBe(1);
    });

    expect(
      screen.queryByRole("button", { name: /new conversation/i }),
    ).not.toBeInTheDocument();
  });

  it("reads the missions again when the drawer is closed", async () => {
    await openTheDrawer();

    await waitFor(() => {
      expect(theTurns().length).toBe(1);
    });

    const readsBefore = mockInvoke.mock.calls.filter(
      ([command]) => command === "list_missions_by_project",
    ).length;

    await userEvent.click(screen.getByRole("button", { name: /^close$/i }));

    // The agent may have staffed the missions while the drawer was
    // open, so the list is read again when the drawer is closed.
    await waitFor(() => {
      const reads = mockInvoke.mock.calls.filter(
        ([command]) => command === "list_missions_by_project",
      ).length;
      expect(reads).toBeGreaterThan(readsBefore);
    });
  });

  it("records the conversation on an assignment agent mission and its attempt", async () => {
    await openTheDrawer();

    await waitFor(() => {
      expect(theTurns().length).toBe(1);
    });

    // The turn opens the conversation.
    theChannel().onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: "turn-1",
    });

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("create_agent_mission", {
        body: {
          projectCode: "AEGIS-1",
          missionKind: "assignment",
          missionCode: "crf",
        },
      });
    });
    expect(mockInvoke).toHaveBeenCalledWith("create_agent_mission_attempt", {
      agentMissionId: ASSIGNMENT_MISSION_ID,
      body: {
        owner: "system",
        customAgentCode: "mission-assignor",
        conversationId: CONVERSATION_ID,
      },
    });
  });

  it("re-reads the attempts once the conversation is recorded", async () => {
    // The assignment's agent mission is there, and has no attempt yet.
    const attempts: unknown[] = [];

    mockInvoke.mockImplementation((command: string) => {
      if (command === "list_missions_by_project") {
        return Promise.resolve(missions);
      }
      if (command === "get_project_by_code") {
        return Promise.resolve(project);
      }
      if (command === "list_users") return Promise.resolve(people);
      if (command === "current_user") return Promise.resolve(user);
      if (command === "list_project_branches") return Promise.resolve([]);
      if (command === "list_agent_conversations") return Promise.resolve([]);
      if (command === "agent_subscribe_turns") return Promise.resolve(undefined);
      if (command === "get_agent_mission_by_natural_key") {
        return Promise.resolve({
          id: ASSIGNMENT_MISSION_ID,
          projectCode: "AEGIS-1",
          missionKind: "assignment",
          missionCode: "crf",
          missionSummary: null,
          createdAt: "",
          updatedAt: "",
        });
      }
      if (command === "list_agent_mission_attempts") {
        return Promise.resolve(attempts);
      }
      if (command === "create_agent_mission_attempt") {
        attempts.push({
          id: "attempt-1",
          agentMissionId: ASSIGNMENT_MISSION_ID,
          owner: "system",
          customAgentCode: "mission-assignor",
          conversationId: CONVERSATION_ID,
          createdAt: "",
          updatedAt: "",
        });
        return Promise.resolve({});
      }
      if (command === "agent_send_message") {
        // The turn is still running: it ends when the test says so.
        return new Promise<never>(() => undefined);
      }
      return Promise.resolve({});
    });

    await openTheDrawer();

    await waitFor(() => {
      expect(theTurns().length).toBe(1);
    });

    // The turn opens the conversation.
    theChannel().onmessage({
      type: "started",
      conversationId: CONVERSATION_ID,
      turnId: "turn-1",
    });

    // The attempts are read again once the attempt is made. Without it
    // the drawer keeps the empty list it read before, and a later visit
    // finds no conversation and starts a second one.
    await waitFor(() => {
      const reads = mockInvoke.mock.calls.filter(
        ([command]) => command === "list_agent_mission_attempts",
      );
      expect(reads.length).toBeGreaterThan(1);
    });
  });

  it("never hands the assignment to the agent mission controller", async () => {
    await openTheDrawer();

    await waitFor(() => {
      expect(theTurns().length).toBe(1);
    });

    expect(
      mockInvoke.mock.calls.some(([command]) =>
        command.startsWith("start_agent_mission"),
      ),
    ).toBe(false);
  });

  it("opens the conversation the assignment was recorded on", async () => {
    mockInvoke.mockImplementation(
      (command: string) => {
        if (command === "list_missions_by_project") {
          return Promise.resolve(missions);
        }
        if (command === "get_project_by_code") {
          return Promise.resolve(project);
        }
        if (command === "list_users") return Promise.resolve(people);
        if (command === "current_user") return Promise.resolve(user);
        if (command === "list_project_branches") return Promise.resolve([]);
        if (command === "list_agent_conversations") return Promise.resolve([]);
        if (command === "agent_subscribe_turns") return Promise.resolve(undefined);
        if (command === "get_agent_mission_by_natural_key") {
          return Promise.resolve({
            id: ASSIGNMENT_MISSION_ID,
            projectCode: "AEGIS-1",
            missionKind: "assignment",
            missionCode: "crf",
            missionSummary: null,
            createdAt: "",
            updatedAt: "",
          });
        }
        if (command === "list_agent_mission_attempts") {
          return Promise.resolve([
            {
              id: "attempt-1",
              agentMissionId: ASSIGNMENT_MISSION_ID,
              owner: "system",
              customAgentCode: "mission-assignor",
              conversationId: CONVERSATION_ID,
              createdAt: "",
              updatedAt: "",
            },
          ]);
        }
        if (command === "get_agent_conversation") {
          return Promise.resolve({
            id: CONVERSATION_ID,
            ownerCode: "alice",
            title: "Assign crf missions for project AEGIS-1",
            currentLeafTurnId: null,
            createdAt: "",
            updatedAt: "",
            turns: [],
            activePath: [],
            summaries: [],
          });
        }
        return Promise.resolve({});
      },
    );

    await openTheDrawer();

    // The conversation is the one that was recorded, and nothing is sent.
    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("get_agent_conversation", {
        conversationId: CONVERSATION_ID,
      });
    });
    expect(theTurns().length).toBe(0);
  });
});
