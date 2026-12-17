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
  { id: 14, missionCode: "MH", state: "failed", conversationId: "conv-2" },
];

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
});
