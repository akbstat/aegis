import { useEffect, useMemo, useState } from "react";
import {
  Alert,
  Box,
  Button,
  Checkbox,
  Chip,
  Paper,
  Tab,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  Tabs,
  TextField,
  Typography,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import { errorMessage } from "../../../shared/api/error";
import type {
  ApiError,
  CustomAgentView,
  RegisteredToolView,
} from "../../../shared/api";

/** What the form hands up when it is saved. */
export interface CustomAgentFormValues {
  code: string;
  description: string;
  preamble: string;
  tools: string[];
}

export interface CustomAgentFormProps {
  mode: "create" | "edit";
  /** The custom agent being modified, or null when one is being created. */
  row: CustomAgentView | null;
  /** Every registered tool — the whole register, of every client app. */
  registeredTools: RegisteredToolView[];
  /** The codes this build of the desktop implements. */
  implementedCodes: string[];
  onSubmit: (values: CustomAgentFormValues) => void;
  onCancel: () => void;
  mutationError: ApiError | null;
  mutationPending: boolean;
}

/** How tall the table of tools may grow before it scrolls. */
const TOOL_TABLE_MAX_HEIGHT = 320;

/**
 * The body of the custom agent's page: the general facts on one tab and
 * the preamble on the other.
 *
 * The tools the agent may call are chosen here. The table lists the
 * whole register, and a name the register does not hold is shown on its
 * own row and is chosen like any other — so that opening a custom agent
 * and saving it again does not quietly drop a name the server is content
 * to hold.
 */
export function CustomAgentForm({
  mode,
  row,
  registeredTools,
  implementedCodes,
  onSubmit,
  onCancel,
  mutationError,
  mutationPending,
}: CustomAgentFormProps) {
  const { t } = useI18n();
  const [tab, setTab] = useState(0);
  const [code, setCode] = useState("");
  const [description, setDescription] = useState("");
  const [preamble, setPreamble] = useState("");
  const [tools, setTools] = useState<string[]>([]);

  // The form opens on the custom agent it was opened for: the code is
  // shown but not changeable, and the tools it names are the ones that
  // start chosen.
  useEffect(() => {
    setTab(0);
    setCode(row?.code ?? "");
    setDescription(row?.description ?? "");
    setPreamble(row?.preamble ?? "");
    setTools(row?.tools ?? []);
  }, [mode, row]);

  const registeredCodes = useMemo(
    () => new Set(registeredTools.map((tool) => tool.code)),
    [registeredTools],
  );

  /** The chosen names the register holds no row for. */
  const unregistered = tools.filter((name) => !registeredCodes.has(name));

  function toggle(name: string, checked: boolean) {
    setTools((previous) =>
      checked
        ? previous.includes(name)
          ? previous
          : [...previous, name]
        : previous.filter((entry) => entry !== name),
    );
  }

  const codeMissing = code.trim().length === 0;
  const descriptionMissing = description.trim().length === 0;
  const preambleMissing = preamble.trim().length === 0;
  const invalid = codeMissing || descriptionMissing || preambleMissing;

  return (
    <Box sx={{ display: "flex", flexDirection: "column", gap: 2 }}>
      <Tabs value={tab} onChange={(_event, value: number) => setTab(value)}>
        <Tab label={t("agent.customAgent.tab.general")} />
        <Tab label={t("agent.customAgent.tab.preamble")} />
      </Tabs>

      {mutationError ? (
        <Alert severity="error">
          {t("agent.customAgent.saveFailed", {
            message: errorMessage(mutationError),
          })}
        </Alert>
      ) : null}

      {tab === 0 && (
        <Box sx={{ display: "flex", flexDirection: "column", gap: 2 }}>
          <TextField
            label={t("agent.customAgent.field.code")}
            value={code}
            onChange={(event) => setCode(event.target.value)}
            disabled={mode === "edit"}
            required
            fullWidth
            helperText={
              mode === "edit"
                ? t("agent.customAgent.field.codeImmutable")
                : undefined
            }
          />
          <TextField
            label={t("agent.customAgent.field.description")}
            value={description}
            onChange={(event) => setDescription(event.target.value)}
            required
            fullWidth
          />

          <Box>
            <Typography variant="subtitle2">
              {t("agent.customAgent.tools.title")}
            </Typography>
            <Typography variant="body2" color="text.secondary">
              {t("agent.customAgent.tools.hint")}
            </Typography>
            <TableContainer
              component={Paper}
              sx={{ mt: 1, maxHeight: TOOL_TABLE_MAX_HEIGHT }}
            >
              <Table size="small" stickyHeader>
                <TableHead>
                  <TableRow>
                    <TableCell>{t("agent.customAgent.tools.col.code")}</TableCell>
                    <TableCell>
                      {t("agent.customAgent.tools.col.description")}
                    </TableCell>
                    <TableCell />
                  </TableRow>
                </TableHead>
                <TableBody>
                  {registeredTools.map((tool) => (
                    <TableRow key={tool.code} hover>
                      <TableCell>
                        <Box sx={{ display: "flex", alignItems: "center", gap: 1 }}>
                          <span>{tool.code}</span>
                          {implementedCodes.includes(tool.code) && (
                            <Chip
                              size="small"
                              label={t("agent.tool.implemented")}
                            />
                          )}
                        </Box>
                      </TableCell>
                      <TableCell>{tool.description}</TableCell>
                      <TableCell>
                        <Checkbox
                          size="small"
                          checked={tools.includes(tool.code)}
                          onChange={(event) =>
                            toggle(tool.code, event.target.checked)
                          }
                          slotProps={{
                            input: {
                              "aria-label": t("agent.customAgent.tools.select", {
                                code: tool.code,
                              }),
                            },
                          }}
                        />
                      </TableCell>
                    </TableRow>
                  ))}
                  {unregistered.map((name) => (
                    <TableRow key={name} hover>
                      <TableCell>
                        {name}
                        <Typography
                          variant="caption"
                          color="text.secondary"
                          component="span"
                          sx={{ ml: 1 }}
                        >
                          {t("agent.customAgent.tools.notRegistered")}
                        </Typography>
                      </TableCell>
                      <TableCell />
                      <TableCell>
                        <Checkbox
                          size="small"
                          checked
                          onChange={(event) => toggle(name, event.target.checked)}
                          slotProps={{
                            input: {
                              "aria-label": t("agent.customAgent.tools.select", {
                                code: name,
                              }),
                            },
                          }}
                        />
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </TableContainer>
          </Box>
        </Box>
      )}

      {tab === 1 && (
        <TextField
          label={t("agent.customAgent.field.preamble")}
          value={preamble}
          onChange={(event) => setPreamble(event.target.value)}
          required
          multiline
          minRows={12}
          fullWidth
        />
      )}

      <Box sx={{ display: "flex", justifyContent: "flex-end", gap: 1 }}>
        <Button onClick={onCancel} disabled={mutationPending}>
          {t("common.cancel")}
        </Button>
        <Button
          variant="contained"
          disabled={invalid || mutationPending}
          onClick={() =>
            onSubmit({
              code: code.trim(),
              description: description.trim(),
              preamble,
              tools,
            })
          }
        >
          {t("common.save")}
        </Button>
      </Box>
    </Box>
  );
}
