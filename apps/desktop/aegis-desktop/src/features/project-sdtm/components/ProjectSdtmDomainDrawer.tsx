import { useEffect, useState } from "react";
import {
  Alert,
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
} from "../../../shared/api";

interface Props {
  open: boolean;
  versionId: number | null;
  language: string;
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
 * The description is written under the project's language — the same
 * language the list page reads the Description column from.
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

  useEffect(() => {
    if (!open) return;
    setCode("");
    setCategory("Events");
    setDescription("");
    setStructure("");
  }, [open, versionId]);

  const submitDisabled = mutationPending || code.trim() === "";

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
          <TextField
            size="small"
            label={t("projectSdtm.drawer.field.code")}
            value={code}
            onChange={(e) => setCode(e.target.value)}
            required
            slotProps={{ htmlInput: { maxLength: 64 } }}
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
