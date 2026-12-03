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
      {
        lang: "zh-CN",
        details: {
          description: "不良事件",
          structure: "每个受试者每条不良事件一条记录",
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
    projectLanguage?: string | null;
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
            projectLanguage={
              args.projectLanguage === undefined ? "en" : args.projectLanguage
            }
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

/** Switch to a language tab. */
function selectTab(name: string) {
  fireEvent.click(screen.getByRole("tab", { name }));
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

  it("applies the model domain's category on pick", () => {
    renderDrawer();

    pickDomain("AE");

    expect(screen.getByRole("combobox", { name: /category/i })).toHaveTextContent(
      "Events",
    );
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

describe("ProjectSdtmDomainDrawer — the language tabs", () => {
  it("offers an English and a Simplified Chinese tab", () => {
    renderDrawer();

    expect(screen.getByRole("tab", { name: "English" })).toBeInTheDocument();
    expect(
      screen.getByRole("tab", { name: "Simplified Chinese" }),
    ).toBeInTheDocument();
  });

  it("opens on the project's preferred language", () => {
    renderDrawer({ projectLanguage: "zh-CN" });

    expect(screen.getByRole("tab", { name: "Simplified Chinese" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
  });

  it("opens on English when the project does not specify a language", () => {
    renderDrawer({ projectLanguage: null });

    expect(screen.getByRole("tab", { name: "English" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
  });

  it("keeps each language's own text when the tab changes", () => {
    renderDrawer();

    fireEvent.change(descriptionInput(), { target: { value: "english text" } });
    selectTab("Simplified Chinese");
    fireEvent.change(descriptionInput(), { target: { value: "chinese text" } });

    expect(descriptionInput()).toHaveValue("chinese text");

    selectTab("English");
    expect(descriptionInput()).toHaveValue("english text");
  });
});

describe("ProjectSdtmDomainDrawer — the model domain prefill", () => {
  it("fills the description and structure of the language being shown", () => {
    renderDrawer();

    pickDomain("AE");

    expect(descriptionInput()).toHaveValue("Adverse Events");
    expect(structureInput()).toHaveValue(
      "One record per subject per adverse event",
    );
  });

  it("fills every language the model carries, not just the open tab", () => {
    renderDrawer({ projectLanguage: "en" });

    pickDomain("AE");

    // The model carries a Simplified Chinese description too, so the
    // other tab is filled as well.
    selectTab("Simplified Chinese");
    expect(descriptionInput()).toHaveValue("不良事件");
    expect(structureInput()).toHaveValue("每个受试者每条不良事件一条记录");
  });

  it("leaves a language the model does not carry untouched", () => {
    renderDrawer({ projectLanguage: "en" });

    // The user writes their own Simplified Chinese text…
    selectTab("Simplified Chinese");
    fireEvent.change(descriptionInput(), { target: { value: "我的描述" } });
    selectTab("English");

    // …then picks a model domain that has no Simplified Chinese
    // description. The user's text survives.
    pickDomain("VS");

    selectTab("Simplified Chinese");
    expect(descriptionInput()).toHaveValue("我的描述");
    selectTab("English");
    expect(descriptionInput()).toHaveValue("Vital Signs");
  });

  it("leaves the description empty for a language the model lacks", () => {
    // "DM" carries only a Simplified Chinese description.
    renderDrawer({ projectLanguage: "en" });

    pickDomain("DM");

    expect(descriptionInput()).toHaveValue("");
    expect(structureInput()).toHaveValue("");
    selectTab("Simplified Chinese");
    expect(descriptionInput()).toHaveValue("人口统计");
  });
});

describe("ProjectSdtmDomainDrawer — the submitted payload", () => {
  it("sends one entry per language the user filled", () => {
    const onCreate = vi.fn();
    renderDrawer({ onCreate });

    pickDomain("AE");
    fireEvent.click(screen.getByRole("button", { name: /^create$/i }));

    expect(onCreate).toHaveBeenCalledWith({
      sdtmProjectVersionId: 7,
      domainCode: "AE",
      category: "Events",
      descriptions: [
        {
          lang: "en",
          details: {
            description: "Adverse Events",
            structure: "One record per subject per adverse event",
          },
        },
        {
          lang: "zh-CN",
          details: {
            description: "不良事件",
            structure: "每个受试者每条不良事件一条记录",
          },
        },
      ],
      keyVariables: [],
    });
  });

  it("sends no entry for a language the user did not fill", () => {
    const onCreate = vi.fn();
    renderDrawer({ onCreate });

    // "VS" carries only an English description.
    pickDomain("VS");
    fireEvent.click(screen.getByRole("button", { name: /^create$/i }));

    expect(onCreate).toHaveBeenCalledWith(
      expect.objectContaining({
        descriptions: [
          {
            lang: "en",
            details: {
              description: "Vital Signs",
              structure: "One record per subject",
            },
          },
        ],
      }),
    );
  });

  it("sends no description entry at all when nothing was written", () => {
    const onCreate = vi.fn();
    renderDrawer({ onCreate });

    fireEvent.change(codeInput(), { target: { value: "ZZ" } });
    fireEvent.click(screen.getByRole("button", { name: /^create$/i }));

    expect(onCreate).toHaveBeenCalledWith(
      expect.objectContaining({ descriptions: [] }),
    );
  });
});
