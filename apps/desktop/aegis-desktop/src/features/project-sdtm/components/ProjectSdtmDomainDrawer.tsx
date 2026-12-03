import { useEffect, useMemo, useState } from "react";
import {
  Alert,
  Autocomplete,
  Box,
  Button,
  Divider,
  Drawer,
  FormControl,
  InputLabel,
  MenuItem,
  Select,
  Stack,
  Tab,
  Tabs,
  TextField,
  Typography,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import { errorMessage } from "../../../shared/api/error";
import type {
  ApiError,
  CreateProjectSdtmDomainInput,
  DomainCategory,
  ProjectLanguage,
  ProjectSdtmDomainDescription,
  SdtmDomainView,
} from "../../../shared/api";

interface Props {
  open: boolean;
  versionId: number | null;
  /**
   * The project's preferred language — the tab that opens. `null` (or
   * an unrecognised code) opens English.
   */
  projectLanguage: string | null;
  /**
   * SDTM *model* domains offered as the source of the domain code.
   * Their `name` is the domain code (AE, DM, …); picking one applies
   * its category, description and structure to the form.
   */
  modelDomains: SdtmDomainView[];
  onClose: () => void;
  onCreate: (input: CreateProjectSdtmDomainInput) => void;
  mutationError: ApiError | null;
  mutationPending: boolean;
}

/** The languages the drawer can show, in tab order. */
const LANGUAGES: ProjectLanguage[] = ["en", "zh-CN"];

const LANGUAGE_LABELS = {
  en: "language.english",
  "zh-CN": "language.simplifiedChinese",
} as const;

const CATEGORIES: DomainCategory[] = [
  "Special Purpose",
  "Interventions",
  "Events",
  "Findings",
  "Trial Design",
  "Relationships",
  "Study Reference",
];

/** The description + structure being drafted for one language. */
interface LangDraft {
  description: string;
  structure: string;
}

const EMPTY_DRAFTS: Record<ProjectLanguage, LangDraft> = {
  en: { description: "", structure: "" },
  "zh-CN": { description: "", structure: "" },
};

/**
 * Map a language code from the SDTM model onto one of the drawer's
 * tabs.
 *
 * The model's language codes are free text (they are typed by hand in
 * the domain model feature), so only the two the drawer can show are
 * recognised. A bare `zh` is treated as Simplified Chinese; anything
 * else — `zh-Hant`, `fr`, … — has no tab.
 */
function toTabLanguage(code: string): ProjectLanguage | null {
  const c = code.trim().toLowerCase();
  if (c === "en") return "en";
  if (c === "zh" || c === "zh-cn" || c === "zh_cn") return "zh-CN";
  return null;
}

/**
 * Right-anchored drawer for adding a project SDTM domain.
 *
 * The domain code is an autocomplete over the SDTM *model* domains of
 * the version this project is aligned to. Picking one applies the
 * model's category, description and structure to the form, so a
 * project domain starts from the standard's definition.
 *
 * The description and structure are drafted **per language**, one tab
 * each: English and Simplified Chinese. The tab that opens is the
 * project's preferred language (English when the project does not
 * specify one). Each tab keeps its own text, and a language the model
 * does not carry is left for the user to write.
 *
 * Only the languages the user actually filled are saved — a language
 * with neither a description nor a structure produces no entry.
 *
 * `keyVariables` is always sent empty: the server rejects a non-empty
 * list on create with `key_variable_not_found`, because a brand-new
 * domain has no variables yet. Key variables are attached later with
 * `PUT /api/sdtm-project/domains/{id}`.
 */
export function ProjectSdtmDomainDrawer({
  open,
  versionId,
  projectLanguage,
  modelDomains,
  onClose,
  onCreate,
  mutationError,
  mutationPending,
}: Props) {
  const { t } = useI18n();
  const [code, setCode] = useState("");
  const [category, setCategory] = useState<DomainCategory>("Events");
  const [tab, setTab] = useState<ProjectLanguage>("en");
  const [drafts, setDrafts] = useState<Record<ProjectLanguage, LangDraft>>(
    EMPTY_DRAFTS,
  );

  // The model domain's `name` is the domain code.
  const domainOptions = useMemo(
    () => modelDomains.map((d) => d.name),
    [modelDomains],
  );

  useEffect(() => {
    if (!open) return;
    setCode("");
    setCategory("Events");
    setTab(projectLanguage === "zh-CN" ? "zh-CN" : "en");
    setDrafts(EMPTY_DRAFTS);
  }, [open, versionId, projectLanguage]);

  const draft = drafts[tab];

  const setDraft = (patch: Partial<LangDraft>) =>
    setDrafts((d) => ({ ...d, [tab]: { ...d[tab], ...patch } }));

  const submitDisabled = mutationPending || code.trim() === "";

  /**
   * Apply a picked model domain to the rest of the form.
   *
   * Only a *match* is applied: a code the user typed that the model
   * does not carry leaves the fields alone, so a hand-written
   * description is not thrown away by a typo.
   *
   * The model's description is copied into every language it carries
   * that the drawer can show — a pick fills the English tab *and* the
   * Simplified Chinese tab when the model has both. A language the
   * model does not carry keeps whatever the user wrote.
   */
  function applyModelDomain(next: string) {
    // `next` is already uppercased by the caller.
    const match = modelDomains.find((d) => d.name.toUpperCase() === next);
    if (!match) return;
    setCategory(match.category);
    setDrafts((d) => {
      const merged = { ...d };
      for (const entry of match.descriptions) {
        const lang = toTabLanguage(entry.lang);
        if (!lang) continue;
        merged[lang] = {
          description: entry.details.description,
          structure: entry.details.structure,
        };
      }
      return merged;
    });
  }

  function handleSubmit() {
    if (submitDisabled || versionId == null) return;
    const descriptions: ProjectSdtmDomainDescription[] = [];
    for (const lang of LANGUAGES) {
      const d = drafts[lang];
      const description = d.description.trim();
      const structure = d.structure.trim();
      if (description === "" && structure === "") continue;
      descriptions.push({
        lang,
        details: { description, structure },
      });
    }
    onCreate({
      sdtmProjectVersionId: versionId,
      domainCode: code.trim(),
      category,
      descriptions,
      keyVariables: [],
    });
  }

  return (
    <Drawer
      anchor="right"
      open={open}
      onClose={onClose}
      slotProps={{ paper: { sx: { width: 480 } } }}
    >
      <Box sx={{ p: 3, display: "flex", flexDirection: "column", gap: 2 }}>
        <Typography variant="h6">
          {t("projectSdtm.drawer.create.title")}
        </Typography>
        <Stack spacing={2}>
          <Autocomplete
            freeSolo
            options={domainOptions}
            // Case-insensitive startsWith — matches "auto upcase what
            // they enter, filter the domains with the current value".
            filterOptions={(opts, state) =>
              opts.filter((o) =>
                o.toUpperCase().startsWith(state.inputValue.toUpperCase()),
              )
            }
            inputValue={code}
            // Typing path: uppercase as the user types.
            onInputChange={(_e, value, reason) => {
              if (reason === "input") {
                setCode(value.toUpperCase());
              } else {
                setCode(value);
              }
            }}
            // Selection path: uppercase the picked code and apply the
            // model domain's category, description and structure.
            onChange={(_e, value) => {
              const next = (
                typeof value === "string" ? value : value ?? ""
              ).toUpperCase();
              setCode(next);
              applyModelDomain(next);
            }}
            renderInput={(params) => (
              <TextField
                {...params}
                size="small"
                label={t("projectSdtm.drawer.field.code")}
                required
                // MUI v9 hands the Autocomplete's ARIA attributes and
                // input handlers to the field through
                // `params.slotProps.htmlInput`. Passing our own
                // `slotProps` would *replace* that object and strip
                // the combobox wiring, so merge into it instead.
                slotProps={{
                  ...params.slotProps,
                  htmlInput: {
                    ...params.slotProps.htmlInput,
                    maxLength: 64,
                  },
                }}
              />
            )}
          />
          <FormControl size="small">
            <InputLabel id="project-sdtm-category-label">
              {t("projectSdtm.drawer.field.category")}
            </InputLabel>
            <Select
              labelId="project-sdtm-category-label"
              label={t("projectSdtm.drawer.field.category")}
              value={category}
              onChange={(e) => setCategory(e.target.value as DomainCategory)}
            >
              {CATEGORIES.map((c) => (
                <MenuItem key={c} value={c}>
                  {c}
                </MenuItem>
              ))}
            </Select>
          </FormControl>

          <Divider />

          <Tabs
            value={tab}
            onChange={(_e, next: ProjectLanguage) => setTab(next)}
            aria-label={t("projectSdtm.drawer.language.label")}
          >
            {LANGUAGES.map((lang) => (
              <Tab
                key={lang}
                value={lang}
                label={t(LANGUAGE_LABELS[lang])}
              />
            ))}
          </Tabs>

          <TextField
            size="small"
            label={t("projectSdtm.drawer.field.description")}
            value={draft.description}
            onChange={(e) => setDraft({ description: e.target.value })}
            multiline
            minRows={2}
          />
          <TextField
            size="small"
            label={t("projectSdtm.drawer.field.structure")}
            value={draft.structure}
            onChange={(e) => setDraft({ structure: e.target.value })}
            multiline
            minRows={2}
          />
        </Stack>
        {mutationError && (
          <Alert severity="error">{errorMessage(mutationError)}</Alert>
        )}
        <Box sx={{ display: "flex", gap: 1, justifyContent: "flex-end" }}>
          <Button onClick={onClose} disabled={mutationPending}>
            {t("common.cancel")}
          </Button>
          <Button
            variant="contained"
            onClick={handleSubmit}
            disabled={submitDisabled || versionId == null}
          >
            {t("projectSdtm.drawer.submit.create")}
          </Button>
        </Box>
      </Box>
    </Drawer>
  );
}
