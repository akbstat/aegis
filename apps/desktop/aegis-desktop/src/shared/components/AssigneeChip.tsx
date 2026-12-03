import { Chip } from "@aegis/ui/mui";

import type { MissionRole } from "../api";

/**
 * Outlined chip showing one mission assignee.
 *
 * The chip carries the assignee's display name; the role is
 * communicated by the chip's border style. Both chips are outlined.
 * QC uses a dashed border; DEV keeps the default (solid).
 *
 * Shared by every surface that renders assignees — the CRF form table
 * and the project SDTM domain table — so the two stay visually
 * identical.
 */
export function AssigneeChip({
  role,
  name,
}: {
  role: MissionRole;
  name: string;
}) {
  const isQc = role === "qc";
  return (
    <Chip
      size="small"
      label={name}
      variant="outlined"
      color="primary"
      sx={isQc ? { borderStyle: "dashed" } : undefined}
    />
  );
}
