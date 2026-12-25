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
  AssignmentInd as AssignmentIndIcon,
} from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";

/**
 * IconButton that opens a floating menu of the project's SDTM helper
 * pages.
 *
 * Today the menu has a single entry: the mission assignment page —
 * where the project's SDTM missions and their people live. New helper
 * entries land here as the feature grows.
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
export function ProjectSdtmToolsMenu({
  onMissionAssignment,
  missionAssignmentReady = true,
}: {
  onMissionAssignment: () => void;
  missionAssignmentReady?: boolean;
}) {
  const { t } = useI18n();
  const [anchorEl, setAnchorEl] = useState<HTMLElement | null>(null);
  const open = Boolean(anchorEl);

  return (
    <>
      <Tooltip title={t("projectSdtm.toolbar.toolsMenuHint")}>
        <IconButton
          aria-label={t("projectSdtm.toolbar.toolsMenuHint")}
          aria-controls={open ? "project-sdtm-tools-menu" : undefined}
          aria-haspopup="true"
          aria-expanded={open ? "true" : undefined}
          onClick={(event) => setAnchorEl(event.currentTarget)}
          size="small"
        >
          <WidgetsIcon />
        </IconButton>
      </Tooltip>
      <Menu
        id="project-sdtm-tools-menu"
        anchorEl={anchorEl}
        open={open}
        onClose={() => setAnchorEl(null)}
        slotProps={{ paper: { sx: { minWidth: 200 } } }}
      >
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
          <ListItemText>{t("projectSdtm.toolbar.missionAssignment")}</ListItemText>
        </MenuItem>
      </Menu>
    </>
  );
}
