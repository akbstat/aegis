import { useEffect, useMemo, useState } from "react";
import {
  Alert,
  Autocomplete,
  Box,
  Button,
  Drawer,
  FormControl,
  InputLabel,
  MenuItem,
  Select,
  Stack,
  TextField,
  Typography,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import { errorMessage } from "../../../shared/api/error";
import type {
  ApiError,
  CreateProjectSdtmDomainInput,
  DomainCategory,
  SdtmDomainView,
} from "../../../shared/api";

interface Props {
  open: boolean;
  versionId: number | null;
  /** The project's language — the language the description is written in. */
  language: string;
  /**
   * SDTM *model* domains offered as the source of the domain code.
   * Their `name` is the domain code (AE, DM, …); picking one applies
   * its category, description and structure to the fields below.
   */
  modelDomains: SdtmDomainView[];
  onClose: () => void;
  onCreate: (input: CreateProjectSdtmDomainInput) => void;
  mutationError: ApiError | null;
  mutationPending: boolean;
}

const CATEGORIES: DomainCategory[] = [
  "Special Purpose",
  "Interventions",
  "Events",
  "Findings",
  "Trial Design",
  "Relationships",
  "Study Reference",
];

/**
 * Right-anchored drawer for adding a project SDTM domain.
 *
 * The domain code is an autocomplete over the SDTM *model* domains of
 * the version this project is aligned to. Picking one applies the
 * model's category, description and structure to the fields below, so
 * a project domain starts from the standard's definition.
 *
 * The description is written under the project's language — the same
 * language the list page reads the Description column from. The
 * model's description is only applied when the model carries one in
 * that language; the SDTM-IG is usually published in English only, so
 * for a project in another language the fields stay empty and the
 * user writes the project's own text.
 *
 * `keyVariables` is always sent empty: the server rejects a non-empty
 * list on create with `key_variable_not_found`, because a brand-new
 * domain has no variables yet. Key variables are attached later with
 * `PUT /api/sdtm-project/domains/{id}`.
 */
export function ProjectSdtmDomainDrawer({
  open,
  versionId,
  language,
  modelDomains,
  onClose,
  onCreate,
  mutationError,
  mutationPending,
}: Props) {
  const { t } = useI18n();
  const [code, setCode] = useState("");
  const [category, setCategory] = useState<DomainCategory>("Events");
  const [description, setDescription] = useState("");
  const [structure, setStructure] = useState("");

  // The model domain's `name` is the domain code.
  const domainOptions = useMemo(
    () => modelDomains.map((d) => d.name),
    [modelDomains],
  );

  useEffect(() => {
    if (!open) return;
    setCode("");
    setCategory("Events");
    setDescription("");
    setStructure("");
  }, [open, versionId]);

  const submitDisabled = mutationPending || code.trim() === "";

  /**
   * Apply a picked model domain to the rest of the form.
   *
   * Only a *match* is applied: a code the user typed that the model
   * does not carry leaves the fields alone, so a hand-written
   * description is not thrown away by a typo.
   */
  function applyModelDomain(next: string) {
    // `next` is already uppercased by the caller.
    const match = modelDomains.find((d) => d.name.toUpperCase() === next);
    if (!match) return;
    setCategory(match.category);
    const entry = match.descriptions.find((d) => d.lang === language);
    setDescription(entry?.details.description ?? "");
    setStructure(entry?.details.structure ?? "");
  }

  function handleSubmit() {
    if (submitDisabled || versionId == null) return;
    const trimmedDescription = description.trim();
    const trimmedStructure = structure.trim();
    onCreate({
      sdtmProjectVersionId: versionId,
      domainCode: code.trim(),
      category,
      descriptions:
        trimmedDescription === "" && trimmedStructure === ""
          ? []
          : [
              {
                lang: language,
                details: {
                  description: trimmedDescription,
                  structure: trimmedStructure,
                },
              },
            ],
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
          <TextField
            size="small"
            label={t("projectSdtm.drawer.field.description")}
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            multiline
            minRows={2}
          />
          <TextField
            size="small"
            label={t("projectSdtm.drawer.field.structure")}
            value={structure}
            onChange={(e) => setStructure(e.target.value)}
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
