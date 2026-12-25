import { useCallback, useMemo, useState } from "react";
import { useNavigate } from "@tanstack/react-router";

import type { MissionKind } from "../../../shared/api";

import { useIsProjectLeader } from "./leader";
import { useBatchCreateMissions, useListMissionsByProject } from "./missions";

/**
 * The handover from a list page to the mission assignment page.
 *
 * A mission is named by its project, its kind and its code, and the
 * code of a piece of work — a CRF form's code, a project SDTM domain's
 * code — is the code of the mission about it. So a piece of work with
 * no mission is work that cannot be staffed, and arriving at the
 * mission assignment page without it would show a list missing part of
 * the project.
 *
 * The handover therefore makes the missions that are missing, in one
 * batch, and then goes to the page. The batch is atomic: a code that
 * is already taken fails the whole batch and none of them is made.
 *
 * Only a leader may make a mission, so only a leader makes them: a
 * member who is not one is taken straight to the page, and sees the
 * missions that exist.
 */
export function useMissionAssignmentHandover({
  projectCode,
  kind,
  codes,
  codesLoading,
}: {
  projectCode: string;
  kind: MissionKind;
  /** The codes of the project's work — a form's code, a domain's code. */
  codes: string[];
  /** Whether those codes are still being read. */
  codesLoading: boolean;
}) {
  const navigate = useNavigate();

  // The missions are the project's, and making one is a leader's call:
  // the server refuses it to anybody who does not lead the project.
  const isLeader = useIsProjectLeader(projectCode);
  const canManage = isLeader === true;

  // The project's missions — the desktop's only account of the codes
  // that are already taken.
  const missionsQuery = useListMissionsByProject(projectCode, kind);
  // Held at a stable identity: `?? []` would mint a fresh array on
  // every render while the query is pending, which would invalidate the
  // caller's memos on every render too.
  const missions = useMemo(
    () => missionsQuery.data ?? [],
    [missionsQuery.data],
  );

  const createMissions = useBatchCreateMissions(projectCode, kind);
  const [creating, setCreating] = useState(false);

  /**
   * Whether the codes that are already taken are known.
   *
   * The missions have not been read yet, so the codes they account for
   * are not known — and a code that is already taken fails the whole
   * batch.
   */
  const takenAreKnown = missionsQuery.data !== undefined;

  /**
   * Go to the project's mission assignments — where the staffing is.
   */
  const goToThePage = useCallback(() => {
    navigate({
      to: "/project/$projectCode/missions/$missionKind",
      params: { projectCode, missionKind: kind },
    });
  }, [navigate, projectCode, kind]);

  /**
   * Make the missions that are missing, and then go to the page.
   */
  const handover = useCallback(() => {
    if (!canManage) {
      goToThePage();
      return;
    }
    const taken = new Set(missions.map((mission) => mission.missionCode));
    const missing = codes.filter((code) => !taken.has(code));
    if (missing.length === 0) {
      goToThePage();
      return;
    }
    setCreating(true);
    createMissions.mutate(missing, {
      onSuccess: () => {
        setCreating(false);
        goToThePage();
      },
    });
  }, [canManage, missions, codes, createMissions, goToThePage]);

  return {
    /** The project's missions of the kind. */
    missions,
    /**
     * Whether the entry may be pressed.
     *
     * A member goes straight to the page and needs nothing read first,
     * so the entry is theirs from the start. A leader makes the missing
     * missions, and cannot do that until the codes that are already
     * taken are known — a code that is already taken fails the whole
     * batch, and the reader would be told the batch was refused for a
     * reason that is not true.
     */
    ready: !canManage || (takenAreKnown && !codesLoading),
    /** The missions are being made. */
    creating,
    /** What went wrong, if something did. */
    error: createMissions.error ?? null,
    /** Close the dialog that says the missions are being made. */
    closeCreating: () => setCreating(false),
    /** The handover itself. */
    handover,
  };
}
