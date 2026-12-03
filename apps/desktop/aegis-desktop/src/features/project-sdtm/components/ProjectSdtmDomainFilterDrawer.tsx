import {
  Box,
  Button,
  Chip,
  Drawer,
  FormControl,
  InputLabel,
  MenuItem,
  Select,
  Typography,
} from "@aegis/ui/mui";
import { useI18n } from "@aegis/ui/i18n";

import type { UserSummary } from "../../../shared/api";

export type ProjectSdtmStatusFilter = "pending";

interface Props {
  open: boolean;
  members: UserSummary[];
  assigneeSelected: string[];
  onAssigneeSelectedChange: (value: string[]) => void;
  statusSelected: ProjectSdtmStatusFilter[];
  onStatusSelectedChange: (value: ProjectSdtmStatusFilter[]) => void;
  onClear: () => void;
  onApply: () => void;
}

/**
 * Right-anchored filter drawer for the SDTM domain list.
 *
 * The assignee filter keeps only the domains whose mission has one of
 * the picked users.
 *
 * The status filter is a placeholder: the server does not model a
 * status for a project SDTM domain yet, so every row is pending and
 * the selection currently has no effect. It is kept in the drawer so
 * the real status slots in without a redesign — the same shape the
 * CRF filter drawer already uses for its not-yet-live status filter.
 */
export function ProjectSdtmDomainFilterDrawer({
  open,
  members,
  assigneeSelected,
  onAssigneeSelectedChange,
  statusSelected,
  onStatusSelectedChange,
  onClear,
  onApply,
}: Props) {
  const { t } = useI18n();
  return (
    <Drawer
      anchor="right"
      open={open}
      onClose={onApply}
      slotProps={{ paper: { sx: { width: 480 } } }}
    >
      <Box sx={{ p: 3, display: "flex", flexDirection: "column", gap: 2 }}>
        <Typography variant="h6">{t("projectSdtm.filter.title")}</Typography>
        <FormControl size="small">
          <InputLabel id="project-sdtm-filter-assignee-label">
            {t("projectSdtm.filter.assignee")}
          </InputLabel>
          <Select
            labelId="project-sdtm-filter-assignee-label"
            label={t("projectSdtm.filter.assignee")}
            multiple
            value={assigneeSelected}
            onChange={(e) => {
              const v = e.target.value;
              onAssigneeSelectedChange(Array.isArray(v) ? (v as string[]) : []);
            }}
            renderValue={(selected) => (
              <Box sx={{ display: "flex", flexWrap: "wrap", gap: 0.5 }}>
                {selected.map((code) => (
                  <Chip
                    key={code}
                    label={
                      members.find((m) => m.code === code)?.name ?? code
                    }
                    size="small"
                  />
                ))}
              </Box>
            )}
          >
            {members.map((m) => (
              <MenuItem key={m.code} value={m.code}>
                {m.name}
              </MenuItem>
            ))}
          </Select>
        </FormControl>
        <FormControl size="small">
          <InputLabel id="project-sdtm-filter-status-label">
            {t("projectSdtm.filter.status")}
          </InputLabel>
          <Select
            labelId="project-sdtm-filter-status-label"
            label={t("projectSdtm.filter.status")}
            multiple
            value={statusSelected}
            onChange={(e) => {
              const v = e.target.value;
              onStatusSelectedChange(
                Array.isArray(v) ? (v as ProjectSdtmStatusFilter[]) : [],
              );
            }}
            renderValue={(selected) => (
              <Box sx={{ display: "flex", flexWrap: "wrap", gap: 0.5 }}>
                {selected.map((s) => (
                  <Chip
                    key={s}
                    label={t("projectSdtm.filter.status.pending")}
                    size="small"
                  />
                ))}
              </Box>
            )}
          >
            <MenuItem value="pending">
              {t("projectSdtm.filter.status.pending")}
            </MenuItem>
          </Select>
        </FormControl>
        <Box sx={{ display: "flex", gap: 1, justifyContent: "flex-end" }}>
          <Button onClick={onClear}>{t("common.clear")}</Button>
          <Button variant="contained" onClick={onApply}>
            {t("common.apply")}
          </Button>
        </Box>
      </Box>
    </Drawer>
  );
}
