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

const referenceForm = {
  id: 11,
  versionId: 7,
  code: "AE",
  name: "Adverse Events",
  order: 0,
  notSubmitted: false,
  approved: false,
  reference: true,
  createdAt: "2026-01-01T00:00:00Z",
  updatedAt: "2026-01-01T00:00:00Z",
};

const detail = {
  form: referenceForm,
  formAnnotations: [
    {
      id: 100,
      domainAnnotationId: 50,
      content: "form-level note",
      assign: false,
      owner: { kind: "form" as const, id: 11 },
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    },
  ],
  items: [
    {
      item: {
        id: 21,
        formId: 11,
        code: "AETERM",
        name: "Term",
        kind: "text" as const,
        order: 0,
        notSubmitted: false,
        createdAt: "2026-01-01T00:00:00Z",
        updatedAt: "2026-01-01T00:00:00Z",
      },
      options: [],
      units: [],
      annotations: [],
    },
  ],
  domainAnnotations: [
    {
      id: 50,
      formId: 11,
      name: "Domain note",
      description: "A category",
      createdAt: "2026-01-01T00:00:00Z",
      updatedAt: "2026-01-01T00:00:00Z",
    },
  ],
};

function mockBackend(overrides: Record<string, unknown> = {}) {
  mockCommands({
    is_logged_in: () => true,
    current_user: () => admin,
    get_crf_form_by_id: () => referenceForm,
    get_crf_form_details: () => detail,
    list_crf_reference_forms: () => ({ forms: [referenceForm] }),
    list_crf_forms_by_version: () => ({ forms: [referenceForm] }),
    list_projects: () => [project],
    list_crf_versions: () => ({ versions: [version] }),
    set_crf_form_reference: () => referenceForm,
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

describe("CrfReferenceFormDetailPage", () => {
  it("renders the form without its project and version", async () => {
    mockBackend();

    await renderPage(["/references/crf/11"]);

    expect(await screen.findByText("Adverse Events")).toBeInTheDocument();
    expect(screen.getByText("AE")).toBeInTheDocument();
    // The project and the version are the catalogue's columns, not
    // the form's own.
    expect(screen.queryByText("STUDY-1")).not.toBeInTheDocument();
    expect(screen.queryByText("Draft 1")).not.toBeInTheDocument();
  });

  it("renders the form's items and its domain annotations", async () => {
    mockBackend();

    await renderPage(["/references/crf/11"]);

    expect(await screen.findByText("Term")).toBeInTheDocument();
    expect(screen.getByText("AETERM")).toBeInTheDocument();
    expect(screen.getByText("Domain note (A category)")).toBeInTheDocument();
    expect(screen.getByText("form-level note")).toBeInTheDocument();
  });

  it("carries none of the editing affordances the project's form view carries", async () => {
    mockBackend();

    await renderPage(["/references/crf/11"]);

    await screen.findByText("Adverse Events");

    // No approval status — the view shows the material, not its
    // workflow state.
    expect(
      screen.queryByTestId("crf-approval-toggle"),
    ).not.toBeInTheDocument();
    // No CRF tools menu — the view is not a doorway into the
    // project's workspace.
    expect(screen.queryByLabelText("Open CRF tools")).not.toBeInTheDocument();
    // No new-annotation menu on the form name.
    expect(
      screen.getByRole("heading", { name: "Adverse Events" }),
    ).not.toHaveAttribute("aria-haspopup", "menu");
    // No not-submitted tag: this form is not marked not submitted.
    expect(
      screen.queryByTestId("not-submitted-chip"),
    ).not.toBeInTheDocument();
  });

  it("shows the form's not-submitted tag, with no way to clear it", async () => {
    mockBackend({
      get_crf_form_details: () => ({
        ...detail,
        form: { ...referenceForm, notSubmitted: true },
      }),
    });

    await renderPage(["/references/crf/11"]);

    const chip = await screen.findByTestId("not-submitted-chip");
    expect(chip).toHaveTextContent("[NOT SUBMITTED]");
    // The reference view is read-only: the tag carries no delete
    // affordance, because there is nowhere here to clear the flag.
    // MUI drops the delete icon — and the chip's button root — when
    // `onDelete` is unset.
    expect(chip.querySelector(".MuiChip-deleteIcon")).toBeNull();
    expect(chip.tagName).toBe("DIV");
  });

  it("opens the reference form from the catalogue", async () => {
    mockBackend();

    const { router } = await renderPage(["/references/crf"]);

    await userEvent.click(
      await screen.findByLabelText("Open form detail"),
    );

    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/references/crf/11"),
    );
  });

  it("returns to the catalogue when the user came from there", async () => {
    mockBackend();

    const { router } = await renderPage(["/references/crf"]);

    await userEvent.click(await screen.findByLabelText("Open form detail"));
    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/references/crf/11"),
    );

    await userEvent.click(screen.getByLabelText("Back"));
    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/references/crf"),
    );
  });

  it("returns to the marking page when the user came from there", async () => {
    mockBackend();

    const { router } = await renderPage(["/references/crf/add"]);

    await userEvent.click(await screen.findByText("STUDY-1"));
    await userEvent.click(await screen.findByText("Draft 1"));
    await userEvent.click(await screen.findByLabelText("Open form detail"));
    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/references/crf/11"),
    );

    await userEvent.click(screen.getByLabelText("Back"));
    await waitFor(() =>
      expect(router.state.location.pathname).toBe("/references/crf/add"),
    );
  });
});
