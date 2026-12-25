import "@testing-library/jest-dom/vitest";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, cleanup, screen, waitFor } from "@testing-library/react";
import { userEvent } from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AegisI18nProvider } from "@aegis/ui/i18n";
import { AegisThemeProvider } from "@aegis/ui/theme";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import type {
  AgentMissionViewResponse,
  CrfForm,
  MissionViewResponse,
} from "../../../shared/api";
import {
  computeNewFullOrder,
  matchesStatusFilter,
} from "../../../features/crf/pages/CrfFormListPage";
import { renderWithFullRouter } from "../../helpers/file-route-utils";
import {
  httpError,
  mockCommands,
  mockInvoke,
  type CommandHandlers,
} from "../../helpers/tauri-mock";
import { TestQueryProvider } from "../../helpers/test-query-provider";

function renderPage(initialEntries: string[]) {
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

/**
 * A variant of `renderPage` that hands back the query client, so a
 * test can invalidate a query the way a mutation does.
 */
async function renderPageWithClient(initialEntries: string[]) {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
  const result = await renderWithFullRouter({
    initialEntries,
    wrapper: ({ children }) => (
      <AegisThemeProvider>
        <QueryClientProvider client={client}>
          <AegisI18nProvider>{children}</AegisI18nProvider>
        </QueryClientProvider>
      </AegisThemeProvider>
    ),
  });
  return { ...result, client };
}

const USER = {
  id: 1,
  code: "u",
  name: "U",
  role: "admin",
  active: true,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

/**
 * The project as the page reads it. Only the members matter here — the
 * leader check reads them — so the fixture carries what it needs and no
 * more.
 */
type MockProject = {
  id: number;
  code: string;
  description: string;
  members: {
    leaders: { code: string; name: string }[];
    workers: unknown[];
  };
  unblindMembers: {
    leaders: { code: string; name: string }[];
    workers: unknown[];
  };
  tags: unknown[];
  active: boolean;
  createdAt: string;
  updatedAt: string;
};

const PROJECT: MockProject = {
  id: 1,
  code: "abc",
  description: "",
  members: { leaders: [], workers: [] },
  unblindMembers: { leaders: [], workers: [] },
  tags: [],
  active: true,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

/**
 * The same project, with the signed-in user among its leaders.
 *
 * The page offers the agent-missions entry only to a leader, so a test
 * that wants the control asks for this project.
 */
const LEADER_PROJECT: MockProject = {
  ...PROJECT,
  members: { leaders: [{ code: "u", name: "U" }], workers: [] },
  unblindMembers: { leaders: [{ code: "u", name: "U" }], workers: [] },
};

function form(id: number, code: string, name: string, approved = false): CrfForm {
  return {
    id,
    versionId: 7,
    code,
    name,
    order: id,
    notSubmitted: false,
    approved,
    reference: false,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
  };
}

function mockCrfListPage(options: {
  forms: CrfForm[];
  missions?: MissionViewResponse[] | Promise<MissionViewResponse[]>;
  /** The agent missions the project already has. */
  agentMissions?: AgentMissionViewResponse[];
  /**
   * The project as the page reads it. A project with no leaders, unless
   * the test asks for `LEADER_PROJECT` — the page offers the
   * agent-missions entry only to a leader.
   */
  project?: MockProject;
  /** Commands the page does not normally call, for the test's own ends. */
  extra?: CommandHandlers;
}) {
  mockCommands({
    is_logged_in: () => true,
    current_user: () => USER,
    list_crf_versions: () => ({
      versions: [{ id: 7, projectCode: "abc", name: "v1" }],
    }),
    list_crf_forms_by_version: () => ({ forms: options.forms }),
    list_missions_by_project: () => options.missions ?? [],
    list_agent_missions_by_project: () => options.agentMissions ?? [],
    get_project_by_code: () => options.project ?? PROJECT,
    ...options.extra,
  });
}

beforeEach(() => {
  mockInvoke.mockReset();
});
afterEach(() => {
  cleanup();
  mockInvoke.mockReset();
});

describe("CrfFormListPage", () => {
  it("renders one form row from the mocked backend", async () => {
    mockCrfListPage({ forms: [form(11, "AE", "Adverse Events")] });

    renderPage(["/project/abc/crf?versionId=7"]);

    // The page renders no heading of its own — the workspace chrome names
    // the project, and the toolbar carries the version picker.
    expect(
      screen.queryByRole("heading", { name: /CRF Form List/i }),
    ).not.toBeInTheDocument();

    expect(await screen.findByText("Adverse Events")).toBeInTheDocument();
    expect(screen.getByText("AE")).toBeInTheDocument();
  });


});

describe("the Involved filter", () => {
  it("shows the forms whose mission has the user as an assignee once the missions arrive", async () => {
    // The page's missions resolve after the user has already applied the
    // filter. The filter answers for the missions it reads, so it cannot
    // answer before they arrive — but it must answer once they do.
    let releaseMissions: () => void = () => {};
    const missionsPending = new Promise<void>((resolve) => {
      releaseMissions = resolve;
    });

    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events"), form(12, "VS", "Vital Signs")],
      missions: missionsPending.then(() => [
        {
          id: 1,
          projectCode: "abc",
          missionKind: "crf",
          missionCode: "AE",
          assignees: [
            {
              id: 99,
              userCode: "u",
              role: "qc",
              createdAt: "",
              updatedAt: "",
            },
          ],
          createdAt: "",
          updatedAt: "",
        },
      ]),
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(screen.getByRole("button", { name: /filter forms/i }));
    await userEvent.click(screen.getByLabelText(/involved/i));

    // Nothing to match until the missions arrive.
    expect(screen.queryByText("Adverse Events")).not.toBeInTheDocument();

    releaseMissions();

    await waitFor(() =>
      expect(screen.getByText("Adverse Events")).toBeInTheDocument(),
    );
    expect(screen.queryByText("Vital Signs")).not.toBeInTheDocument();
  });

  it("updates the table when a mission is assigned while the list is open", async () => {
    // The page's mission starts with nobody on it. Assigning the user
    // to it invalidates the missions query, the page refetches, and the
    // form's mission now names the user as an assignee.
    let assigned = false;
    mockCommands({
      is_logged_in: () => true,
      current_user: () => USER,
      list_crf_versions: () => ({
        versions: [{ id: 7, projectCode: "abc", name: "v1" }],
      }),
      list_crf_forms_by_version: () => ({
        forms: [
          form(11, "AE", "Adverse Events"),
          form(12, "VS", "Vital Signs"),
        ],
      }),
      list_missions_by_project: () => [
        {
          id: 1,
          projectCode: "abc",
          missionKind: "crf",
          missionCode: "AE",
          assignees: assigned
            ? [
                {
                  id: 99,
                  userCode: "u",
                  role: "qc",
                  createdAt: "",
                  updatedAt: "",
                },
              ]
            : [],
          createdAt: "",
          updatedAt: "",
        },
      ],
      get_project_by_code: () => PROJECT,
    });

    const { client } = await renderPageWithClient([
      "/project/abc/crf?versionId=7",
    ]);

    await screen.findByText("Adverse Events");

    await userEvent.click(screen.getByRole("button", { name: /filter forms/i }));
    await userEvent.click(screen.getByLabelText(/involved/i));

    // Nobody is on the mission yet, so no form is involved.
    expect(screen.queryByText("Adverse Events")).not.toBeInTheDocument();

    assigned = true;
    await act(async () => {
      await client.invalidateQueries({ queryKey: ["mission"] });
    });

    await waitFor(() =>
      expect(screen.getByText("Adverse Events")).toBeInTheDocument(),
    );
    expect(screen.queryByText("Vital Signs")).not.toBeInTheDocument();
  });
});

describe("the status filter", () => {
  it("narrows the table to the forms whose status the user selected", async () => {
    mockCrfListPage({
      forms: [
        form(11, "AE", "Adverse Events", true),
        form(12, "VS", "Vital Signs", false),
      ],
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");
    await screen.findByText("Vital Signs");

    await userEvent.click(screen.getByRole("button", { name: /filter forms/i }));

    // Open the status multi-select and choose Approved.
    await userEvent.click(screen.getByLabelText(/^status$/i));
    await userEvent.click(await screen.findByRole("option", { name: "Approved" }));

    expect(screen.queryByText("Vital Signs")).not.toBeInTheDocument();
    expect(screen.getByText("Adverse Events")).toBeInTheDocument();
  });

  it("narrows the table to the forms that are not approved when Pending is chosen", async () => {
    mockCrfListPage({
      forms: [
        form(11, "AE", "Adverse Events", true),
        form(12, "VS", "Vital Signs", false),
      ],
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");
    await screen.findByText("Vital Signs");

    await userEvent.click(screen.getByRole("button", { name: /filter forms/i }));
    await userEvent.click(screen.getByLabelText(/^status$/i));
    await userEvent.click(await screen.findByRole("option", { name: "Pending" }));

    expect(screen.queryByText("Adverse Events")).not.toBeInTheDocument();
    expect(screen.getByText("Vital Signs")).toBeInTheDocument();
  });

  it("narrows the table by status and by search text together", async () => {
    mockCrfListPage({
      forms: [
        form(11, "AE", "Adverse Events", true),
        form(12, "VS", "Vital Signs", true),
        form(13, "LB", "Lab Results", false),
      ],
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(screen.getByRole("button", { name: /filter forms/i }));

    // "l" matches the Vital Signs form's name and the Lab Results
    // form's code — two of the three forms.
    await userEvent.type(
      screen.getByLabelText(/search by code or name/i),
      "l",
    );

    await waitFor(() =>
      expect(screen.queryByText("Adverse Events")).not.toBeInTheDocument(),
    );
    expect(screen.getByText("Vital Signs")).toBeInTheDocument();
    expect(screen.getByText("Lab Results")).toBeInTheDocument();

    // Narrowing by Approved leaves the one form that satisfies both.
    await userEvent.click(screen.getByLabelText(/^status$/i));
    await userEvent.click(await screen.findByRole("option", { name: "Approved" }));

    expect(screen.queryByText("Lab Results")).not.toBeInTheDocument();
    expect(screen.getByText("Vital Signs")).toBeInTheDocument();
  });

  it("restores every form when the drawer is cleared", async () => {
    mockCrfListPage({
      forms: [
        form(11, "AE", "Adverse Events", true),
        form(12, "VS", "Vital Signs", false),
      ],
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");
    await screen.findByText("Vital Signs");

    await userEvent.click(screen.getByRole("button", { name: /filter forms/i }));

    // Narrow the table three ways at once: by name, by status, and by
    // the user being involved.
    await userEvent.type(
      screen.getByLabelText(/search by code or name/i),
      "vital",
    );
    await waitFor(() =>
      expect(screen.queryByText("Adverse Events")).not.toBeInTheDocument(),
    );

    await userEvent.click(screen.getByLabelText(/^status$/i));
    await userEvent.click(await screen.findByRole("option", { name: "Approved" }));
    await userEvent.keyboard("{Escape}");

    await userEvent.click(screen.getByLabelText(/involved/i));

    expect(screen.queryByText("Adverse Events")).not.toBeInTheDocument();
    expect(screen.queryByText("Vital Signs")).not.toBeInTheDocument();

    // The status multi-select keeps its menu open, and an open menu
    // hides the drawer behind it from the accessibility tree. Dismiss
    // the menu before reaching for the drawer's own buttons.
    await userEvent.click(screen.getByRole("button", { name: /^clear$/i }));

    await waitFor(() =>
      expect(screen.getByText("Adverse Events")).toBeInTheDocument(),
    );
    expect(screen.getByText("Vital Signs")).toBeInTheDocument();
  });

  it("narrows the table by status and by the Involved filter together", async () => {
    mockCrfListPage({
      forms: [
        form(11, "AE", "Adverse Events", false),
        form(12, "VS", "Vital Signs", true),
      ],
      missions: [
        {
          id: 1,
          projectCode: "abc",
          missionKind: "crf",
          missionCode: "AE",
          assignees: [
            { id: 99, userCode: "u", role: "qc", createdAt: "", updatedAt: "" },
          ],
          createdAt: "",
          updatedAt: "",
        },
      ],
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");
    await screen.findByText("Vital Signs");

    await userEvent.click(screen.getByRole("button", { name: /filter forms/i }));

    // Involved leaves the form whose mission names the user. It is not
    // approved, so adding Approved to the selection leaves nothing.
    await userEvent.click(screen.getByLabelText(/involved/i));
    expect(screen.getByText("Adverse Events")).toBeInTheDocument();
    expect(screen.queryByText("Vital Signs")).not.toBeInTheDocument();

    await userEvent.click(screen.getByLabelText(/^status$/i));
    await userEvent.click(await screen.findByRole("option", { name: "Approved" }));

    expect(screen.queryByText("Adverse Events")).not.toBeInTheDocument();
  });
});

describe("the status column header", () => {
  it("carries the approved mark when every form in the version is approved", async () => {
    mockCrfListPage({
      forms: [
        form(11, "AE", "Adverse Events", true),
        form(12, "VS", "Vital Signs", true),
      ],
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    expect(
      await screen.findByTestId("crf-form-table-status-approved"),
    ).toBeInTheDocument();
    expect(
      screen.queryByTestId("crf-form-table-status-pending"),
    ).not.toBeInTheDocument();
  });

  it("carries the pending mark when a form in the version is not approved", async () => {
    mockCrfListPage({
      forms: [
        form(11, "AE", "Adverse Events", true),
        form(12, "VS", "Vital Signs", false),
      ],
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    expect(
      await screen.findByTestId("crf-form-table-status-pending"),
    ).toBeInTheDocument();
    expect(
      screen.queryByTestId("crf-form-table-status-approved"),
    ).not.toBeInTheDocument();
  });

  it("carries the pending mark when the version has no forms", async () => {
    mockCrfListPage({ forms: [] });

    renderPage(["/project/abc/crf?versionId=7"]);

    expect(
      await screen.findByTestId("crf-form-table-status-pending"),
    ).toBeInTheDocument();
  });

  it("keeps describing the version while the table is filtered", async () => {
    mockCrfListPage({
      forms: [
        form(11, "AE", "Adverse Events", true),
        form(12, "VS", "Vital Signs", false),
      ],
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");
    await screen.findByText("Vital Signs");

    await userEvent.click(screen.getByRole("button", { name: /filter forms/i }));
    await userEvent.click(screen.getByLabelText(/^status$/i));
    await userEvent.click(await screen.findByRole("option", { name: "Approved" }));

    // The table now shows only the approved form.
    expect(screen.queryByText("Vital Signs")).not.toBeInTheDocument();

    // The version still has an unapproved form in it, so the mark still
    // describes the version rather than the rows on screen.
    expect(
      screen.getByTestId("crf-form-table-status-pending"),
    ).toBeInTheDocument();
  });

  it("re-derives the mark when another version is selected", async () => {
    mockCommands({
      is_logged_in: () => true,
      current_user: () => USER,
      list_crf_versions: () => ({
        versions: [
          { id: 7, projectCode: "abc", name: "v1" },
          { id: 8, projectCode: "abc", name: "v2" },
        ],
      }),
      list_crf_forms_by_version: (args) => ({
        forms:
          Number(args?.versionId) === 8
            ? [form(21, "AE", "Adverse Events in v2", true)]
            : [form(11, "AE", "Adverse Events", false)],
      }),
      list_missions_by_project: () => [],
      get_project_by_code: () => PROJECT,
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    // The first version's form is not approved.
    expect(
      await screen.findByTestId("crf-form-table-status-pending"),
    ).toBeInTheDocument();

    await userEvent.click(screen.getByLabelText(/^version$/i));
    await userEvent.click(await screen.findByRole("option", { name: "v2" }));

    // The second version's form is approved.
    await waitFor(() =>
      expect(
        screen.getByTestId("crf-form-table-status-approved"),
      ).toBeInTheDocument(),
    );
  });
});

describe("the filter drawer", () => {
  it("has no Apply button, and a Close button that dismisses the drawer", async () => {
    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events")],
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(screen.getByRole("button", { name: /filter forms/i }));

    expect(screen.getByText(/Filter CRF Forms/i)).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: /^apply$/i }),
    ).not.toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: /^close$/i }));

    // The drawer takes its exit transition before it unmounts.
    await waitFor(() =>
      expect(screen.queryByText(/Filter CRF Forms/i)).not.toBeInTheDocument(),
    );
  });

  it("dismisses the drawer on Escape", async () => {
    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events")],
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(screen.getByRole("button", { name: /filter forms/i }));
    expect(screen.getByText(/Filter CRF Forms/i)).toBeInTheDocument();

    await userEvent.keyboard("{Escape}");

    // The drawer takes its exit transition before it unmounts.
    await waitFor(() =>
      expect(screen.queryByText(/Filter CRF Forms/i)).not.toBeInTheDocument(),
    );
  });
});

describe("the search box", () => {
  beforeEach(() => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("settles the list during a burst of typing, not only once the typing stops", async () => {
    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events"), form(12, "VS", "Vital Signs")],
    });

    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    await user.click(screen.getByRole("button", { name: /filter forms/i }));
    const input = screen.getByLabelText(/search by code or name/i);
    await user.click(input);

    // Type steadily, with gaps shorter than the trailing window. A
    // trailing-only debounce resets on every keystroke and never fires;
    // the shared hook's maximum wait fires a second into the burst.
    for (const ch of "Vital Sign") {
      await user.keyboard(ch);
      await vi.advanceTimersByTimeAsync(200);
    }

    // The burst is over and the trailing window has not yet elapsed,
    // but the list has already settled on what was typed during it.
    expect(screen.queryByText("Adverse Events")).not.toBeInTheDocument();
    expect(screen.getByText("Vital Signs")).toBeInTheDocument();
  });
});

describe("the agent missions control", () => {
  /** An agent mission the project already holds. */
  const agentMission = (missionCode: string): AgentMissionViewResponse => ({
    id: "11111111-1111-4111-8111-111111111111",
    projectCode: "abc",
    missionKind: "crf",
    missionCode,
    missionSummary: null,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
  });

  it("asks the desktop to create only the agent missions that do not exist yet", async () => {
    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events"), form(12, "VS", "Vital Signs")],
      // The project already has an agent mission for AE, but not for VS.
      agentMissions: [agentMission("AE")],
      project: LEADER_PROJECT,
      extra: {
        batch_create_agent_missions: () => [],
      },
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(
      await screen.findByRole("button", {
        name: /send the forms to the agent/i,
      }),
    );

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("batch_create_agent_missions", {
        body: {
          projectCode: "abc",
          missionKind: "crf",
          missionCodes: ["VS"],
        },
      });
    });
  });

  it("covers the forms of the project's other versions too", async () => {
    // The agent mission is the project's, and it is named by a form's code:
    // the second version's form has a mission of its own to have.
    mockCommands({
      is_logged_in: () => true,
      current_user: () => USER,
      list_crf_versions: () => ({
        versions: [
          { id: 7, projectCode: "abc", name: "v1" },
          { id: 8, projectCode: "abc", name: "v2" },
        ],
      }),
      list_crf_forms_by_version: (args) => ({
        forms:
          Number(args?.versionId) === 8
            ? [form(21, "LB", "Lab Results in v2")]
            : [form(11, "AE", "Adverse Events")],
      }),
      list_missions_by_project: () => [],
      list_agent_missions_by_project: () => [],
      get_project_by_code: () => LEADER_PROJECT,
      batch_create_agent_missions: () => [],
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(
      await screen.findByRole("button", {
        name: /send the forms to the agent/i,
      }),
    );

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("batch_create_agent_missions", {
        body: {
          projectCode: "abc",
          missionKind: "crf",
          missionCodes: ["AE", "LB"],
        },
      });
    });
  });

  it("asks for nothing when every form already has an agent mission", async () => {
    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events")],
      // The project already has an agent mission for AE.
      agentMissions: [agentMission("AE")],
      project: LEADER_PROJECT,
      extra: {
        batch_create_agent_missions: () => [],
      },
    });

    const { router } = await renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(
      await screen.findByRole("button", {
        name: /send the forms to the agent/i,
      }),
    );

    // The desktop is not asked to create a batch that would be empty.
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "batch_create_agent_missions",
      expect.anything(),
    );

    // And the user goes to the missions that are already there.
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/project/abc/agent-missions");
    });
  });

  it("tells the user the work has started before the page changes", async () => {
    // The creation takes a moment, so the dialog is there to be seen.
    let release: () => void = () => {};
    const creating = new Promise<void>((resolve) => {
      release = resolve;
    });

    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events")],
      project: LEADER_PROJECT,
      extra: {
        batch_create_agent_missions: () => creating.then(() => []),
      },
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(
      await screen.findByRole("button", {
        name: /send the forms to the agent/i,
      }),
    );

    expect(await screen.findByText("Agent missions")).toBeInTheDocument();
    expect(
      screen.getByText(/creating the agent missions/i),
    ).toBeInTheDocument();

    release();
  });

  it("opens the agent mission page once the missions are made", async () => {
    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events")],
      project: LEADER_PROJECT,
      extra: {
        batch_create_agent_missions: () => [agentMission("AE")],
      },
    });

    const { router } = await renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(
      await screen.findByRole("button", {
        name: /send the forms to the agent/i,
      }),
    );

    // The dialog closes by itself and the page goes to the missions.
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/project/abc/agent-missions");
    });
    expect(router.state.location.search).toEqual({ kind: "crf" });
  });

  it("keeps the dialog open when the creation fails", async () => {
    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events")],
      project: LEADER_PROJECT,
      extra: {
        batch_create_agent_missions: () => {
          throw httpError(
            500,
            "server_error",
            "the server could not create the missions",
          );
        },
      },
    });

    const { router } = await renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(
      await screen.findByRole("button", {
        name: /send the forms to the agent/i,
      }),
    );

    // The failure is there to be read, and the page has not changed.
    expect(
      await screen.findByText(/the server could not create the missions/i),
    ).toBeInTheDocument();
    expect(router.state.location.pathname).toBe("/project/abc/crf");
  });

  it("is not offered to a user who does not lead the project", async () => {
    // The work is the application's, and the server's rules leave it to
    // a leader of the project — so the entry is not offered to anyone
    // else. The default project has no leaders.
    //
    // The signed-in user is held back so the test can see both moments:
    // the page's answer is unknown, and the page's answer is no.
    let releaseUser: () => void = () => {};
    const userRead = new Promise<typeof USER>((resolve) => {
      releaseUser = () => resolve(USER);
    });

    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events")],
      extra: { current_user: () => userRead },
    });

    renderPage(["/project/abc/crf?versionId=7"]);

    await screen.findByText("Adverse Events");

    // The user has not arrived, so the page does not yet know who leads
    // the project — and the control is offered to nobody, the same as
    // the create-version affordance beside it.
    expect(
      screen.queryByRole("button", { name: /send the forms to the agent/i }),
    ).not.toBeInTheDocument();

    // Now the user arrives, and the page reads the project.
    await act(async () => {
      releaseUser();
      await userRead;
    });

    // The page knows now, and the answer is no.
    expect(
      screen.queryByRole("button", { name: /send the forms to the agent/i }),
    ).not.toBeInTheDocument();
  });
});

describe("matchesStatusFilter", () => {
  const approved = form(11, "AE", "Adverse Events", true);
  const pending = form(12, "VS", "Vital Signs", false);

  it("passes every form when no status is selected", () => {
    expect(matchesStatusFilter(approved, [])).toBe(true);
    expect(matchesStatusFilter(pending, [])).toBe(true);
  });

  it("passes only the approved forms when Approved is selected", () => {
    expect(matchesStatusFilter(approved, ["approved"])).toBe(true);
    expect(matchesStatusFilter(pending, ["approved"])).toBe(false);
  });

  it("passes only the forms that are not approved when Pending is selected", () => {
    expect(matchesStatusFilter(approved, ["pending"])).toBe(false);
    expect(matchesStatusFilter(pending, ["pending"])).toBe(true);
  });

  it("passes every form when both statuses are selected", () => {
    expect(matchesStatusFilter(approved, ["approved", "pending"])).toBe(true);
    expect(matchesStatusFilter(pending, ["approved", "pending"])).toBe(true);
  });

  it("treats a form that is not submitted as pending", () => {
    // Not submitted is a submission flag, not an approval state: a
    // form that has not been submitted has not been approved either.
    const notSubmitted: CrfForm = {
      ...pending,
      notSubmitted: true,
    };
    expect(matchesStatusFilter(notSubmitted, ["pending"])).toBe(true);
    expect(matchesStatusFilter(notSubmitted, ["approved"])).toBe(false);
  });
});

describe("computeNewFullOrder", () => {
  const row = (id: number, code: string): CrfForm => ({
    id,
    versionId: 7,
    code,
    name: `Form ${code}`,
    order: id,
    notSubmitted: false,
    approved: false,
    reference: false,
    createdAt: "",
    updatedAt: "",
  });

  it("returns an empty array when allRows is empty", () => {
    expect(computeNewFullOrder([], [], [])).toEqual([]);
  });

  it("returns newVisibleIds unchanged when filteredRows equals allRows", () => {
    const allRows = [row(1, "AE"), row(2, "VS"), row(3, "LB")];
    const newOrder = computeNewFullOrder(allRows, [3, 1, 2], allRows);
    expect(newOrder).toEqual([3, 1, 2]);
  });

  it("splices the new visible order into the original full order, keeping hidden rows at their original slots", () => {
    // full = [A, B, C, D, E]; visible = [A, C, E]; newVisible = [E, A, C]
    // expected full = [E, B, A, D, C]
    const allRows = [
      row(1, "A"),
      row(2, "B"),
      row(3, "C"),
      row(4, "D"),
      row(5, "E"),
    ];
    const visibleRows = [allRows[0]!, allRows[2]!, allRows[4]!];
    expect(computeNewFullOrder(allRows, [5, 1, 3], visibleRows)).toEqual([
      5, 2, 1, 4, 3,
    ]);
  });

  it("falls back to the original id at a visible slot when newVisibleIds runs short", () => {
    // Defensive: cursor exhausted → preserve original id.
    const allRows = [row(1, "A"), row(2, "B"), row(3, "C")];
    const visibleRows = [allRows[0]!, allRows[2]!];
    const out = computeNewFullOrder(allRows, [1], visibleRows);
    // The visible set in allRows is [A, C]; cursor consumes newVisibleIds[0]=1 → A;
    // then C slot — cursor >= 1 → fall back to original id 3.
    expect(out).toEqual([1, 2, 3]);
  });

  it("ignores a newVisibleIds tail beyond visibleRows.length", () => {
    const allRows = [row(1, "A"), row(2, "B"), row(3, "C")];
    const visibleRows = [allRows[0]!];
    const out = computeNewFullOrder(allRows, [1, 99, 99], visibleRows);
    expect(out).toEqual([1, 2, 3]);
  });

  it("produces a full-length output regardless of input edge cases", () => {
    const allRows = [row(1, "A"), row(2, "B"), row(3, "C"), row(4, "D")];
    expect(computeNewFullOrder(allRows, [], [])).toEqual([1, 2, 3, 4]);
  });
});
describe("the CRF form list hands over to the mission assignment page", () => {
  /** Open the tools menu. */
  async function openTheToolsMenu() {
    await userEvent.click(
      screen.getByRole("button", { name: /open crf tools/i }),
    );
  }

  /**
   * The mission assignment entry, once the page may press it.
   *
   * The entry is disabled while the codes that are already taken are
   * still being read, so a test that presses it waits for that.
   */
  async function theMissionAssignmentEntry() {
    const entry = await screen.findByRole("menuitem", {
      name: /mission assignment/i,
    });
    await waitFor(() => {
      expect(entry).not.toHaveClass("Mui-disabled");
    });
    return entry;
  }

  it("offers the mission assignment page in the tools menu", async () => {
    mockCrfListPage({ forms: [form(11, "AE", "Adverse Events")] });

    renderPage(["/project/abc/crf?versionId=7"]);

    await waitFor(() => {
      expect(screen.getByText("Adverse Events")).toBeInTheDocument();
    });

    await openTheToolsMenu();

    expect(
      await screen.findByRole("menuitem", { name: /mission assignment/i }),
    ).toBeInTheDocument();
  });

  it("withholds the entry while the codes that are taken are still being read", async () => {
    // The project's missions have not been read yet, so the codes that
    // are already taken are not known — and a code that is already
    // taken fails the whole batch the page makes on the way there.
    let releaseMissions: () => void = () => {};
    const missionsPending = new Promise<void>((resolve) => {
      releaseMissions = resolve;
    });

    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events")],
      project: LEADER_PROJECT,
      missions: missionsPending.then(() => []),
      extra: {
        batch_create_missions: () => [],
      },
    });

    await renderPage(["/project/abc/crf?versionId=7"]);

    await waitFor(() => {
      expect(screen.getByText("Adverse Events")).toBeInTheDocument();
    });

    await openTheToolsMenu();
    const entry = await screen.findByRole("menuitem", {
      name: /mission assignment/i,
    });

    // The entry is there, but it is marked disabled: the page cannot
    // press it while the codes that are already taken are unknown.
    expect(entry).toHaveClass("Mui-disabled");

    releaseMissions();
  });

  it("makes the missions that are missing and then goes to the page", async () => {
    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events"), form(12, "DM", "Demographics")],
      project: LEADER_PROJECT,
      extra: {
        batch_create_missions: () => [],
      },
    });

    const { router } = await renderPage(["/project/abc/crf?versionId=7"]);

    await waitFor(() => {
      expect(screen.getByText("Adverse Events")).toBeInTheDocument();
    });

    await openTheToolsMenu();
    await userEvent.click(await theMissionAssignmentEntry());

    // The missing missions are made in one batch first: a form with no
    // mission is work that cannot be staffed.
    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("batch_create_missions", {
        projectCode: "abc",
        missionKind: "crf",
        missionCodes: ["AE", "DM"],
      });
    });

    // And the reader is taken to the page once they are made.
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/project/abc/missions/crf");
    });
  });

  it("goes straight to the page when every form already has its mission", async () => {
    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events")],
      missions: [
        {
          id: 1,
          projectCode: "abc",
          missionKind: "crf",
          missionCode: "AE",
          assignees: [],
          createdAt: "",
          updatedAt: "",
        },
      ],
      project: LEADER_PROJECT,
      extra: {
        batch_create_missions: () => [],
      },
    });

    const { router } = await renderPage(["/project/abc/crf?versionId=7"]);

    await waitFor(() => {
      expect(screen.getByText("Adverse Events")).toBeInTheDocument();
    });

    await openTheToolsMenu();
    await userEvent.click(await theMissionAssignmentEntry());

    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/project/abc/missions/crf");
    });
    expect(
      mockInvoke.mock.calls.some(
        ([command]) => command === "batch_create_missions",
      ),
    ).toBe(false);
  });

  it("makes nothing for a member who does not lead the project", async () => {
    mockCrfListPage({
      forms: [form(11, "AE", "Adverse Events")],
      extra: {
        batch_create_missions: () => [],
      },
    });

    const { router } = await renderPage(["/project/abc/crf?versionId=7"]);

    await waitFor(() => {
      expect(screen.getByText("Adverse Events")).toBeInTheDocument();
    });

    await openTheToolsMenu();
    await userEvent.click(await theMissionAssignmentEntry());

    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/project/abc/missions/crf");
    });
    expect(
      mockInvoke.mock.calls.some(
        ([command]) => command === "batch_create_missions",
      ),
    ).toBe(false);
  });
});
