import { useEffect, useRef, useState } from "react";
import {
  Alert,
  Autocomplete,
  Box,
  Button,
  Drawer,
  Stack,
  TextField,
  Typography,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import { errorMessage } from "../../../shared/api/error";
import type {
  ApiError,
  LocalAgentTool,
  RegisteredToolView,
} from "../../../shared/api";

export interface RegisteredToolDrawerProps {
  open: boolean;
  mode: "create" | "edit";
  /** The registered tool being modified, or null when one is created. */
  row: RegisteredToolView | null;
  /** The tools this build of the desktop implements, offered as codes. */
  localTools: LocalAgentTool[];
  onClose: () => void;
  onCreate: (input: { code: string; description: string }) => void;
  onUpdate: (body: { description: string }) => void;
  mutationError: ApiError | null;
  mutationPending: boolean;
}

/**
 * The drawer that records a registered tool and the one that corrects
 * it.
 *
 * The client app is the desktop's, and the page owns it: the drawer
 * collects the code and the description and nothing else. A change
 * carries the description alone, so that a tool another client app
 * registered is not silently re-owned.
 *
 * The codes this build implements are offered as suggestions, and
 * picking one of them starts the description from that tool's own — so
 * that the register's copy and the code's copy begin alike. A
 * description the administrator has written is never overwritten.
 */
export function RegisteredToolDrawer({
  open,
  mode,
  row,
  localTools,
  onClose,
  onCreate,
  onUpdate,
  mutationError,
  mutationPending,
}: RegisteredToolDrawerProps) {
  const { t } = useI18n();
  const [code, setCode] = useState("");
  const [description, setDescription] = useState("");
  // The text the catalogue seeded, so that a description the
  // administrator has since written is not mistaken for it.
  const seeded = useRef<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setCode(row?.code ?? "");
    setDescription(row?.description ?? "");
    seeded.current = null;
  }, [open, mode, row]);

  function pickCode(next: string) {
    setCode(next);
    const known = localTools.find((tool) => tool.code === next);
    if (!known) return;
    if (description.trim() === "" || description === seeded.current) {
      setDescription(known.description);
      seeded.current = known.description;
    }
  }

  const codeMissing = code.trim().length === 0;
  const descriptionMissing = description.trim().length === 0;

  return (
    <Drawer anchor="right" open={open} onClose={onClose}>
      <Box sx={{ width: 420, p: 3 }}>
        <Typography variant="h6" sx={{ mb: 2 }}>
          {mode === "create"
            ? t("agent.registeredTool.create.title")
            : t("agent.registeredTool.edit.title")}
        </Typography>

        {mutationError ? (
          <Alert severity="error" sx={{ mb: 2 }}>
            {t("agent.registeredTool.saveFailed", {
              message: errorMessage(mutationError),
            })}
          </Alert>
        ) : null}

        <Stack spacing={2}>
          <Autocomplete
            freeSolo
            options={localTools.map((tool) => tool.code)}
            value={code}
            inputValue={code}
            onInputChange={(_event, value) => setCode(value)}
            onChange={(_event, value, reason) => {
              // A code picked from the offered list starts the
              // description from that tool's own. A code typed by hand
              // does not: the administrator is writing their own.
              if (reason === "selectOption") {
                pickCode(value ?? "");
                return;
              }
              setCode(value ?? "");
            }}
            disabled={mode === "edit"}
            renderInput={(params) => (
              <TextField
                {...params}
                label={t("agent.registeredTool.field.code")}
                required
                helperText={
                  mode === "edit"
                    ? t("agent.registeredTool.field.codeImmutable")
                    : t("agent.registeredTool.field.codeHint")
                }
              />
            )}
          />
          <TextField
            label={t("agent.registeredTool.field.description")}
            value={description}
            multiline
            onChange={(event) => {
              setDescription(event.target.value);
              seeded.current = null;
            }}
            required
            fullWidth
          />
          <Typography variant="body2" color="text.secondary">
            {t("agent.registeredTool.descriptionNote")}
          </Typography>
        </Stack>

        <Box sx={{ display: "flex", justifyContent: "flex-end", gap: 1, mt: 3 }}>
          <Button onClick={onClose} disabled={mutationPending}>
            {t("common.cancel")}
          </Button>
          <Button
            variant="contained"
            disabled={codeMissing || descriptionMissing || mutationPending}
            onClick={() => {
              if (mode === "create") {
                onCreate({
                  code: code.trim(),
                  description: description.trim(),
                });
              } else {
                onUpdate({ description: description.trim() });
              }
            }}
          >
            {t("common.save")}
          </Button>
        </Box>
      </Box>
    </Drawer>
  );
}
