import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Alert,
  Box,
  CircularProgress,
  IconButton,
  Tooltip,
} from "@aegis/ui/mui";
import {
  NoteAdd as NoteAddIcon,
  SmartToy as SmartToyIcon,
} from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";
import {
  useNavigate,
  useParams,
  useSearch,
} from "@tanstack/react-router";

import {
  CreateAgentMissionsDialog,
  CrfFormDrawer,
  CrfFormFilterDrawer,
  type CrfStatusFilter,
  CrfFormTable,
  CrfToolsMenu,
  CrfVersionDropdown,
  DeleteCrfFormDialog,
} from "../components";
import {
  useCreateCrfForm,
  useCrfFormCodesByProject,
  useDeleteCrfForm,
  useListCrfForms,
  useListCrfVersions,
  useUpdateCrfForm,
} from "../data/list";
import {
  CreateMissionsDialog,
  useBatchCreateMissions,
  useIsProjectLeader,
  useListMissionsByProject,
} from "../../mission";
import {
  useBatchCreateAgentMissions,
  useProjectAgentMissions,
} from "../../agent-mission";
import { useCurrentUser } from "../../auth";
import type { CrfForm } from "../../../shared/api";
import { errorMessage } from "../../../shared/api/error";
import { useDebouncedValue } from "../../../shared/hooks/useDebouncedValue";

type DrawerState =
  | { mode: "create" }
  | { mode: "edit"; row: CrfForm }
  | null;

/**
 * Splice a new visible-row order into the full row order, preserving the
 * position of rows that aren't in the visible set. Used by `handleReorder`
 * so that dropping a row on a filtered list only repositions the rows the
 * user can see.
 *
 * Defensive guards:
 *   - if `newVisibleIds` runs short of `visibleRows`, the missing slots fall
 *     back to the original row id at that position.
 *   - if `newVisibleIds` is longer than `visibleRows`, only the first
 *     `visibleRows.length` entries are consumed.
 */
export function computeNewFullOrder(
  allRows: CrfForm[],
  newVisibleIds: number[],
  visibleRows: CrfForm[],
): number[] {
  const visibleIds = new Set(visibleRows.map((r) => r.id));
  const out: number[] = [];
  let cursor = 0;
  for (const row of allRows) {
    if (visibleIds.has(row.id)) {
      const id =
        cursor < newVisibleIds.length
          ? newVisibleIds[cursor++]
          : row.id;
      out.push(id);
    } else {
      out.push(row.id);
    }
  }
  return out;
}

/**
 * Whether a CRF form passes the status filter.
 *
 * An empty selection is no constraint — every form passes. A selection
 * holds one or both of the two states a form can be in, and a form
 * passes when the selection holds its own state: an approved form
 * passes an `approved` selection, a form that is not approved passes a
 * `pending` one. The two states are mutually exclusive, so a selection
 * of both passes everything.
 *
 * The rule reads the form's approval state alone. `notSubmitted` is a
 * submission flag, not an approval state — a form that has not been
 * submitted has not been approved either.
 */
export function matchesStatusFilter(
  form: CrfForm,
  selected: CrfStatusFilter[],
): boolean {
  if (selected.length === 0) return true;
  return selected.includes(form.approved ? "approved" : "pending");
}

export function CrfFormListPage() {
  const { projectCode } = useParams({ strict: false }) as {
    projectCode: string;
  };
  const navigate = useNavigate();
  const { t } = useI18n();
  const routeSearch = useSearch({ strict: false }) as { versionId?: number };
  const selectedVersionId =
    typeof routeSearch.versionId === "number" && routeSearch.versionId > 0
      ? routeSearch.versionId
      : null;

  const versionsQuery = useListCrfVersions(projectCode);
  const versions = versionsQuery.data ?? [];

  // Hide the create-version affordance for non-leaders. The table
  // itself gates per-row actions on its own copy of `canAssign` —
  // duplicating the call here keeps the page's toolbar decision
  // independent of the table's render lifecycle.
  const isLeader = useIsProjectLeader(projectCode);
  const canManageVersions = isLeader === true;

  // The agent missions are the application's work on the project's forms,
  // and setting that work going is a leader's call: the server refuses
  // to record an agent mission for anybody who does not lead the
  // project, and the mission page shows a leader every attempt and the
  // summary while showing anybody else only the attempts of their own.
  // So the entry is not offered to a user who does not lead the project.
  const canSendFormsToAgent = isLeader === true;

  // The missions are the project's, and making one is a leader's call:
  // the server refuses it to anybody who does not lead the project.
  const canManageMissions = isLeader === true;

  const currentUserQuery = useCurrentUser();

  // Reconcile ?versionId URL ↔ first version fallback.
  useEffect(() => {
    if (versions.length === 0) return;
    const valid =
      selectedVersionId != null &&
      versions.some((v) => v.id === selectedVersionId);
    if (!valid) {
      navigate({
        to: "/project/$projectCode/crf",
        params: { projectCode },
        search: { versionId: versions[0].id },
        replace: true,
      });
    }
  }, [versions, selectedVersionId, projectCode, navigate]);

  const formsQuery = useListCrfForms(selectedVersionId);
  const allRows = formsQuery.data ?? [];

  // Missions are keyed by `(projectCode, missionCode === form.code)`.
  // The table cell needs the assignees for the current form, so we
  // pull all CRF missions for the project once and pass the array
  // down — the cell does an O(n) lookup. We could fetch one mission
  // per row, but the project-scoped read is a single round trip and
  // matches the page's already-loaded cache shape.
  const missionsQuery = useListMissionsByProject(projectCode, "crf");
  // Held at a stable identity: `?? []` would mint a fresh array on
  // every render while the query is pending, which would invalidate
  // the filter memo below on every render too.
  const missions = useMemo(
    () => missionsQuery.data ?? [],
    [missionsQuery.data],
  );

  // Page-owned filter state (drawer is fully controlled).
  const [searchInput, setSearchInput] = useState("");
  const [statusSelected, setStatusSelected] = useState<CrfStatusFilter[]>([]);
  const [involvedChecked, setInvolvedChecked] = useState(false);

  // The shared debounce, on the same terms as every other filtered
  // list in the app: a 300 ms trailing window, and a 1000 ms maximum
  // wait so a sustained burst of typing still settles the list.
  const debouncedSearch = useDebouncedValue(searchInput, {
    delayMs: 300,
    maxWaitMs: 1000,
  });

  // Pre-compute the set of form codes whose mission has the current
  // user as an assignee — used by the "Involved" filter.
  const myInvolvedFormCodes = useMemo(() => {
    if (!involvedChecked) return null;
    const myCode = currentUserQuery.data?.code;
    if (!myCode) return new Set<string>();
    const codes = new Set<string>();
    for (const mission of missions) {
      if (mission.assignees.some((a) => a.userCode === myCode)) {
        codes.add(mission.missionCode);
      }
    }
    return codes;
  }, [involvedChecked, currentUserQuery.data, missions]);

  // The filter reads `myInvolvedFormCodes`, so that set has to be one
  // of the dependencies: it is rebuilt whenever the page's missions or
  // the current user change, and the result went stale without it —
  // checking Involved before the missions arrived left the table
  // showing whatever it had computed at the time.
  const filteredRows = useMemo(() => {
    const q = debouncedSearch.trim().toLowerCase();
    return allRows.filter((r) => {
      const matchesSearch =
        q === "" ||
        r.code.toLowerCase().includes(q) ||
        r.name.toLowerCase().includes(q);
      if (!matchesSearch) return false;
      if (!matchesStatusFilter(r, statusSelected)) return false;
      if (myInvolvedFormCodes && !myInvolvedFormCodes.has(r.code)) return false;
      return true;
    });
  }, [allRows, debouncedSearch, statusSelected, myInvolvedFormCodes]);

  const [drawer, setDrawer] = useState<DrawerState>(null);
  const [confirmDelete, setConfirmDelete] = useState<CrfForm | null>(null);
  const [filterOpen, setFilterOpen] = useState(false);
  const [agentMissionsOpen, setAgentMissionsOpen] = useState(false);
  const [missionsOpen, setMissionsOpen] = useState(false);

  const batchCreate = useBatchCreateAgentMissions(projectCode, "crf");
  const createMissions = useBatchCreateMissions(projectCode, "crf");

  // The agent missions the project already has: the control creates only
  // the ones that are missing.
  const agentMissionsQuery = useProjectAgentMissions(projectCode, "crf");
  const agentMissions = useMemo(
    () => agentMissionsQuery.data ?? [],
    [agentMissionsQuery.data],
  );

  // The codes of the project's forms, across its versions: a mission is
  // the project's, and it is named by a form's code.
  const projectFormCodes = useCrfFormCodesByProject(projectCode);

  /**
   * Go to the project's agent missions — where the work is watched.
   */
  const goToAgentMissions = useCallback(() => {
    navigate({
      to: "/project/$projectCode/agent-missions",
      params: { projectCode },
      search: { kind: "crf" },
    });
  }, [navigate, projectCode]);

  /**
   * Go to the project's mission assignments — where the staffing is.
   */
  const goToMissionAssignment = useCallback(() => {
    navigate({
      to: "/project/$projectCode/missions/$missionKind",
      params: { projectCode, missionKind: "crf" },
    });
  }, [navigate, projectCode]);

  /**
   * Go to the project's mission assignments, making the missions that
   * are missing first.
   *
   * A CRF form's code is its mission's code, so a form with no mission
   * is work that cannot be staffed — and the page would arrive missing
   * it. The missing ones are made in one batch, which is atomic: a code
   * that is already taken fails the whole batch and none of them is
   * made.
   *
   * Only a leader may make a mission, so only a leader makes them
   * here. A member who is not one is taken straight to the page.
   */
  const handleGoToMissionAssignment = useCallback(() => {
    if (!canManageMissions) {
      goToMissionAssignment();
      return;
    }
    const taken = new Set(missions.map((mission) => mission.missionCode));
    const codes = projectFormCodes.codes.filter((code) => !taken.has(code));
    if (codes.length === 0) {
      goToMissionAssignment();
      return;
    }
    setMissionsOpen(true);
    createMissions.mutate(codes, {
      onSuccess: () => {
        setMissionsOpen(false);
        goToMissionAssignment();
      },
    });
  }, [
    canManageMissions,
    missions,
    projectFormCodes,
    createMissions,
    goToMissionAssignment,
  ]);

  /**
   * Create the agent missions for the project's forms.
   *
   * An agent mission belongs to the project and is named by a form's code,
   * so the control covers the forms of every version of the project — not
   * only the ones the page is showing.
   *
   * Only the forms that have no agent mission yet are created: the
   * server's batch is atomic and refuses a code that is already taken, so
   * the control is safe to press twice.
   *
   * When the missions are made the page goes to them: that is where the
   * work is watched. When every form already has its agent mission there
   * is nothing to create, and the page goes there all the same. A failure
   * leaves the dialog open, so the user can read what went wrong.
   */
  const handleCreateAgentMissions = useCallback(() => {
    const taken = new Set(agentMissions.map((mission) => mission.missionCode));
    const codes = projectFormCodes.codes.filter((code) => !taken.has(code));
    if (codes.length === 0) {
      goToAgentMissions();
      return;
    }
    setAgentMissionsOpen(true);
    batchCreate.mutate(codes, {
      onSuccess: () => {
        setAgentMissionsOpen(false);
        goToAgentMissions();
      },
    });
  }, [projectFormCodes, agentMissions, batchCreate, goToAgentMissions]);

  const createMutation = useCreateCrfForm();
  const updateMutation = useUpdateCrfForm();
  const deleteMutation = useDeleteCrfForm();

  const activeMutationError =
    createMutation.error ??
    updateMutation.error ??
    deleteMutation.error ??
    null;
  const activeMutationPending =
    createMutation.isPending ||
    updateMutation.isPending ||
    deleteMutation.isPending;

  const handleReorder = useCallback(
    (newVisibleIds: number[]) => {
      const oldFullIds = allRows.map((r) => r.id);
      const newFullIds = computeNewFullOrder(allRows, newVisibleIds, filteredRows);
      newFullIds.forEach((id, newIndex) => {
        if (oldFullIds.indexOf(id) !== newIndex) {
          updateMutation.mutate({ id, body: { order: newIndex + 1 } });
        }
      });
    },
    [allRows, filteredRows, updateMutation],
  );

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}><Box
      sx={{
        display: "flex",
        flexDirection: "row",
        alignItems: "center",
        flexWrap: "wrap",
        gap: 2,
      }}
    >
      {canManageVersions && (
        <Tooltip title={t("crf.toolbar.createVersion")}>
          <IconButton
            size="small"
            aria-label={t("crf.toolbar.createVersion")}
            onClick={() =>
              navigate({
                to: "/project/$projectCode/crf/versions/new",
                params: { projectCode },
              })
            }
          >
            <NoteAddIcon />
          </IconButton>
        </Tooltip>
      )}
      <CrfVersionDropdown
        versions={versions}
        value={selectedVersionId}
        onChange={(versionId) =>
          navigate({
            to: "/project/$projectCode/crf",
            params: { projectCode },
            search: { versionId },
          })
        }
        disabled={versions.length === 0}
      />
      <Box sx={{ flexGrow: 1 }} />
      {canSendFormsToAgent && (
        <Tooltip title={t("crf.toolbar.agentMissions")}>
          <IconButton
            size="small"
            aria-label={t("crf.toolbar.agentMissions")}
            // The control cannot know which codes to create until the
            // project's forms are read.
            disabled={projectFormCodes.loading}
            onClick={handleCreateAgentMissions}
          >
            <SmartToyIcon />
          </IconButton>
        </Tooltip>
      )}
      <CrfToolsMenu
        projectCode={projectCode}
        versionId={selectedVersionId}
        onMissionAssignment={handleGoToMissionAssignment}
      />
    </Box>

      {versionsQuery.isError && (
        <Alert severity="error">{errorMessage(versionsQuery.error)}</Alert>
      )}
      {formsQuery.isError && (
        <Alert severity="error">{errorMessage(formsQuery.error)}</Alert>
      )}
      {formsQuery.isFetching && !formsQuery.data && (
        <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
          <CircularProgress />
        </Box>
      )}

      <CrfFormTable
        rows={filteredRows}
        versionRows={allRows}
        projectCode={projectCode}
        loading={formsQuery.isFetching}
        error={formsQuery.error}
        canAddFilter={selectedVersionId != null}
        onAdd={() => setDrawer({ mode: "create" })}
        onFilter={() => setFilterOpen(true)}
        onEdit={(row) => setDrawer({ mode: "edit", row })}
        onDelete={(row) => setConfirmDelete(row)}
        onOpenDetail={(row) =>
          navigate({
            to: "/project/$projectCode/crf/$formId",
            params: { projectCode, formId: String(row.id) },
            // Carry the selected version onto the detail URL so the
            // back navigation in `CrfDetailPage` can hand it back to
            // the list via `search: (prev) => prev`. Without this the
            // detail page's search is empty and the list falls back
            // to `versions[0]` on remount.
            search: { versionId: selectedVersionId ?? undefined },
          })
        }
        onReorder={handleReorder}
      />

      <CrfFormDrawer
        open={drawer != null}
        mode={drawer?.mode ?? "create"}
        row={drawer?.mode === "edit" ? drawer.row : undefined}
        onClose={() => setDrawer(null)}
        onCreate={(input) => {
          if (selectedVersionId == null) return;
          input.order = allRows.length + 1;
          createMutation.mutate(
            { versionId: selectedVersionId, body: input },
            { onSuccess: () => setDrawer(null) },
          );
        }}
        onUpdate={(id, body) => {
          updateMutation.mutate(
            { id, body },
            { onSuccess: () => setDrawer(null) },
          );
        }}
        mutationError={activeMutationError}
        mutationPending={activeMutationPending}
      />

      <DeleteCrfFormDialog
        open={confirmDelete != null}
        row={confirmDelete}
        onClose={() => setConfirmDelete(null)}
        onConfirm={(row) => {
          deleteMutation.mutate(
            { id: row.id, versionId: row.versionId },
            { onSuccess: () => setConfirmDelete(null) },
          );
        }}
        mutationError={deleteMutation.error}
        mutationPending={deleteMutation.isPending}
      />

      <CrfFormFilterDrawer
        open={filterOpen}
        searchInput={searchInput}
        onSearchInputChange={setSearchInput}
        statusSelected={statusSelected}
        onStatusSelectedChange={setStatusSelected}
        involvedChecked={involvedChecked}
        onInvolvedCheckedChange={setInvolvedChecked}
        onClear={() => {
          setSearchInput("");
          setInvolvedChecked(false);
          setStatusSelected([]);
        }}
        onClose={() => setFilterOpen(false)}
      />

      <CreateMissionsDialog
        open={missionsOpen}
        mutationError={createMissions.error ?? null}
        mutationPending={createMissions.isPending}
        onClose={() => setMissionsOpen(false)}
      />

      <CreateAgentMissionsDialog
        open={agentMissionsOpen}
        mutationError={batchCreate.error ?? null}
        mutationPending={batchCreate.isPending}
        onClose={() => setAgentMissionsOpen(false)}
      />
    </Box>
  );
}