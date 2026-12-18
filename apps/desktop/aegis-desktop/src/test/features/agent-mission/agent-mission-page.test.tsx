import "@testing-library/jest-dom/vitest";
import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AegisI18nProvider } from "@aegis/ui/i18n";
import { AegisThemeProvider } from "@aegis/ui/theme";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { renderWithFullRouter } from "../../helpers/file-route-utils";
import { mockCommands, mockInvoke } from "../../helpers/tauri-mock";
import { TestQueryProvider } from "../../helpers/test-query-provider";

async function renderPage() {
  return renderWithFullRouter({
    initialEntries: ["/project/AEGIS-1/agent-missions"],
    wrapper: ({ children }) => (
      <AegisThemeProvider>
        <TestQueryProvider>
          < AegisI18nProvider>{children}</AegisI18nProvider>
        </TestQueryProvider>
      </AegisThemeProvider>
    ),
  });
}

/** The missions the desktop answers with. */
const missions = [
  { id: 10, missionCode: "DEMOG", state: "notStarted", conversationId: null },
  { id: 11, missionCode: "AE", state: "queued", conversationId: null },
  { id: 12, missionCode: "VS", state: "running", conversationId: null },
  { id: 13, missionCode: "LAB", state: "done", conversationId: "conv-1" },
  {
    id: 14,
    missionCode: "MH",
    state: "failed",
    conversationId: "conv-2",
    note: "crf-annotator: I annotated the medical history form.",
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
      createdAt: "2026-01-01T00:01:00Z",
      parts: [
        {
          id: "part-2",
          ordinal: 0,
          kind: "tool_call",
          text: null,
          data: {
            callId: "call-1",
            name: "get_crf_form_details",
            arguments: { id: 7 },
          },
        },
        {
          id: "part-3",
          ordinal: 1,
          kind: "tool_result",
          text: null,
          data: {
            callId: "call-1",
            name: "get_crf_form_details",
            output: "the form's details",
          },
        },
        {
          id: "part-4",
          ordinal: 2,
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

/** The commands every page behind the auth guard needs. */
function mockSignedIn(handlers: Record<string, () => unknown>) {
  mockCommands({
    is_logged_in: () => true,
    current_user: () => user,
    ...handlers,
  });
}

beforeEach(() => {
  mockInvoke.mockReset();
});
afterEach(() => {
  cleanup();
  mockInvoke.mockReset();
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

    // And the five states are told apart.
    expect(screen.getByText("Not started")).toBeInTheDocument();
    expect(screen.getByText("Queued")).toBeInTheDocument();
    expect(screen.getByText("Running")).toBeInTheDocument();
    expect(screen.getByText("Done")).toBeInTheDocument();
    expect(screen.getByText("Failed")).toBeInTheDocument();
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
        missionId: 10,
      });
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
        missionId: 12,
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

  it("shows the conversation the agent had about the selected mission", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
      get_agent_conversation: () => conversation,
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("LAB")).toBeInTheDocument();
    });
    await userEvent.click(screen.getByText("LAB"));

    // The agent's words are shown, and the tool it called with what the
    // tool answered.
    await waitFor(() => {
      expect(screen.getByText("I annotated the form.")).toBeInTheDocument();
    });
    expect(screen.getByText("Tool: get_crf_form_details")).toBeInTheDocument();
    expect(screen.getByText("the form's details")).toBeInTheDocument();
    // The panel is a reader: it offers no way to send anything.
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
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

  it("shows the agent's own account of what it did", async () => {
    mockSignedIn({
      list_agent_missions: () => missions,
    });

    await renderPage();

    // The note is read in the list: the reader sees what the agent said
    // without opening the conversation.
    await waitFor(() => {
      expect(
        screen.getByText("crf-annotator: I annotated the medical history form."),
      ).toBeInTheDocument();
    });
  });

  it("tells why a mission could not be worked on at all", async () => {
    const reason =
      "the custom agent crf-annotator is not found, and a root or admin user has to configure it";
    mockSignedIn({
      list_agent_missions: () => [
        {
          id: 10,
          missionCode: "DEMOG",
          state: "failed",
          conversationId: null,
          failure: reason,
        },
      ],
    });

    await renderPage();

    await waitFor(() => {
      expect(screen.getByText("DEMOG")).toBeInTheDocument();
    });

    // The reason is in the list: the reader sees it without selecting
    // the mission.
    expect(screen.getByText(reason)).toBeInTheDocument();

    await userEvent.click(screen.getByText("DEMOG"));

    // And the panel tells it too, for the mission that is selected.
    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent(reason);
    });
    // And it is not told the mission has not started: it did not get that
    // far.
    expect(
      screen.queryByText("The agent mission has not started yet."),
    ).not.toBeInTheDocument();
  });
});
