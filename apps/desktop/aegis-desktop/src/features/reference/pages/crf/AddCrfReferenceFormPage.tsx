import { useMemo, useState } from "react";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  Alert,
  Box,
  IconButton,
  Paper,
  Skeleton,
  Switch,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  Tooltip,
  Typography,
} from "@aegis/ui/mui";
import { ArrowBack as ArrowBackIcon, Launch as LaunchIcon } from "@aegis/ui/icons";
import { SimpleTreeView, TreeItem } from "@aegis/ui/tree-view";
import { useI18n } from "@aegis/ui/i18n";

import { useListCrfForms } from "../../../crf";
import { useListProjects } from "../../../project-list";
import {
  crfFormMatchesFragment,
  projectCodeOfVersion,
  useCrfVersionsByProject,
  useSetCrfFormReference,
} from "../../data/crf";
import { CrfFormSearchField } from "../../components";
import { errorMessage } from "../../../../shared/api/error";
import { useDebouncedValue } from "../../../../shared/hooks/useDebouncedValue";

/**
 * The tree's item ids. A project and a version are different kinds of
 * node, so their ids carry their kind.
 */
const PROJECT_PREFIX = "project:";
const VERSION_PREFIX = "version:";

const projectItemId = (code: string) => `${PROJECT_PREFIX}${code}`;
const versionItemId = (id: number) => `${VERSION_PREFIX}${id}`;

/**
 * Mark existing CRF forms as reference material.
 *
 * A tree on the left lists every project; expanding one fetches its
 * CRF versions and appends them as its children. Selecting a version
 * lists that version's forms on the right, each with a switch showing
 * whether the form is reference material. Nothing is created and
 * nothing is destroyed — the form and everything it owns are
 * untouched.
 *
 * The chosen version and the search keyword live in the address, so a
 * trip through the read-only form returns here to the same list.
 */
export function AddCrfReferenceFormPage() {
  const { t } = useI18n();
  const navigate = useNavigate();
  const routeSearch = useSearch({
    from: "/_authed/_layout/references/crf/add",
  });
  // The tree's expansion starts where the address says it should: a
  // page reached with a version already chosen — coming back from a
  // form's read-only view — opens on the project that owns it, so the
  // version the list belongs to is visible in the tree.
  const [expanded, setExpanded] = useState<string[]>(() =>
    routeSearch.project ? [projectItemId(routeSearch.project)] : [],
  );
  const selectedVersionId = routeSearch.versionId ?? null;
  const [fragment, setFragment] = useState(routeSearch.q ?? "");
  const debouncedFragment = useDebouncedValue(fragment, {
    delayMs: 300,
    maxWaitMs: 1000,
  });

  const projects = useListProjects();
  const projectList = projects.data ?? [];

  // Only the projects whose node is expanded are fetched — the tree
  // does not know a project's versions until its node is opened.
  const expandedCodes = expanded
    .filter((id) => id.startsWith(PROJECT_PREFIX))
    .map((id) => id.slice(PROJECT_PREFIX.length));
  const versionsByProject = useCrfVersionsByProject(expandedCodes);

  const forms = useListCrfForms(selectedVersionId);
  const setReference = useSetCrfFormReference();

  const rows = useMemo(
    () =>
      (forms.data ?? []).filter((form) =>
        crfFormMatchesFragment(form, debouncedFragment),
      ),
    [forms.data, debouncedFragment],
  );

  const handleItemClick = (itemId: string) => {
    // A project's node only opens and closes its versions — the form
    // list belongs to a version, so it changes only when a version is
    // chosen.
    if (!itemId.startsWith(VERSION_PREFIX)) return;
    const versionId = Number(itemId.slice(VERSION_PREFIX.length));
    // A new version is a new list, so the keyword starts clean.
    setFragment("");
    void navigate({
      to: "/references/crf/add",
      search: (prev) => ({
        ...prev,
        versionId,
        // The version's project travels with it, so the tree reopens
        // on the same project when the user comes back.
        project: projectCodeOfVersion(versionsByProject, versionId),
        q: undefined,
      }),
      replace: true,
    });
  };

  const back = () => navigate({ to: "/references/crf" });

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 3 }}>
      <Box sx={{ display: "flex", alignItems: "center", gap: 2 }}>
        <IconButton aria-label={t("reference.crf.add.back")} onClick={back}>
          <ArrowBackIcon />
        </IconButton>
        <Typography variant="h4">{t("reference.crf.add.heading")}</Typography>
      </Box>

      <Box sx={{ display: "flex", gap: 3, alignItems: "flex-start" }}>
        <Paper
          sx={{
            p: 1,
            minWidth: 240,
            maxHeight: "calc(100vh - 145px)",
            overflow: "auto",
          }}
        >
          <SimpleTreeView
            expandedItems={expanded}
            onExpandedItemsChange={(_event, itemIds) =>
              setExpanded([...itemIds])
            }
            onItemClick={(_event, itemId) => handleItemClick(itemId)}
            // The chosen version is the one the form list belongs to,
            // so the tree says which one it is.
            selectedItems={
              selectedVersionId == null ? null : versionItemId(selectedVersionId)
            }
          >
            {projectList.map((project) => {
              const versions = versionsByProject.get(project.code) ?? [];
              // MUI treats an item with no children as not expandable,
              // so a project that has not loaded its versions yet keeps
              // a placeholder child: the tree renders an item's
              // children only once it is expanded, so the placeholder
              // stays invisible until then.
              const loaded = versionsByProject.has(project.code);
              return (
                <TreeItem
                  key={project.code}
                  itemId={projectItemId(project.code)}
                  label={project.code}
                >
                  {versions.length > 0 ? (
                    versions.map((version) => (
                      <TreeItem
                        key={version.id}
                        itemId={versionItemId(version.id)}
                        label={version.name}
                      />
                    ))
                  ) : loaded ? null : (
                    <TreeItem
                      itemId={`${projectItemId(project.code)}/loading`}
                      label={<Skeleton variant="text" width={120} />}
                    />
                  )}
                </TreeItem>
              );
            })}
          </SimpleTreeView>
        </Paper>

        <Box
          sx={{ flexGrow: 1, display: "flex", flexDirection: "column", gap: 2 }}
        >
          {setReference.error && (
            <Alert severity="error">{errorMessage(setReference.error)}</Alert>
          )}

          {selectedVersionId == null ? (
            <Alert severity="info">
              {t("reference.crf.add.selectVersion")}
            </Alert>
          ) : (
            <>
              <CrfFormSearchField value={fragment} onChange={setFragment} />
              <TableContainer
                component={Paper}
                sx={{ maxHeight: "calc(100vh - 200px)" }}
              >
                <Table size="small" stickyHeader>
                  <TableHead>
                    <TableRow>
                      <TableCell>{t("crf.table.column.code")}</TableCell>
                      <TableCell>{t("crf.table.column.name")}</TableCell>
                      <TableCell>
                        {t("reference.crf.add.column.reference")}
                      </TableCell>
                      <TableCell align="right">
                        {t("crf.table.column.actions")}
                      </TableCell>
                    </TableRow>
                  </TableHead>
                  <TableBody>
                    {rows.map((form) => (
                      <TableRow key={form.id} hover>
                        <TableCell>{form.code}</TableCell>
                        <TableCell>{form.name}</TableCell>
                        <TableCell>
                          <Switch
                            size="small"
                            checked={form.reference}
                            disabled={setReference.isPending}
                            onChange={(e) =>
                              setReference.mutate({
                                id: form.id,
                                reference: e.target.checked,
                              })
                            }
                          />
                        </TableCell>
                        <TableCell align="right">
                          <Tooltip title={t("crf.table.action.openDetail")}>
                            <IconButton
                              size="small"
                              aria-label={t("crf.table.action.openDetail")}
                              onClick={() =>
                                navigate({
                                  to: "/references/crf/$formId",
                                  params: { formId: String(form.id) },
                                  // Carry where the user came from and
                                  // what they were looking at, so the
                                  // form's back control returns here to
                                  // the same list.
                                  search: {
                                    from: "/references/crf/add",
                                    q: fragment || undefined,
                                    versionId: selectedVersionId,
                                    project: routeSearch.project,
                                  },
                                })
                              }
                            >
                              <LaunchIcon fontSize="small" />
                            </IconButton>
                          </Tooltip>
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </TableContainer>
            </>
          )}
        </Box>
      </Box>
    </Box>
  );
}
