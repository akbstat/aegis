import { useEffect, useState } from "react";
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
import type { LocalAgentTool, RegisteredToolView } from "../../../shared/api";

/** The client app the desktop records its tools under. */
export const DESKTOP_CLIENT = "aegis-desktop";

export interface RegisteredToolDrawerProps {
  open: boolean;
  mode: "create" | "edit";
  /** The registered tool being modified, or null when one is created. */
  row: RegisteredToolView | null;
  /** The tools this build of the desktop implements, offered as codes. */
  localTools: LocalAgentTool[];
  onClose: () => void;
  onCreate: (input: {
    code: string;
    description: string;
    client: string;
  }) => void;
  onUpdate: (body: { description: string }) => void;
  mutationError: unknown;
  mutationPending: boolean;
}

/**
 * The drawer that records a registered tool and the one that corrects
 * it.
 *
 * The client app is the desktop, and it is not shown: there is one
 * answer to the question today. A change carries the description and
 * nothing else, so that a tool another client app registered is not
 * silently re-owned.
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

  useEffect(() => {
    if (!open) return;
    setCode(row?.code ?? "");
    setDescription(row?.description ?? "");
  }, [open, mode, row]);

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
            onChange={(_event, value) => setCode(value ?? "")}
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
            onChange={(event) => setDescription(event.target.value)}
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
            disabled={
              codeMissing || descriptionMissing || mutationPending
            }
            onClick={() => {
              if (mode === "create") {
                onCreate({
                  code: code.trim(),
                  description: description.trim(),
                  client: DESKTOP_CLIENT,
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
