import { useMemo, useState } from "react";
import {
  Box,
  Chip,
  IconButton,
  Paper,
  Table,
  TableBody,
  TableCell,
  TableContainer,
  TableHead,
  TableRow,
  Tooltip,
} from "@aegis/ui/mui";
import {
  Add as AddIcon,
  AssignmentInd as AssignmentIndIcon,
  Delete as DeleteIcon,
  DragIndicator as DragIndicatorIcon,
  Edit as EditIcon,
  FilterList as FilterListIcon,
  Launch as LaunchIcon,
  PendingActions as PendingActionsIcon,
  Verified as VerifiedIcon,
} from "@aegis/ui/icons";
import {
  DragDropProvider,
  useDraggable,
  useDroppable,
} from "@aegis/ui/dnd";
import { useI18n } from "@aegis/ui/i18n";
import type { CrfForm, MissionViewResponse } from "../../../shared/api";
import { AssigneeChip } from "../../../shared/components/AssigneeChip";
import { useIsProjectLeader } from "../../mission";
import { useUserNameMap } from "../../user";

/**
 * Move `sourceId` to `targetId`'s slot in the ordered id sequence, shifting
 * the target and other rows as needed. Returns `null` when the move is a
 * no-op (source === target, or either id is missing from the sequence).
 *
 * The insertion index is the *original* index of the target (computed before
 * source is removed). That index lands on the source in the post-removal
 * array regardless of which side of the target the source started on, so this
 * works for both "drag down" and "drag up" cases:
 *   [1, 2, 3, 4], src=1, tgt=3 → [2, 3, 1, 4]  (target shifts right)
 *   [1, 2, 3, 4], src=4, tgt=2 → [1, 4, 2, 3]  (target stays put)
 */
export function computeReorder(
  orderedIds: readonly number[],
  sourceId: number,
  targetId: number,
): number[] | null {
  if (sourceId === targetId) return null;
  const next = [...orderedIds];
  const srcIdx = next.indexOf(sourceId);
  const tgtIdx = next.indexOf(targetId);
  if (srcIdx < 0 || tgtIdx < 0) return null;
  const [moved] = next.splice(srcIdx, 1);
  next.splice(tgtIdx, 0, moved);
  return next;
}

/**
 * Adapter from a `@dnd-kit/react` `dragend` event to `computeReorder`.
 *
 * Reads the dragged row from `event.operation.source` — NOT
 * `event.operation.target`, which is the drop slot. Respecting
 * `event.canceled` keeps the table stable when the drag is aborted.
 * Returns `null` when there is nothing to reorder.
 */
export function applyReorder(
  orderedIds: readonly number[],
  event: {
    canceled: boolean;
    operation: {
      source: { id: string | number } | null;
      target: { id: string | number } | null;
    };
  },
): number[] | null {
  if (event.canceled) return null;
  const source = event.operation.source;
  const target = event.operation.target;
  if (source == null || target == null) return null;
  const sourceId = Number(source.id);
  const targetId = Number(target.id);
  if (!Number.isFinite(sourceId) || !Number.isFinite(targetId)) return null;
  return computeReorder(orderedIds, sourceId, targetId);
}

interface Props {
  rows: CrfForm[];
  /**
   * Every form in the selected CRF version, unfiltered. The status
   * column header describes these — the version's aggregate approval
   * state — and not `rows`, which the user's filters may have narrowed.
   */
  versionRows: CrfForm[];
  missions: MissionViewResponse[];
  projectCode: string;
  loading: boolean;
  error: unknown;
  canAddFilter: boolean;
  onAdd: () => void;
  onFilter: () => void;
  onAssignTakers: (row: CrfForm) => void;
  onEdit: (row: CrfForm) => void;
  onDelete: (row: CrfForm) => void;
  onOpenDetail: (row: CrfForm) => void;
  onReorder: (orderedIds: number[]) => void;
}

interface DraggableRowProps {
  row: CrfForm;
  mission: MissionViewResponse | undefined;
  showHandle: boolean;
  canAssign: boolean;
  resolveName: (userCode: string) => string;
  onAssignTakers: (row: CrfForm) => void;
  onEdit: (row: CrfForm) => void;
  onDelete: (row: CrfForm) => void;
  onOpenDetail: (row: CrfForm) => void;
}

function DraggableRow({
  row,
  mission,
  showHandle,
  canAssign,
  resolveName,
  onAssignTakers,
  onEdit,
  onDelete,
  onOpenDetail,
}: DraggableRowProps) {
  const { t } = useI18n();
  const draggable = useDraggable({ id: String(row.id), type: "crfForm" });
  const droppable = useDroppable({ id: String(row.id), accept: "crfForm" });
  return (
    <TableRow
      hover
      ref={(el: HTMLTableRowElement | null) => {
        if (el && draggable.ref) draggable.ref(el);
        if (el && droppable.ref) droppable.ref(el);
      }}
    >
      <TableCell sx={{ width: 40 }}>
        {showHandle && (
          <DragIndicatorIcon
            fontSize="small"
            sx={{ cursor: "grab", opacity: 0.6 }}
            aria-label={t("crf.table.dragHandle")}
          />
        )}
      </TableCell>
      <TableCell>{row.code}</TableCell>
      <TableCell>{row.name}</TableCell>
      <TableCell sx={{ minWidth: 220 }}>
        <Box sx={{ display: "flex", flexWrap: "wrap", gap: 0.5 }}>
          {mission?.assignees.length ? (
            mission.assignees.map((a) => (
              <AssigneeChip key={a.id} role={a.role} name={resolveName(a.userCode)} />
            ))
          ) : (
            <Box sx={{ color: "text.secondary", fontSize: 12 }}>
              {t("crf.missionAssign.empty")}
            </Box>
          )}
        </Box>
      </TableCell>
      <TableCell>
        <Chip
          icon={
            row.approved ? <VerifiedIcon /> : <PendingActionsIcon />
          }
          label={
            row.approved
              ? t("crf.toolbar.statusApproved")
              : t("crf.toolbar.statusPending")
          }
          size="small"
          color={row.approved ? "success" : "warning"}
          variant="outlined"
        />
      </TableCell>
      <TableCell align="right">
        {canAssign && (
          <Tooltip title={t("crf.table.action.assignTakers")}>
            <IconButton
              size="small"
              aria-label={t("crf.table.action.assignTakers")}
              onClick={() => onAssignTakers(row)}
            >
              <AssignmentIndIcon />
            </IconButton>
          </Tooltip>
        )}
        {canAssign && (
          <Tooltip title={t("crf.table.action.edit")}>
            <IconButton
              size="small"
              aria-label={t("crf.table.action.edit")}
              onClick={() => onEdit(row)}
            >
              <EditIcon />
            </IconButton>
          </Tooltip>
        )}
        {canAssign && (
          <Tooltip title={t("crf.table.action.delete")}>
            <IconButton
              size="small"
              color="error"
              aria-label={t("crf.table.action.delete")}
              onClick={() => onDelete(row)}
            >
              <DeleteIcon />
            </IconButton>
          </Tooltip>
        )}
        <Tooltip title={t("crf.table.action.openDetail")}>
          <IconButton
            size="small"
            aria-label={t("crf.table.action.openDetail")}
            onClick={() => onOpenDetail(row)}
          >
            <LaunchIcon />
          </IconButton>
        </Tooltip>
      </TableCell>
    </TableRow>
  );
}

export function CrfFormTable({
  rows,
  versionRows,
  missions,
  projectCode,
  loading,
  error,
  canAddFilter,
  onAdd,
  onFilter,
  onAssignTakers,
  onEdit,
  onDelete,
  onOpenDetail,
  onReorder,
}: Props) {
  const { t } = useI18n();
  const [internalOrder, setInternalOrder] = useState<number[] | null>(null);
  const isLeader = useIsProjectLeader(projectCode);
  const resolveName = useUserNameMap();

  // The version's aggregate approval state: approved only when the
  // version has forms and every one of them is approved. A version
  // with no forms has nothing approved, so it is pending.
  const versionApproved =
    versionRows.length > 0 && versionRows.every((f) => f.approved);

  const orderedIds = useMemo(() => {
    // `internalOrder` is the user's local override after a drag-and-drop.
    // It only applies to the rows it describes — if the rows prop changes
    // (version switch, row delete, row create) the override must fall
    // back to the server order. Without this guard, ids from the previous
    // version linger in `orderedIds`, `rowById.get(id)` returns undefined,
    // and the new version renders empty.
    if (internalOrder != null) {
      const rowIds = new Set(rows.map((r) => r.id));
      const isPermutation =
        internalOrder.length === rows.length &&
        internalOrder.every((id) => rowIds.has(id));
      if (isPermutation) return internalOrder;
    }
    return rows.map((r) => r.id);
  }, [rows, internalOrder]);

  // Map id -> row so render order is driven by orderedIds, but we still
  // pass the full row object down to DraggableRow.
  const rowById = useMemo(() => {
    const m = new Map<number, CrfForm>();
    for (const r of rows) m.set(r.id, r);
    return m;
  }, [rows]);

  // Map form.code -> mission so the cell does an O(1) lookup per row.
  const missionByFormCode = useMemo(() => {
    const m = new Map<string, MissionViewResponse>();
    for (const mission of missions) m.set(mission.missionCode, mission);
    return m;
  }, [missions]);

  // Show the drag indicator only when there's something to drag into.
  // With a single row there's no drop target, so the cell renders empty.
  const showHandle = orderedIds.length >= 2;

  // Leader gate: hide the icon entirely while loading (`null`) and for
  // non-leaders (`false`). Server-side enforcement is the authority;
  // this just controls the UI affordance.
  const canAssign = isLeader === true;

  return (
    <DragDropProvider
      onDragEnd={(event) => {
        const next = applyReorder(orderedIds, event);
        if (next == null) return;
        setInternalOrder(next);
        onReorder(next);
      }}
    >
      <TableContainer component={Paper} sx={{ maxHeight: "calc(100vh - 120px)" }} >
        <Table size="small" stickyHeader >
          <TableHead>
            <TableRow>
              <TableCell sx={{ width: 40 }} />
              <TableCell>{t("crf.table.column.code")}</TableCell>
              <TableCell>{t("crf.table.column.name")}</TableCell>
              <TableCell>{t("crf.table.column.assignee")}</TableCell>
              <TableCell>
                <Box sx={{ display: "flex", alignItems: "center", gap: 0.5 }}>
                  {t("crf.table.column.status")}
                  {versionApproved ? (
                    <VerifiedIcon
                      fontSize="small"
                      color="success"
                      data-testid="crf-form-table-status-approved"
                    />
                  ) : (
                    <PendingActionsIcon
                      fontSize="small"
                      color="warning"
                      data-testid="crf-form-table-status-pending"
                    />
                  )}
                </Box>
              </TableCell>
              <TableCell align="right">
                {canAssign && (
                  <Tooltip title={t("crf.table.action.addForm")}>
                    <IconButton
                      size="small"
                      aria-label={t("crf.table.action.addForm")}
                      onClick={onAdd}
                    >
                      <AddIcon />
                    </IconButton>
                  </Tooltip>
                )}
                <Tooltip title={t("crf.table.action.filter")}>
                  <IconButton
                    size="small"
                    aria-label={t("crf.table.action.filter")}
                    onClick={onFilter}
                    disabled={!canAddFilter}
                  >
                    <FilterListIcon />
                  </IconButton>
                </Tooltip>
              </TableCell>
            </TableRow>
          </TableHead>
          <TableBody>
            {rows.length === 0 && !loading && !error && (
              <TableRow>
                <TableCell colSpan={6} align="center">
                  <Box sx={{ py: 3, color: "text.secondary" }}>
                    {t("common.noData")}
                  </Box>
                </TableCell>
              </TableRow>
            )}
            {orderedIds.map((id) => {
              const row = rowById.get(id);
              if (!row) return null;
              return (
                <DraggableRow
                  key={row.id}
                  row={row}
                  mission={missionByFormCode.get(row.code)}
                  showHandle={showHandle}
                  canAssign={canAssign}
                  resolveName={resolveName}
                  onAssignTakers={onAssignTakers}
                  onEdit={onEdit}
                  onDelete={onDelete}
                  onOpenDetail={onOpenDetail}
                />
              );
            })}
          </TableBody>
        </Table>
      </TableContainer>
    </DragDropProvider>
  );
}