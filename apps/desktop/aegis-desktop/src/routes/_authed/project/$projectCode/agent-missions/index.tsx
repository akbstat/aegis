import { createFileRoute } from "@tanstack/react-router";

import { AgentMissionPage } from "../../../../../features/agent-mission";

export const Route = createFileRoute(
  "/_authed/project/$projectCode/agent-missions/",
)({
  component: AgentMissionPage,
});
