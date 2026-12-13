import "@testing-library/jest-dom/vitest";
import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AegisI18nProvider } from "@aegis/ui/i18n";
import { AegisThemeProvider } from "@aegis/ui/theme";

vi.mock("@tauri-apps/api/core", () => ({
  // The real `Channel` asks the Tauri runtime to register a callback,
  // so the test stands one in: the chat subscribes to the turns that
  // are running.
  Channel: class {
    onmessage: (response: unknown) => void = () => undefined;
    constructor(onmessage?: (response: unknown) => void) {
      if (onmessage) {
        this.onmessage = onmessage;
      }
    }
    toJSON(): string {
      return "__CHANNEL__:1";
    }
  },
 invoke: vi.fn() }));

import { renderWithFullRouter } from "../../helpers/file-route-utils";
import { mockCommands, mockInvoke } from "../../helpers/tauri-mock";
import { TestQueryProvider } from "../../helpers/test-query-provider";

async function renderPage(initialEntries: string[]) {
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

const admin = {
  id: 1,
  code: "u",
  name: "U",
  role: "admin",
  active: true,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

const general = { ...admin, role: "general" };

const project = {
  id: 1,
  code: "STUDY-1",
  description: "",
  members: { leaders: [], workers: [] },
  unblindMembers: { leaders: [], workers: [] },
  tags: [],
  active: true,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

const version = {
  id: 7,
  projectCode: "STUDY-1",
  name: "Draft 1",
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

const form = {
  id: 11,
  versionId: 7,
  code: "AE",
  name: "Adverse Events",
  order: 0,
  notSubmitted: false,
  approved: false,
  reference: false,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

function mockBackend(overrides: Record<string, unknown> = {}) {
  mockCommands({
    is_logged_in: () => true,
    current_user: () => admin,
    list_projects: () => [project],
    list_crf_versions: () => ({ versions: [version] }),
    list_crf_forms_by_version: () => ({ forms: [form] }),
    set_crf_form_reference: () => ({ ...form, reference: true }),
    ...overrides,
  });
}

beforeEach(() => {
  mockInvoke.mockReset();
});
afterEach(() => {
  cleanup();
  mockInvoke.mockReset();
});

describe("AddCrfReferenceFormPage", () => {
  it("lists the project codes in the tree without fetching their versions", async () => {
    const versionReads: unknown[] = [];
    mockBackend({
      list_crf_versions: (args: unknown) => {
        versionReads.push(args);
        return { versions: [version] };
      },
    });

    await renderPage(["/references/crf/add"]);

    expect(await screen.findByText("STUDY-1")).toBeInTheDocument();
    // A project's versions are fetched when its node is expanded.
    expect(versionReads).toEqual([]);
  });

  it("fetches a project's versions when the project is expanded", async () => {
    mockBackend();

    await renderPage(["/references/crf/add"]);

    await userEvent.click(await screen.findByText("STUDY-1"));

    expect(await screen.findByText("Draft 1")).toBeInTheDocument();
  });

  it("asks for a version to be chosen before it lists any forms", async () => {
    mockBackend();

    await renderPage(["/references/crf/add"]);

    await userEvent.click(await screen.findByText("STUDY-1"));

    expect(
      await screen.findByText("Choose a CRF version to see its forms."),
    ).toBeInTheDocument();
    expect(screen.queryByText("Adverse Events")).not.toBeInTheDocument();
  });

  it("lists the version's forms when the version is selected", async () => {
    mockBackend();

    await renderPage(["/references/crf/add"]);

    await userEvent.click(await screen.findByText("STUDY-1"));
    await userEvent.click(await screen.findByText("Draft 1"));

    expect(await screen.findByText("Adverse Events")).toBeInTheDocument();
    expect(screen.getByText("AE")).toBeInTheDocument();
  });

  it("writes the new state when a form's switch is flipped", async () => {
    const writes: unknown[] = [];
    let current = { ...form };
    mockBackend({
      set_crf_form_reference: (args: unknown) => {
        writes.push(args);
        current = {
          ...form,
          reference: (args as { reference: boolean }).reference,
        };
        return current;
      },
      list_crf_forms_by_version: () => ({ forms: [current] }),
    });

    await renderPage(["/references/crf/add"]);

    await userEvent.click(await screen.findByText("STUDY-1"));
    await userEvent.click(await screen.findByText("Draft 1"));

    const toggle = await screen.findByRole("switch");
    expect(toggle).not.toBeChecked();
    await userEvent.click(toggle);

    await waitFor(() =>
      expect(writes).toEqual([{ id: 11, reference: true }]),
    );
    // The list reflects the state that was just written.
    await waitFor(() => expect(toggle).toBeChecked());
  });

  it("sends a general user back to the home page", async () => {
    mockBackend({ current_user: () => general });

    const { router } = await renderPage(["/references/crf/add"]);

    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/"),
    );
  });

  it("offers a back control that returns to the catalogue", async () => {
    mockBackend();

    const { router } = await renderPage(["/references/crf/add"]);

    await userEvent.click(
      await screen.findByLabelText("Back to the CRF reference forms"),
    );

    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/references/crf"),
    );
  });

  it("leaves the form list alone when a project's node is opened", async () => {
    mockBackend();

    await renderPage(["/references/crf/add"]);

    await userEvent.click(await screen.findByText("STUDY-1"));
    await userEvent.click(await screen.findByText("Draft 1"));
    expect(await screen.findByText("Adverse Events")).toBeInTheDocument();

    // Opening a project opens and closes its versions. The form list
    // belongs to the version that was chosen, so it does not change.
    await userEvent.click(await screen.findByText("STUDY-1"));

    expect(screen.getByText("Adverse Events")).toBeInTheDocument();
    expect(
      screen.queryByText("Choose a CRF version to see its forms."),
    ).not.toBeInTheDocument();
  });

  it("filters the version's forms by code or name", async () => {
    mockBackend({
      list_crf_forms_by_version: () => ({
        forms: [
          form,
          { ...form, id: 12, code: "VS", name: "Vital Signs" },
        ],
      }),
    });

    await renderPage(["/references/crf/add"]);

    await userEvent.click(await screen.findByText("STUDY-1"));
    await userEvent.click(await screen.findByText("Draft 1"));
    expect(await screen.findByText("Vital Signs")).toBeInTheDocument();

    await userEvent.type(
      await screen.findByPlaceholderText("Search by code or name"),
      "vital",
    );

    await waitFor(
      () =>
        expect(screen.queryByText("Adverse Events")).not.toBeInTheDocument(),
      // The filter runs after the search field's debounce settles.
      { timeout: 3000 },
    );
    expect(screen.getByText("Vital Signs")).toBeInTheDocument();
  });

  it("clears the keyword when the user picks another version", async () => {
    mockBackend();

    await renderPage(["/references/crf/add"]);

    await userEvent.click(await screen.findByText("STUDY-1"));
    await userEvent.click(await screen.findByText("Draft 1"));
    await userEvent.type(
      await screen.findByPlaceholderText("Search by code or name"),
      "AE",
    );
    expect(
      await screen.findByPlaceholderText("Search by code or name"),
    ).toHaveValue("AE");

    // Picking a version starts a new list, so the keyword starts clean.
    await userEvent.click(await screen.findByText("Draft 1"));

    await waitFor(() =>
      expect(
        screen.getByPlaceholderText("Search by code or name"),
      ).toHaveValue(""),
    );
  });

  it("restores the version and the keyword when the user comes back from the form", async () => {
    mockBackend();

    const { router } = await renderPage(["/references/crf/add"]);

    await userEvent.click(await screen.findByText("STUDY-1"));
    await userEvent.click(await screen.findByText("Draft 1"));
    await userEvent.type(
      await screen.findByPlaceholderText("Search by code or name"),
      "AE",
    );
    await waitFor(() =>
      expect(
        screen.getByPlaceholderText("Search by code or name"),
      ).toHaveValue("AE"),
    );

    await userEvent.click(await screen.findByLabelText("Open form detail"));
    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/references/crf/11"),
    );

    await userEvent.click(screen.getByLabelText("Back"));

    // The page comes back to the version that was chosen, with the
    // keyword still applied.
    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/references/crf/add"),
    );
    expect(await screen.findByText("Adverse Events")).toBeInTheDocument();
    expect(
      await screen.findByPlaceholderText("Search by code or name"),
    ).toHaveValue("AE");

    // The tree is back on the project that owns the version, and says
    // which version the list belongs to.
    const versionNode = await screen.findByText("Draft 1");
    expect(versionNode.closest("[role='treeitem']")).toHaveAttribute(
      "aria-selected",
      "true",
    );
  });
});
