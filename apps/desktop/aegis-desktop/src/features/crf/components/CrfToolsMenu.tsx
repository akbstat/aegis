import { useState } from "react";
import {
  IconButton,
  ListItemIcon,
  ListItemText,
  Menu,
  MenuItem,
  Tooltip,
} from "@aegis/ui/mui";
import {
  Widgets as WidgetsIcon,
  Search as SearchIcon,
  AssignmentInd as AssignmentIndIcon,
} from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";
import { useNavigate } from "@tanstack/react-router";

/**
 * IconButton that opens a floating menu of CRF helper pages (a
 * "tools" / "utilities" menu). Today the menu has two entries: the
 * CRF Global Search page for the current project, and the mission
 * assignment page — where the project's CRF missions and their people
 * live. New helper entries land here as the feature grows. Used in
 * the form-list toolbar and the detail page header — the global-search
 * page itself renders no second copy of this control.
 *
 * `versionId` is optional; when present the menu forwards it as
 * `?versionId=` so the search page opens on the same version the
 * user was browsing. Omitting it is safe (the search page shows
 * its empty-input hint).
 *
 * `onMissionAssignment` is the page's own business — making the
 * missions that are missing is the page's business, not the menu's —
 * so the menu takes the way there and calls it.
 *
 * `missionAssignmentReady` says whether the page may go there yet: the
 * entry is not offered while the codes that are already taken are still
 * being read, because a code that is already taken fails the whole
 * batch the page makes on the way there.
 */
export function CrfToolsMenu({
  projectCode,
  versionId,
  onMissionAssignment,
  missionAssignmentReady = true,
}: {
  projectCode: string;
  versionId?: number | null;
  onMissionAssignment?: () => void;
  missionAssignmentReady?: boolean;
}) {
  const { t } = useI18n();
  const navigate = useNavigate();
  const [anchorEl, setAnchorEl] = useState<HTMLElement | null>(null);
  const open = Boolean(anchorEl);

  return (
    <>
      <Tooltip title={t("crf.toolbar.toolsMenuHint")}>
        <IconButton
          aria-label={t("crf.toolbar.toolsMenuHint")}
          aria-controls={open ? "crf-tools-menu" : undefined}
          aria-haspopup="true"
          aria-expanded={open ? "true" : undefined}
          onClick={(e) => setAnchorEl(e.currentTarget)}
          size="small"
        >
          <WidgetsIcon />
        </IconButton>
      </Tooltip>
      <Menu
        id="crf-tools-menu"
        anchorEl={anchorEl}
        open={open}
        onClose={() => setAnchorEl(null)}
        slotProps={{ paper: { sx: { minWidth: 200 } } }}
      >
        <MenuItem
          onClick={() => {
            setAnchorEl(null);
            navigate({
              to: "/project/$projectCode/crf/search",
              params: { projectCode },
              search: versionId != null ? { versionId } : undefined,
            });
          }}
        >
          <ListItemIcon>
            <SearchIcon fontSize="small" />
          </ListItemIcon>
          <ListItemText>{t("crf.toolbar.globalSearch")}</ListItemText>
        </MenuItem>
        {onMissionAssignment && (
          <MenuItem
            disabled={!missionAssignmentReady}
            onClick={() => {
              setAnchorEl(null);
              onMissionAssignment();
            }}
          >
            <ListItemIcon>
              <AssignmentIndIcon fontSize="small" />
            </ListItemIcon>
            <ListItemText>{t("crf.toolbar.missionAssignment")}</ListItemText>
          </MenuItem>
        )}
      </Menu>
    </>
  );
}