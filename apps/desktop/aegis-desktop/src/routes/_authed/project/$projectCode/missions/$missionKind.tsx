import { createFileRoute } from "@tanstack/react-router";

import { MissionAssignmentPage } from "../../../../../features/mission";

export const Route = createFileRoute(
  "/_authed/project/$projectCode/missions/$missionKind",
)({
  component: MissionAssignmentPage,
});
