import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { userEvent } from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AegisI18nProvider } from "@aegis/ui/i18n";
import { AegisThemeProvider } from "@aegis/ui/theme";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { renderWithFullRouter } from "../../helpers/file-route-utils";
import { httpError, mockCommands, mockInvoke } from "../../helpers/tauri-mock";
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

const CURRENT_USER = {
  id: 1,
  code: "u",
  name: "U",
  role: "admin",
  active: true,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

const PROJECT = {
  id: 1,
  code: "abc",
  description: "",
  members: { leaders: [{ code: "u", name: "U" }], workers: [] },
  unblindMembers: { leaders: [], workers: [] },
  configurations: {
    language: "en",
    tags: [],
    sdtmig: { versionId: 5, versionName: "SDTMIG v3.4" },
  },
  active: true,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

/**
 * The same project, with the signed-in user among its workers rather
 * than its leaders.
 *
 * The default project makes the signed-in user a leader, so a test that
 * wants a plain member asks for this one.
 */
const MEMBER_PROJECT = {
  ...PROJECT,
  members: { leaders: [], workers: [{ code: "u", name: "U" }] },
  unblindMembers: { leaders: [], workers: [] },
};

/** The SDTM *model* domains of the version the project is aligned to. */
const MODEL_DOMAINS = [
  {
    id: 100,
    versionId: 5,
    name: "AE",
    category: "Events",
    descriptions: [
      {
        lang: "en",
        details: { description: "Adverse Events", structure: "One per subject" },
      },
    ],
    createdAt: "",
    updatedAt: "",
  },
];

const VERSION = {
  id: 7,
  projectCode: "abc",
  versionName: "2026-03-27",
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

function domain(
  id: number,
  domainCode: string,
  description: string,
  lang = "en",
) {
  return {
    id,
    sdtmProjectVersionId: 7,
    domainCode,
    category: "Events",
    descriptions: [{ lang, details: { description, structure: "" } }],
    keyVariables: [],
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
  };
}

const DOMAINS = [
  domain(11, "AE", "Adverse Events"),
  domain(12, "DM", "Demographics"),
];

const MISSIONS = [
  {
    id: 1,
    projectCode: "abc",
    missionKind: "sdtm",
    missionCode: "AE",
    assignees: [
      {
        id: 99,
        userCode: "carol",
        role: "dev",
        createdAt: "2026-01-01T00:00:00Z",
        updatedAt: "2026-01-01T00:00:00Z",
      },
    ],
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
  },
];

const USERS = [
  {
    id: 1,
    code: "carol",
    name: "Carol",
    role: "user",
    active: true,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
  },
  {
    id: 2,
    code: "dave",
    name: "Dave",
    role: "user",
    active: true,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
  },
];

function mockBackend(overrides: Record<string, () => unknown> = {}) {
  mockCommands({
    is_logged_in: () => true,
    current_user: () => CURRENT_USER,
    get_project_by_code: () => PROJECT,
    list_project_sdtm_versions: () => ({ versions: [VERSION] }),
    list_project_sdtm_domains_by_version: () => ({ domains: DOMAINS }),
    list_missions_by_project: () => MISSIONS,
    list_users: () => USERS,
    // The SDTM model the project is aligned to — the add drawer offers
    // its domain codes.
    list_sdtm_versions: () => ({
      versions: [
        { id: 5, name: "SDTMIG v3.4", createdAt: "", updatedAt: "" },
      ],
    }),
    list_sdtm_domains_by_version: () => ({ domains: MODEL_DOMAINS }),
    ...overrides,
  });
}

/**
 * The domain-code cell of every rendered row, in document order.
 *
 * `hidden` includes rows that are `aria-hidden` — a MUI modal (the
 * filter drawer, or the select menu inside it) marks the page beneath
 * it `aria-hidden` while it is open, so the rows are only reachable
 * by role when the drawer is closed.
 */
function renderedDomainCodes(hidden = false): string[] {
  return screen
    .getAllByRole("row", { hidden })
    .slice(1) // drop the header row
    .map((row) => within(row).getAllByRole("cell", { hidden })[0]?.textContent ?? "")
    .filter((code) => code !== "");
}

beforeEach(() => {
  mockInvoke.mockReset();
});
afterEach(() => {
  cleanup();
  mockInvoke.mockReset();
});

describe("ProjectSdtmDomainListPage", () => {
  it("renders one row per domain of the selected version", async () => {
    mockBackend();
    renderPage(["/project/abc/sdtm?versionId=7"]);

    expect(await screen.findByText("Adverse Events")).toBeInTheDocument();
    expect(screen.getByText("Demographics")).toBeInTheDocument();
  });

  it("lists the domains in domain-code sequence, not creation order", async () => {
    mockBackend({
      list_project_sdtm_domains_by_version: () => ({
        // Deliberately out of code order.
        domains: [domain(12, "DM", "Demographics"), domain(11, "AE", "Adverse Events")],
      }),
    });
    renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");
    expect(renderedDomainCodes()).toEqual(["AE", "DM"]);
  });

  it("shows the description in the project's language", async () => {
    mockBackend({
      get_project_by_code: () => ({
        ...PROJECT,
        configurations: { language: "zh-CN", tags: [] },
      }),
      list_project_sdtm_domains_by_version: () => ({
        domains: [
          {
            ...domain(11, "AE", "不良事件", "zh-CN"),
            descriptions: [
              { lang: "en", details: { description: "Adverse Events", structure: "" } },
              { lang: "zh-CN", details: { description: "不良事件", structure: "" } },
            ],
          },
        ],
      }),
    });
    renderPage(["/project/abc/sdtm?versionId=7"]);

    expect(await screen.findByText("不良事件")).toBeInTheDocument();
    expect(screen.queryByText("Adverse Events")).not.toBeInTheDocument();
  });

  it("no longer shows the assignee column", async () => {
    mockBackend();
    renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");

    // The staffing lives on the mission assignment page now — the list
    // reads the missions for its filter, but shows no assignees.
    expect(
      screen.queryByRole("columnheader", { name: /assignee/i }),
    ).not.toBeInTheDocument();
    expect(screen.queryByText("Carol")).not.toBeInTheDocument();
  });

  it("no longer offers the control that opened the assign drawer", async () => {
    mockBackend();
    renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");

    expect(
      screen.queryByRole("button", { name: /assign domain/i }),
    ).not.toBeInTheDocument();
  });

  it("shows the pending status chip on every row", async () => {
    mockBackend();
    renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");
    expect(screen.getAllByText("Pending").length).toBeGreaterThan(0);
  });

  it("keeps only the domains whose mission has the filtered assignee", async () => {
    mockBackend({
      // Dave is a project worker, so he is a candidate assignee.
      get_project_by_code: () => ({
        ...PROJECT,
        members: {
          leaders: [{ code: "u", name: "U" }],
          workers: [{ code: "dave", name: "Dave" }],
        },
      }),
      list_missions_by_project: () => [
        ...MISSIONS,
        {
          ...MISSIONS[0],
          id: 2,
          missionCode: "DM",
          assignees: [
            {
              id: 100,
              userCode: "dave",
              role: "qc",
              createdAt: "2026-01-01T00:00:00Z",
              updatedAt: "2026-01-01T00:00:00Z",
            },
          ],
        },
      ],
    });
    renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(screen.getByRole("button", { name: /filter domains/i }));
    const assigneeSelect = await screen.findByLabelText("Assignee");
    await userEvent.click(assigneeSelect);
    await userEvent.click(await screen.findByRole("option", { name: "Dave" }));

    // The filter applies live — the drawer's Apply button only closes
    // the drawer. The rows are read with `hidden` because the open
    // drawer marks the page beneath it `aria-hidden`.
    await waitFor(() => {
      expect(renderedDomainCodes(true)).toEqual(["DM"]);
    });
  });

  it("deletes a domain after the confirmation dialog is confirmed", async () => {
    mockBackend();
    renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");

    const row = screen.getByText("Adverse Events").closest("tr")!;
    await userEvent.click(within(row).getByRole("button", { name: /delete domain/i }));

    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: /^delete$/i }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("delete_project_sdtm_domain", {
        id: 11,
      });
    });
  });

  it("offers the SDTM model domain codes in the add drawer", async () => {
    mockBackend();
    renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");
    await userEvent.click(screen.getByRole("button", { name: /add domain/i }));

    const codeInput = (await screen.findByRole("combobox", {
      name: /domain code/i,
    })) as HTMLInputElement;
    fireEvent.change(codeInput, { target: { value: "A" } });
    fireEvent.keyDown(codeInput, { key: "ArrowDown" });

    expect(await screen.findByRole("option", { name: "AE" })).toBeInTheDocument();
  });

  it("applies the picked model domain's description to the add drawer", async () => {
    mockBackend();
    renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");
    await userEvent.click(screen.getByRole("button", { name: /add domain/i }));

    const codeInput = (await screen.findByRole("combobox", {
      name: /domain code/i,
    })) as HTMLInputElement;
    fireEvent.change(codeInput, { target: { value: "AE" } });
    fireEvent.keyDown(codeInput, { key: "ArrowDown" });
    fireEvent.click(await screen.findByRole("option", { name: "AE" }));

    await waitFor(() => {
      expect(
        (screen.getByLabelText(/^description$/i) as HTMLInputElement).value,
      ).toBe("Adverse Events");
    });
  });

  it("creates a domain from the add drawer", async () => {
    mockBackend();
    renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");

    await userEvent.click(screen.getByRole("button", { name: /add domain/i }));

    // The required code field renders its label as "Domain Code*" (the
    // asterisk lives inside the <label>), so match on a pattern.
    await userEvent.type(await screen.findByLabelText(/domain code/i), "VS");
    await userEvent.type(
      screen.getByLabelText(/^description$/i),
      "Vital Signs",
    );
    await userEvent.click(screen.getByRole("button", { name: /^create$/i }));

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("create_project_sdtm_domain", {
        input: {
          sdtmProjectVersionId: 7,
          domainCode: "VS",
          category: "Events",
          descriptions: [
            { lang: "en", details: { description: "Vital Signs", structure: "" } },
          ],
          keyVariables: [],
        },
      });
    });
  });
});

describe("the project SDTM domain list hands over to the mission assignment page", () => {
  /** Open the tools menu. */
  async function openTheToolsMenu() {
    await userEvent.click(
      screen.getByRole("button", { name: /open sdtm tools/i }),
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
    mockBackend();
    renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");

    await openTheToolsMenu();

    expect(
      await screen.findByRole("menuitem", { name: /mission assignment/i }),
    ).toBeInTheDocument();
  });

  it("makes the missions that are missing and then goes to the page", async () => {
    mockBackend({
      batch_create_missions: () => [],
    });

    const { router } = await renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");

    await openTheToolsMenu();
    await userEvent.click(await theMissionAssignmentEntry());

    // The missing missions are made in one batch first: a domain with no
    // mission is work that cannot be staffed. AE already has one.
    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("batch_create_missions", {
        projectCode: "abc",
        missionKind: "sdtm",
        missionCodes: ["DM"],
      });
    });

    // And the reader is taken to the page once they are made.
    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/project/abc/missions/sdtm");
    });
  });

  it("goes straight to the page when every domain already has its mission", async () => {
    mockBackend({
      list_missions_by_project: () => [
        ...MISSIONS,
        {
          ...MISSIONS[0],
          id: 2,
          missionCode: "DM",
          assignees: [],
        },
      ],
      batch_create_missions: () => [],
    });

    const { router } = await renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");

    await openTheToolsMenu();
    await userEvent.click(await theMissionAssignmentEntry());

    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/project/abc/missions/sdtm");
    });
    expect(
      mockInvoke.mock.calls.some(
        ([command]) => command === "batch_create_missions",
      ),
    ).toBe(false);
  });

  it("makes nothing for a member who does not lead the project", async () => {
    mockBackend({
      get_project_by_code: () => MEMBER_PROJECT,
      batch_create_missions: () => [],
    });

    const { router } = await renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");

    await openTheToolsMenu();
    await userEvent.click(await theMissionAssignmentEntry());

    await waitFor(() => {
      expect(router.state.location.pathname).toBe("/project/abc/missions/sdtm");
    });
    expect(
      mockInvoke.mock.calls.some(
        ([command]) => command === "batch_create_missions",
      ),
    ).toBe(false);
  });

  it("says the missions are being made while the batch runs", async () => {
    // The batch takes a moment, so the dialog is there to be seen.
    let release: () => void = () => {};
    const creating = new Promise<void>((resolve) => {
      release = resolve;
    });

    mockBackend({
      batch_create_missions: () => creating.then(() => []),
    });

    renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");

    await openTheToolsMenu();
    await userEvent.click(await theMissionAssignmentEntry());

    // The dialog says the missions are being made, and says so while the
    // batch runs.
    expect(
      await screen.findByText("Creating the missions"),
    ).toBeInTheDocument();
    expect(screen.getByText("Creating the missions…")).toBeInTheDocument();

    release();
  });

  it("keeps the dialog open and stays put when the batch fails", async () => {
    mockBackend({
      batch_create_missions: () => {
        throw httpError(
          500,
          "server_error",
          "the server could not create the missions",
        );
      },
    });

    const { router } = await renderPage(["/project/abc/sdtm?versionId=7"]);

    await screen.findByText("Adverse Events");

    await openTheToolsMenu();
    await userEvent.click(await theMissionAssignmentEntry());

    // The failure is there to be read, and the page has not changed.
    expect(
      await screen.findByText(/the server could not create the missions/i),
    ).toBeInTheDocument();
    expect(router.state.location.pathname).toBe("/project/abc/sdtm");
  });
});
