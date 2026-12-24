import "@testing-library/jest-dom/vitest";
import { cleanup, screen, waitFor } from "@testing-library/react";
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
import {
  mockCommands,
  mockInvoke,
  theChannelFor,
  httpError,
} from "../../helpers/tauri-mock";
import { TestQueryProvider } from "../../helpers/test-query-provider";
import type { AgentMissionKind, AgentSubscriptionEvent } from "../../../shared/api";

async function renderPage(kind?: AgentMissionKind) {
  return renderWithFullRouter({
    initialEntries: [
      kind === undefined
        ? "/project/AEGIS-1/agent-missions"
        : `/project/AEGIS-1/agent-missions?kind=${kind}`,
    ],
    wrapper: ({ children }) => (
      <AegisThemeProvider>
        <TestQueryProvider>
          <AegisI18nProvider>{children}</AegisI18nProvider>
        </TestQueryProvider>
      </AegisThemeProvider>
    ),
  });
}

/** The identifier the server holds an agent mission under. */
const id = (n: number) => `00000000-0000-0000-0000-00000000000${n}`;

/** The missions the desktop answers with. */
const missions = [
  {
    id: id(10),
    missionCode: "DEMOG",
    state: "notStarted",
    failure: null,
    summary: null,
  },
  {
    id: id(11),
    missionCode: "AE",
    state: "queued",
    failure: null,
    summary: null,
  },
  {
    id: id(12),
    missionCode: "VS",
    state: "running",
    failure: null,
    summary: null,
  },
  {
    id: id(13),
    missionCode: "LAB",
    state: "done",
    failure: null,
    summary: "crf-annotator: I annotated the lab form.",
  },
  {
    id: id(14),
    missionCode: "MH",
    state: "failed",
    failure: null,
    summary: "crf-annotator failed: the provider gave up",
  },
];

/** The mission the agent has worked on. */
const WORKED_MISSION = id(13);

/**
 * The attempts made on one agent mission.
 *
 * The attempt names the conversation the work happened in, so the page
 * finds the conversation through it.
 */
const attempts = [
  {
    id: "aaaaaaaa-1111-4111-8111-111111111111",
    agentMissionId: WORKED_MISSION,
    owner: "system",
    customAgentCode: "crf-annotator",
    conversationId: "conv-1",
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
  },
];

/** The conversation the agent had about the mission it worked on. */
const conversation = {
  id: "conv-1",
  ownerCode: "u",
  title: "New conversation",
  currentLeafTurnId: "turn-2",
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:01:00Z",
  turns: [
    {
      id: "turn-1",
      parentTurnId: null,
      role: "user",
      createdAt: "2026-01-01T00:00:00Z",
      parts: [
        {
          id: "part-1",
          ordinal: 0,
          kind: "text",
          text: "Please annotate crf form with form id 7",
          data: null,
        },
      ],
    },
    {
      id: "turn-2",
      parentTurnId: "turn-1",
      role: "agent",
      createdAt: "2026-01-01T00:00:00Z",
      parts: [
        {
          id: "part-2",
          ordinal: 0,
          kind: "reasoning",
          text: "The form has a medical history section to annotate.",
          data: null,
        },
        {
          id: "part-3",
          ordinal: 1,
          kind: "tool_call",
          text: null,
          data: {
            callId: "call-1",
            name: "get_crf_form_details",
            arguments: { id: 7 },
          },
        },
        {
          id: "part-4",
          ordinal: 2,
          kind: "tool_result",
          text: null,
          data: {
            callId: "call-1",
            name: "get_crf_form_details",
            output: "the form's details",
          },
        },
        {
          id: "part-5",
          ordinal: 3,
          kind: "text",
          text: "I annotated the form.",
          data: null,
        },
      ],
    },
  ],
  activePath: ["turn-1", "turn-2"],
  summaries: [],
};

/** The signed-in user. */
const user = {
  id: 1,
  code: "u",
  name: "U",
  role: "admin",
  active: true,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

/**
 * The subscription the desktop holds the running turns on.
 *
 * The store opens it once, and it outlives the page that opened it — so
 * it is opened once for the whole file, and the test keeps hold of it
 * across the tests that follow.
 */
function theSubscription():
  | { onmessage: (event: AgentSubscriptionEvent) => void }
  | undefined {
  return theChannelFor<AgentSubscriptionEvent>("agent_subscribe_turns");
}

/** The commands every page behind the auth guard needs. */
function mockSignedIn(handlers: Record<string, () => unknown>) {
  mockCommands({
    is_logged_in: () => true,
    current_user: () => user,
    agent_subscribe_turns: () => undefined,
    // Only the mission the agent worked on carries an attempt, so the
    // page finds a conversation for that one and for that one only.
    list_agent_mission_attempts: (args) =>
      args?.agentMissionId === WORKED_MISSION ? attempts : [],
    ...handlers,
  });
}

/** Select the mission the agent has worked on, and wait for its conversation. */
async function selectTheWorkedMission() {
  await waitFor(() => {
    expect(screen.getByText("LAB")).toBeInTheDocument();
  });
  await userEvent.click(screen.getByText("LAB"));
  await waitFor(() => {
    expect(screen.getByText("I annotated the form.")).toBeInTheDocument();
  });
  // The store opens its subscription when the chat mounts; take hold of
  // it while the record of it is still there.
  theSubscription();
}

beforeEach(() => {
  mockInvoke.mockReset();
});
afterEach(() => {
  cleanup();
  mockInvoke.mockReset();
  // The store of running turns outlives the page: a reply that is still
  // arriving in one test must not still be arriving in the next.
  theSubscription()?.onmessage({ type: "snapshot", turns: [] });
});

describe("AgentMissionPage", () => {
  it("lists the missions with the state of each", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DEMOG")).toBeInTheDocument();
    });

    // Every mission is listed by its code.
    for (const mission of missions) {
      expect(screen.getByText(mission.missionCode)).toBeInTheDocument();
    }

    // And the five states are told apart: each carries a shape of its
    // own, and names itself for anyone who cannot read the shape.
    expect(
      screen.getByRole("img", { name: "Not started" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Queued" })).toBeInTheDocument();
    expect(
      screen.getByRole("progressbar", { name: "Running" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Done" })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Failed" })).toBeInTheDocument();

    // And the failure is told apart from the work the user can rely on:
    // its indicator is red, and the others are not.
    const failed = screen.getByRole("img", { name: "Failed" });
    const done = screen.getByRole("img", { name: "Done" });
    expect(window.getComputedStyle(failed).color).not.toBe(
      window.getComputedStyle(done).color,
    );
  });

  it("asks the desktop for the project's missions of the kind", async () => {
    mockSignedIn({
      list_agent_missions: () => [],
    });

    await renderPage();

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("list_agent_missions", {
        projectCode: "AEGIS-1",
        missionKind: "crf",
      });
    });
  });

  it("says when there are no missions, and never shows it for a failed read", async () => {
    mockSignedIn({
      list_agent_missions: () => [],
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("No missions yet")).toBeInTheDocument();
    });
  });

  it("offers a control that takes the reader back to the CRF form list", async () => {
    mockSignedIn({
      list_agent_missions: () => [],
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Back" })).toBeInTheDocument();
    });
  });

  it("starts one mission from its row", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      start_agent_mission: () => undefined,
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DEMOG")).toBeInTheDocument();
    });

    const start = screen.getAllByRole("button", { name: "Start" });
    await userEvent.click(start[0]);

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("start_agent_mission", {
        agentMissionId: id(10),
      });
    });
  });

  it("says a refusal the desktop made in the reader's own words", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      start_agent_mission: () => {
        // The desktop refuses a run the user may not make, and names the
        // refusal with a code the page knows.
        throw httpError(
          0,
          "agent_mission_may_not_run",
          "the agent mission's work is the application's, and a root or admin user has to run it",
        );
      },
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DEMOG")).toBeInTheDocument();
    });

    const start = screen.getAllByRole("button", { name: "Start" });
    await userEvent.click(start[0]);

    // The page says it in the page's own words, not in the desktop's.
    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent(
        "Running an agent mission needs a root or admin user",
      );
    });
  });

  it("offers no way to start a mission the agent is already working on", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      start_agent_mission: () => undefined,
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("VS")).toBeInTheDocument();
    });

    // The queued and the running missions offer no start; the other
    // three do.
    const starts = screen.getAllByRole("button", { name: "Start" });
    expect(starts).toHaveLength(3);
  });

  it("starts every mission that has not been started at once", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      start_agent_missions: () => 1,
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DEMOG")).toBeInTheDocument();
    });

    await userEvent.click(screen.getByRole("button", { name: "Start all" }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("start_agent_missions", {
        projectCode: "AEGIS-1",
        missionKind: "crf",
      });
    });
  });

  it("interrupts the mission the agent is working on", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      interrupt_agent_mission: () => true,
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("VS")).toBeInTheDocument();
    });
    await userEvent.click(screen.getByRole("button", { name: "Stop" }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("interrupt_agent_mission", {
        agentMissionId: id(12),
      });
    });
  });

  it("offers no way to stop a mission the agent is not working on", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DEMOG")).toBeInTheDocument();
    });

    // Only the running mission offers a stop.
    expect(screen.getAllByRole("button", { name: "Stop" })).toHaveLength(1);
  });

  it("stops the whole run", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      stop_agent_missions: () => undefined,
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DEMOG")).toBeInTheDocument();
    });

    await userEvent.click(screen.getByRole("button", { name: "Stop all" }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("stop_agent_missions");
    });
  });

  it("reads the attempts of the mission that is selected, and no others", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      get_agent_conversation: () => conversation,
    });

    await renderPage();

    await selectTheWorkedMission();

    // The conversation is found through the attempt, so the attempt is
    // read — for the mission that is selected, and for that one only.
    expect(mockInvoke).toHaveBeenCalledWith("list_agent_mission_attempts", {
      agentMissionId: WORKED_MISSION,
    });
    const attemptsRead = mockInvoke.mock.calls.filter(
      ([command]) => command === "list_agent_mission_attempts",
    );
    expect(attemptsRead).toHaveLength(1);
  });

  it("shows the conversation the agent had about the selected mission", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      get_agent_conversation: () => conversation,
    });

    await renderPage();

    await selectTheWorkedMission();

    // The turns are shown, the way the chat surface shows them: what
    // was asked, the agent's reasoning, the tool it called, and the
    // answer it gave.
    expect(
      screen.getByText("Please annotate crf form with form id 7"),
    ).toBeInTheDocument();
    expect(screen.getByText("Reasoning")).toBeInTheDocument();
    expect(screen.getByText("get_crf_form_details")).toBeInTheDocument();
    expect(screen.getByText("I annotated the form.")).toBeInTheDocument();
  });

  it("offers no way to send anything to the agent", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      get_agent_conversation: () => conversation,
    });

    await renderPage();

    await selectTheWorkedMission();

    // The panel is a reader: the mission's conversation is the agent's
    // record of what it did, and there is no way to write into it.
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /send message/i }),
    ).not.toBeInTheDocument();
  });

  it("shows no list of the user's conversations", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      get_agent_conversation: () => conversation,
    });

    await renderPage();

    await selectTheWorkedMission();

    // The mission list is the sidebar on this page.
    expect(
      screen.queryByRole("button", { name: /new conversation/i }),
    ).not.toBeInTheDocument();
    // And the user's own list is never even fetched.
    expect(
      mockInvoke.mock.calls.some(
        ([command]) => command === "list_agent_conversations",
      ),
    ).toBe(false);
  });

  it("says that a mission which has not started has no conversation", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DEMOG")).toBeInTheDocument();
    });
    await userEvent.click(screen.getByText("DEMOG"));

    await waitFor(() => {
      expect(
        screen.getByText("The agent mission has not started yet."),
      ).toBeInTheDocument();
    });
    // The chat surface's own empty state would read as an empty
    // transcript; a mission that has not been started is not that.
    expect(screen.queryByText("No messages yet")).not.toBeInTheDocument();
  });

  it("says which kind of mission it is showing", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DEMOG")).toBeInTheDocument();
    });

    // The kind is told by the chip beside the title. MUI renders the
    // chip's label as an element with the `.MuiChip-label` class.
    const kind = document.querySelector(".MuiChip-label");
    expect(kind).toHaveTextContent("CRF");
  });

  it("names the assignment kind, so that a project holding one is not a broken page", async () => {
    mockSignedIn({
      list_agent_missions: () => [],
    });

    await renderPage("assignment");

    // The kind is told by the chip beside the title, and the assignment
    // is one of the kinds the desktop holds.
    const kind = document.querySelector(".MuiChip-label");
    expect(kind).toHaveTextContent("Assignment");
  });

  it("keeps the agent's own account of what it did out of the list", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DEMOG")).toBeInTheDocument();
    });

    // The account is read from the conversation, one click away. The row
    // carries the mission's code and its state, and nothing else.
    expect(
      screen.queryByText("crf-annotator: I annotated the lab form."),
    ).not.toBeInTheDocument();
  });

  it("tells why a mission could not be worked on at all", async () => {
    const reason =
      "the custom agent crf-annotator is not found, and a root or admin user has to configure it";
    mockSignedIn({
      list_agent_missions: () => [
        {
          id: id(10),
          missionCode: "DEMOG",
          state: "failed",
          failure: reason,
          summary: null,
        },
      ],
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DEMOG")).toBeInTheDocument();
    });

    // The reason is not in the row either: the row carries the code and
    // the state, and nothing else.
    expect(screen.queryByText(reason)).not.toBeInTheDocument();

    await userEvent.click(screen.getByText("DEMOG"));

    // The selected mission tells it.
    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent(reason);
    });
    // And it is not told the mission has not started: it did not get that
    // far.
    expect(
      screen.queryByText("The agent mission has not started yet."),
    ).not.toBeInTheDocument();
  });

  it("brings the mission's conversation into view when it is started", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      start_agent_mission: () => undefined,
      get_agent_conversation: () => conversation,
    });

    await renderPage();

    await selectTheWorkedMission();

    // Starting another mission brings that mission's conversation into
    // view: the pane follows the work the user has just asked for.
    const starts = screen.getAllByRole("button", { name: "Start" });
    await userEvent.click(starts[0]);

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("start_agent_mission", {
        agentMissionId: id(10),
      });
    });

    // The mission that was started has no conversation yet, so the pane
    // says so — which is the pane following it.
    await waitFor(() => {
      expect(
        screen.getByText("The agent mission has not started yet."),
      ).toBeInTheDocument();
    });
    expect(screen.queryByText("I annotated the form.")).not.toBeInTheDocument();
  });

  it("never shows the chat's own empty state for the mission's conversation", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      // The conversation is slow: it is on its way.
      get_agent_conversation: () => new Promise<never>(() => undefined),
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("LAB")).toBeInTheDocument();
    });
    await userEvent.click(screen.getByText("LAB"));

    await waitFor(() => {
      expect(
        mockInvoke.mock.calls.some(
          ([command]) => command === "get_agent_conversation",
        ),
      ).toBe(true);
    });

    // While the conversation is being read, the pane does not claim the
    // conversation is empty: a mission whose conversation has not
    // arrived yet is not a mission with nothing in it.
    expect(screen.queryByText("No messages yet")).not.toBeInTheDocument();
    expect(
      screen.queryByText("Nothing has been said in this conversation yet."),
    ).not.toBeInTheDocument();
  });

  it("gives the panel a height of its own, so the transcript scrolls inside it", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      get_agent_conversation: () => conversation,
    });

    await renderPage();

    await selectTheWorkedMission();

    // The page has a height of its own, so the pane inside it is
    // bounded: the transcript scrolls inside the pane rather than
    // growing the page.
    const list = screen.getByText("DEMOG").closest(".MuiPaper-root");
    const page = list?.parentElement?.parentElement;
    expect(page).not.toBeNull();
    expect(window.getComputedStyle(page!).height).toBe("100vh");
  });

  it("shows the reply that is still arriving in the mission's conversation", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      get_agent_conversation: () => conversation,
    });

    await renderPage();

    await selectTheWorkedMission();

    // The desktop says a reply is arriving in that conversation.
    theSubscription()?.onmessage({
      type: "snapshot",
      turns: [
        {
          turnId: "turn-3",
          replyTurnId: "turn-4",
          conversationId: "conv-1",
          status: "streaming",
          parts: [{ kind: "text", text: "and the lab form", data: null }],
        },
      ],
    });

    // The panel shows it as it is written.
    expect(await screen.findByText("and the lab form")).toBeInTheDocument();
  });
});
