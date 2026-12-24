import { useEffect, useMemo, useState } from "react";
import {
  Alert,
  Autocomplete,
  Box,
  Button,
  Chip,
  Drawer,
  IconButton,
  MenuItem,
  Stack,
  TextField,
  Typography,
} from "@aegis/ui/mui";
import { Close as CloseIcon, Delete as DeleteIcon } from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";

import type {
  ApiError,
  MissionKind,
  MissionRole,
  MissionViewResponse,
  UserSummary,
} from "../../../shared/api";
import { errorMessage } from "../../../shared/api/error";
import { useProject } from "../../project-list";
import { useUserNameMap } from "../../user";

import { useAddAssignee, useCreateMission, useRemoveAssignee } from "../data/missions";

interface MissionAssignDrawerProps {
  open: boolean;
  projectCode: string;
  /** The kind of mission the drawer is about. */
  kind: MissionKind;
  /** The code of the mission being staffed; `null` closes the drawer. */
  missionCode: string | null;
  /** The project's missions, so that the drawer finds the one it is about. */
  missions: MissionViewResponse[];
  onClose: () => void;
}

const ROLES: MissionRole[] = ["dev", "qc"];

/**
 * The drawer that staffs one mission.
 *
 * It is one drawer for every kind of mission: a mission is named by its
 * project, its kind and its code, and that is all the drawer needs to
 * know which mission it is about.
 *
 * The workflow:
 *   1. The mission whose code matches is picked out of the project's
 *      missions — or none is, when the work has no mission yet.
 *   2. Adding a person puts them on the mission; when there is no
 *      mission yet, the mission is made with that person as its first
 *      assignee.
 *   3. Removing a person takes them off the mission.
 *
 * The people who may be added are the people on the project, less the
 * ones already on the mission.
 */
export function MissionAssignDrawer({
  open,
  projectCode,
  kind,
  missionCode,
  missions,
  onClose,
}: MissionAssignDrawerProps) {
  const { t } = useI18n();

  // The project itself — its members are the people who may be added.
  // The query runs while the drawer is open, so that a change to the
  // project's members is picked up.
  const projectQuery = useProject(projectCode, { enabled: open });
  const addAssignee = useAddAssignee(projectCode, kind);
  const removeAssignee = useRemoveAssignee(projectCode, kind);
  const createMission = useCreateMission(projectCode, kind);
  const resolveName = useUserNameMap();

  const [userCode, setUserCode] = useState<string | null>(null);
  const [role, setRole] = useState<MissionRole>("dev");
  const [submitting, setSubmitting] = useState(false);

  const matched = useMemo<MissionViewResponse | undefined>(
    () =>
      missionCode === null
        ? undefined
        : missions.find((mission) => mission.missionCode === missionCode),
    [missions, missionCode],
  );

  // Project membership: dedupe across leaders/workers/unblind*.
  const members = useMemo<UserSummary[]>(() => {
    const project = projectQuery.data;
    if (!project) return [];
    const seen = new Map<string, UserSummary>();
    const collect = (list: UserSummary[] | undefined) => {
      for (const user of list ?? []) {
        if (!seen.has(user.code)) seen.set(user.code, user);
      }
    };
    collect(project.members?.leaders);
    collect(project.members?.workers);
    collect(project.unblindMembers?.leaders);
    collect(project.unblindMembers?.workers);
    return Array.from(seen.values());
  }, [projectQuery.data]);

  // The people who are not on the mission yet.
  const availableMembers = useMemo<UserSummary[]>(() => {
    if (!matched) return members;
    const taken = new Set(matched.assignees.map((a) => a.userCode));
    return members.filter((member) => !taken.has(member.code));
  }, [members, matched]);

  // Reset local form state when the drawer re-opens on another mission.
  useEffect(() => {
    if (!open) return;
    setUserCode(null);
    setRole("dev");
    setSubmitting(false);
  }, [open, missionCode]);

  const mutationError: ApiError | null =
    addAssignee.error ?? removeAssignee.error ?? createMission.error ?? null;

  const handleAdd = async () => {
    if (missionCode === null || !userCode) return;
    setSubmitting(true);
    try {
      if (matched) {
        await addAssignee.mutateAsync({
          missionId: matched.id,
          body: { userCode, role },
        });
      } else {
        await createMission.mutateAsync({
          projectCode,
          missionKind: kind,
          missionCode,
          assignees: [{ userCode, role }],
        });
      }
      setUserCode(null);
    } catch {
      // surfaced via mutationError
    } finally {
      setSubmitting(false);
    }
  };

  const handleRemove = (assigneeId: number) => {
    if (!matched) return;
    void removeAssignee.mutate({ missionId: matched.id, assigneeId });
  };

  return (
    <Drawer
      anchor="right"
      open={open}
      onClose={onClose}
      slotProps={{ paper: { sx: { width: 480 } } }}
    >
      <Box sx={{ p: 3, display: "flex", flexDirection: "column", gap: 2 }}>
        <Box
          sx={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
          }}
        >
          <Typography variant="h6">
            {t("missionAssignment.assign.title")}
          </Typography>
          <IconButton
            size="small"
            aria-label={t("common.close")}
            onClick={onClose}
          >
            <CloseIcon />
          </IconButton>
        </Box>
        {missionCode !== null && (
          <Typography variant="subtitle2" color="text.secondary">
            {t("missionAssignment.assign.heading", { code: missionCode })}
          </Typography>
        )}

        {mutationError && (
          <Alert severity="error">{errorMessage(mutationError)}</Alert>
        )}

        <Box>
          {matched && matched.assignees.length > 0 ? (
            <Stack spacing={1}>
              {matched.assignees.map((assignee) => (
                <Box
                  key={assignee.id}
                  sx={{ display: "flex", alignItems: "center", gap: 1 }}
                >
                  <Typography sx={{ flexGrow: 1 }}>
                    {resolveName(assignee.userCode)}
                  </Typography>
                  <Chip
                    size="small"
                    label={
                      assignee.role === "qc"
                        ? t("missionAssignment.assign.roleQc")
                        : t("missionAssignment.assign.roleDev")
                    }
                    variant="outlined"
                    color="primary"
                    sx={
                      assignee.role === "qc"
                        ? { borderStyle: "dashed" }
                        : undefined
                    }
                  />
                  <IconButton
                    size="small"
                    color="error"
                    aria-label={t("missionAssignment.assign.remove")}
                    onClick={() => handleRemove(assignee.id)}
                  >
                    <DeleteIcon fontSize="small" />
                  </IconButton>
                </Box>
              ))}
            </Stack>
          ) : (
            <Typography color="text.secondary" variant="body2">
              {t("missionAssignment.assign.empty")}
            </Typography>
          )}
        </Box>

        <Box sx={{ display: "flex", gap: 1, alignItems: "flex-start" }}>
          <Autocomplete
            sx={{ flex: 1 }}
            options={availableMembers}
            getOptionLabel={(option) => option.name}
            value={
              availableMembers.find((member) => member.code === userCode) ?? null
            }
            onChange={(_event, value) => setUserCode(value?.code ?? null)}
            isOptionEqualToValue={(option, value) => option.code === value.code}
            renderInput={(params) => (
              <TextField
                {...params}
                label={t("missionAssignment.assign.field.user")}
                size="small"
              />
            )}
          />
          <TextField
            select
            size="small"
            label={t("missionAssignment.assign.field.role")}
            value={role}
            onChange={(event) =>
              setRole(event.target.value as MissionRole)
            }
            sx={{ width: 110 }}
          >
            {ROLES.map((role) => (
              <MenuItem key={role} value={role}>
                {role === "qc"
                  ? t("missionAssignment.assign.roleQc")
                  : t("missionAssignment.assign.roleDev")}
              </MenuItem>
            ))}
          </TextField>
        </Box>

        <Box sx={{ display: "flex", justifyContent: "flex-end", gap: 1 }}>
          <Button onClick={onClose}>{t("common.close")}</Button>
          <Button
            variant="contained"
            disabled={!userCode || submitting}
            onClick={() => void handleAdd()}
          >
            {t("missionAssignment.assign.submit")}
          </Button>
        </Box>
      </Box>
    </Drawer>
  );
}
