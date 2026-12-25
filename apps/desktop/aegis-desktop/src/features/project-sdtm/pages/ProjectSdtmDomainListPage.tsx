import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Alert,
  Box,
  CircularProgress,
  IconButton,
  Tooltip,
} from "@aegis/ui/mui";
import { NoteAdd as NoteAddIcon } from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";
import { useNavigate, useParams, useSearch } from "@tanstack/react-router";

import {
  ProjectSdtmDeleteDomainDialog,
  ProjectSdtmDomainDrawer,
  ProjectSdtmDomainFilterDrawer,
  type ProjectSdtmStatusFilter,
  ProjectSdtmDomainTable,
  ProjectSdtmToolsMenu,
  ProjectSdtmVersionDialog,
  ProjectSdtmVersionDropdown,
} from "../components";
import {
  useCreateProjectSdtmDomain,
  useCreateProjectSdtmVersion,
  useDeleteProjectSdtmDomain,
  useListProjectSdtmDomains,
  useListProjectSdtmVersions,
  useProjectSdtmDomainCodesByProject,
} from "../data";
import {
  CreateMissionsDialog,
  useIsProjectLeader,
  useMissionAssignmentHandover,
} from "../../mission";
import { useSdtmContext } from "../../domain-model";
import { useProjectMembers } from "../../project-list";
import type { ProjectSdtmDomainView } from "../../../shared/api";
import { errorMessage } from "../../../shared/api/error";

/**
 * The SDTM domain list of one project.
 *
 * The header carries the version dropdown (the scope of the whole
 * page) and — for project leaders — a button that creates a new
 * version, since a project without a version has nothing to list.
 */
export function ProjectSdtmDomainListPage() {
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

  const versionsQuery = useListProjectSdtmVersions(projectCode);
  const versions = versionsQuery.data ?? [];

  // Hide the create-version affordance for non-leaders. The table
  // gates its own per-row actions on its own copy of `canMutate`.
  const isLeader = useIsProjectLeader(projectCode);
  const canManage = isLeader === true;

  // Reconcile ?versionId URL ↔ first version fallback.
  useEffect(() => {
    if (versions.length === 0) return;
    const valid =
      selectedVersionId != null &&
      versions.some((v) => v.id === selectedVersionId);
    if (!valid) {
      navigate({
        to: "/project/$projectCode/sdtm",
        params: { projectCode },
        search: { versionId: versions[0].id },
        replace: true,
      });
    }
  }, [versions, selectedVersionId, projectCode, navigate]);

  const domainsQuery = useListProjectSdtmDomains(selectedVersionId);
  const allRows = domainsQuery.data ?? [];

  // The codes of the project's domains, across its versions: a mission
  // is the project's, and it is named by a domain's code.
  const domainCodes = useProjectSdtmDomainCodesByProject(projectCode);

  // The handover to the mission assignment page. It reads the
  // project's missions — the list's assignee filter reads them too —
  // and makes the missions that are missing on the way there.
  const {
    missions,
    ready: missionAssignmentReady,
    creating: missionsCreating,
    error: missionsError,
    closeCreating: closeMissions,
    handover: handleGoToMissionAssignment,
  } = useMissionAssignmentHandover({
    projectCode,
    kind: "sdtm",
    codes: domainCodes.codes,
    codesLoading: domainCodes.loading,
  });

  // The SDTM model this project is aligned to: the resolved model
  // version, the project's language, and the model domains that the
  // add drawer offers as the source of a new domain's code.
  const sdtmContext = useSdtmContext(projectCode);
  const language = sdtmContext.language;

  // Project membership — the candidate list for the assignee filter.
  const members = useProjectMembers(projectCode, { enabled: true });

  // Page-owned filter state (the drawer is fully controlled).
  const [assigneeSelected, setAssigneeSelected] = useState<string[]>([]);
  const [statusSelected, setStatusSelected] = useState<ProjectSdtmStatusFilter[]>(
    [],
  );
  const [filterOpen, setFilterOpen] = useState(false);

  const filteredRows = useMemo(() => {
    // statusSelected is held for future use; currently no-op — the
    // server does not model a status for a project SDTM domain yet.
    void statusSelected;

    // The server lists domains in creation order; the table shows
    // them in domain-code sequence.
    const sorted = [...allRows].sort((a, b) =>
      a.domainCode.localeCompare(b.domainCode),
    );
    if (assigneeSelected.length === 0) return sorted;

    const missionByDomainCode = new Map(
      missions.map((m) => [m.missionCode, m] as const),
    );
    return sorted.filter((row) => {
      const mission = missionByDomainCode.get(row.domainCode);
      if (!mission) return false;
      return mission.assignees.some((a) =>
        assigneeSelected.includes(a.userCode),
      );
    });
  }, [allRows, assigneeSelected, statusSelected, missions]);

  const [drawerOpen, setDrawerOpen] = useState(false);
  const [confirmDelete, setConfirmDelete] =
    useState<ProjectSdtmDomainView | null>(null);
  const [versionDialogOpen, setVersionDialogOpen] = useState(false);

  const createVersionMutation = useCreateProjectSdtmVersion(projectCode);
  const createDomainMutation = useCreateProjectSdtmDomain();
  const deleteDomainMutation = useDeleteProjectSdtmDomain();

  const handleVersionChange = useCallback(
    (versionId: number) => {
      navigate({
        to: "/project/$projectCode/sdtm",
        params: { projectCode },
        search: { versionId },
      });
    },
    [navigate, projectCode],
  );

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}>
      <Box
        sx={{
          display: "flex",
          flexDirection: "row",
          alignItems: "center",
          flexWrap: "wrap",
          gap: 2,
        }}
      >
        {canManage && (
          <Tooltip title={t("projectSdtm.toolbar.createVersion")}>
            <IconButton
              size="small"
              aria-label={t("projectSdtm.toolbar.createVersion")}
              onClick={() => setVersionDialogOpen(true)}
            >
              <NoteAddIcon />
            </IconButton>
          </Tooltip>
        )}
        <ProjectSdtmVersionDropdown
          versions={versions}
          value={selectedVersionId}
          onChange={handleVersionChange}
          disabled={versions.length === 0}
        />
        <Box sx={{ flexGrow: 1 }} />
        <ProjectSdtmToolsMenu
          onMissionAssignment={handleGoToMissionAssignment}
          missionAssignmentReady={missionAssignmentReady}
        />
      </Box>

      {versionsQuery.isError && (
        <Alert severity="error">{errorMessage(versionsQuery.error)}</Alert>
      )}
      {domainsQuery.isError && (
        <Alert severity="error">{errorMessage(domainsQuery.error)}</Alert>
      )}
      {versions.length === 0 && !versionsQuery.isError && (
        <Alert severity="info">{t("projectSdtm.version.empty")}</Alert>
      )}
      {domainsQuery.isFetching && !domainsQuery.data && (
        <Box sx={{ display: "flex", justifyContent: "center", py: 4 }}>
          <CircularProgress />
        </Box>
      )}

      <ProjectSdtmDomainTable
        rows={filteredRows}
        projectCode={projectCode}
        language={language}
        loading={domainsQuery.isFetching}
        error={domainsQuery.error}
        canAddFilter={selectedVersionId != null}
        onAdd={() => setDrawerOpen(true)}
        onFilter={() => setFilterOpen(true)}
        onDelete={(row) => setConfirmDelete(row)}
        onOpenDetail={(row) =>
          navigate({
            to: "/project/$projectCode/sdtm/$domainId",
            params: { projectCode, domainId: String(row.id) },
            // Carry the selected version onto the detail URL so the
            // back navigation can hand it back to the list.
            search: { versionId: selectedVersionId ?? undefined },
          })
        }
      />

      <ProjectSdtmDomainDrawer
        open={drawerOpen}
        versionId={selectedVersionId}
        projectLanguage={sdtmContext.language}
        modelDomains={sdtmContext.domains}
        onClose={() => setDrawerOpen(false)}
        onCreate={(input) => {
          createDomainMutation.mutate(input, {
            onSuccess: () => setDrawerOpen(false),
          });
        }}
        mutationError={createDomainMutation.error}
        mutationPending={createDomainMutation.isPending}
      />

      <ProjectSdtmDeleteDomainDialog
        open={confirmDelete != null}
        row={confirmDelete}
        onClose={() => setConfirmDelete(null)}
        onConfirm={(row) => {
          deleteDomainMutation.mutate(
            { id: row.id, versionId: row.sdtmProjectVersionId },
            { onSuccess: () => setConfirmDelete(null) },
          );
        }}
        mutationError={deleteDomainMutation.error}
        mutationPending={deleteDomainMutation.isPending}
      />

      <ProjectSdtmDomainFilterDrawer
        open={filterOpen}
        members={members}
        assigneeSelected={assigneeSelected}
        onAssigneeSelectedChange={setAssigneeSelected}
        statusSelected={statusSelected}
        onStatusSelectedChange={setStatusSelected}
        onClear={() => {
          setAssigneeSelected([]);
          setStatusSelected([]);
        }}
        onApply={() => setFilterOpen(false)}
      />

      <ProjectSdtmVersionDialog
        open={versionDialogOpen}
        onClose={() => setVersionDialogOpen(false)}
        onCreate={(versionName) => {
          createVersionMutation.mutate(
            { versionName },
            { onSuccess: () => setVersionDialogOpen(false) },
          );
        }}
        mutationError={createVersionMutation.error}
        mutationPending={createVersionMutation.isPending}
      />

      <CreateMissionsDialog
        open={missionsCreating}
        mutationError={missionsError}
        mutationPending={missionsCreating}
        onClose={closeMissions}
      />
    </Box>
  );
}
