import "@testing-library/jest-dom/vitest";
import { invoke } from "@tauri-apps/api/core";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AegisI18nProvider } from "@aegis/ui/i18n";
import { AegisThemeProvider } from "@aegis/ui/theme";

import type { SdtmDomainView } from "../../../shared/api";
import { ProjectSdtmDomainDrawer } from "../../../features/project-sdtm/components/ProjectSdtmDomainDrawer";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

/**
 * The SDTM *model* domains the drawer offers as the source of the
 * domain code. A model domain's `name` is its code.
 */
const modelDomains: SdtmDomainView[] = [
  {
    id: 100,
    versionId: 5,
    name: "AE",
    category: "Events",
    descriptions: [
      {
        lang: "en",
        details: {
          description: "Adverse Events",
          structure: "One record per subject per adverse event",
        },
      },
    ],
    createdAt: "",
    updatedAt: "",
  },
  {
    id: 101,
    versionId: 5,
    name: "VS",
    category: "Findings",
    descriptions: [
      {
        lang: "en",
        details: { description: "Vital Signs", structure: "One record per subject" },
      },
    ],
    createdAt: "",
    updatedAt: "",
  },
  {
    id: 102,
    versionId: 5,
    name: "DM",
    category: "Special Purpose",
    // No description in English — the model carries another language
    // only.
    descriptions: [
      {
        lang: "zh-CN",
        details: { description: "人口统计", structure: "每个受试者一条记录" },
      },
    ],
    createdAt: "",
    updatedAt: "",
  },
];

beforeEach(() => {
  (invoke as unknown as ReturnType<typeof vi.fn>).mockReset();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function renderDrawer(
  args: {
    language?: string;
    modelDomains?: SdtmDomainView[];
    onCreate?: (input: unknown) => void;
  } = {},
) {
  const onCreate = args.onCreate ?? vi.fn();
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  });
  return render(
    <QueryClientProvider client={client}>
      <AegisThemeProvider>
        <AegisI18nProvider>
          <ProjectSdtmDomainDrawer
            open
            versionId={7}
            language={args.language ?? "en"}
            modelDomains={args.modelDomains ?? modelDomains}
            onClose={vi.fn()}
            onCreate={onCreate}
            mutationError={null}
            mutationPending={false}
          />
        </AegisI18nProvider>
      </AegisThemeProvider>
    </QueryClientProvider>,
  );
}

/**
 * The code input.
 *
 * Addressed by role, not by label: once the autocomplete's popup is
 * open, the listbox is labelled by the same `<label>` (via
 * `aria-labelledby`), so `getByLabelText` would match both.
 */
function codeInput(): HTMLInputElement {
  return screen.getByRole("combobox", { name: /domain code/i }) as HTMLInputElement;
}

function descriptionInput(): HTMLInputElement {
  return screen.getByLabelText(/^description$/i) as HTMLInputElement;
}

function structureInput(): HTMLInputElement {
  return screen.getByLabelText(/^structure$/i) as HTMLInputElement;
}

/**
 * Type a code into the autocomplete and pick it from the dropdown.
 *
 * The ArrowDown key press is what opens MUI's popup — typing alone
 * does not. `fireEvent` (rather than `userEvent`) matches how the CRF
 * domain annotation dialog drives the same widget.
 */
function pickDomain(code: string) {
  const input = codeInput();
  fireEvent.change(input, { target: { value: code } });
  fireEvent.keyDown(input, { key: "ArrowDown" });
  fireEvent.click(screen.getByRole("option", { name: code }));
}

describe("ProjectSdtmDomainDrawer — the code autocomplete", () => {
  it("offers the SDTM model domain codes as options", () => {
    renderDrawer();

    const input = codeInput();
    fireEvent.change(input, { target: { value: "A" } });
    fireEvent.keyDown(input, { key: "ArrowDown" });

    expect(screen.getByRole("option", { name: "AE" })).toBeInTheDocument();
  });

  it("uppercases what the user types", () => {
    renderDrawer();

    fireEvent.change(codeInput(), { target: { value: "vs" } });

    expect(codeInput()).toHaveValue("VS");
  });

  it("applies the model domain's category, description and structure on pick", () => {
    renderDrawer();

    pickDomain("AE");

    expect(descriptionInput()).toHaveValue("Adverse Events");
    expect(structureInput()).toHaveValue(
      "One record per subject per adverse event",
    );
    expect(screen.getByRole("combobox", { name: /category/i })).toHaveTextContent(
      "Events",
    );
  });

  it("submits the prefilled description, structure and category", () => {
    const onCreate = vi.fn();
    renderDrawer({ onCreate });

    pickDomain("VS");
    fireEvent.click(screen.getByRole("button", { name: /^create$/i }));

    expect(onCreate).toHaveBeenCalledWith({
      sdtmProjectVersionId: 7,
      domainCode: "VS",
      category: "Findings",
      descriptions: [
        {
          lang: "en",
          details: {
            description: "Vital Signs",
            structure: "One record per subject",
          },
        },
      ],
      keyVariables: [],
    });
  });

  it("leaves the description and structure empty when the model has no description in the project's language", () => {
    renderDrawer({ language: "en" });

    pickDomain("DM");

    expect(descriptionInput()).toHaveValue("");
    expect(structureInput()).toHaveValue("");
    // The category still comes from the model domain.
    expect(screen.getByRole("combobox", { name: /category/i })).toHaveTextContent(
      "Special Purpose",
    );
  });

  it("applies the model's description when it is in the project's language", () => {
    renderDrawer({ language: "zh-CN" });

    pickDomain("DM");

    expect(descriptionInput()).toHaveValue("人口统计");
    expect(structureInput()).toHaveValue("每个受试者一条记录");
  });

  it("leaves the other fields alone for a code the model does not carry", () => {
    renderDrawer();

    // "ZZ" is not in the model, so no option is offered and nothing is
    // applied.
    const input = codeInput();
    fireEvent.change(input, { target: { value: "ZZ" } });
    fireEvent.keyDown(input, { key: "ArrowDown" });
    expect(screen.queryByRole("option", { name: "ZZ" })).not.toBeInTheDocument();

    expect(descriptionInput()).toHaveValue("");
    expect(structureInput()).toHaveValue("");
  });

  it("keeps a hand-written description when the code is not in the model", () => {
    renderDrawer();

    fireEvent.change(descriptionInput(), { target: { value: "custom" } });
    fireEvent.change(codeInput(), { target: { value: "ZZ" } });

    expect(descriptionInput()).toHaveValue("custom");
  });
});
