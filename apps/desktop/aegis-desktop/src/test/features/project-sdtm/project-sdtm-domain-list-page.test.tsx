import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { userEvent } from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AegisI18nProvider } from "@aegis/ui/i18n";
import { AegisThemeProvider } from "@aegis/ui/theme";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { renderWithFullRouter } from "../../helpers/file-route-utils";
import { mockCommands, mockInvoke } from "../../helpers/tauri-mock";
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

    expect(
      await screen.findByRole("heading", { name: /project sdtm/i }),
    ).toBeInTheDocument();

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

  it("renders the assignee's display name on the chip", async () => {
    mockBackend();
    renderPage(["/project/abc/sdtm?versionId=7"]);

    const row = (await screen.findByText("Adverse Events")).closest("tr")!;
    expect(within(row).getByText("Carol")).toBeInTheDocument();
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
