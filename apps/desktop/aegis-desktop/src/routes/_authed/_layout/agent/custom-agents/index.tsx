import { createFileRoute } from "@tanstack/react-router";

import { CustomAgentListPage } from "../../../../../features/agent";

export const Route = createFileRoute("/_authed/_layout/agent/custom-agents/")({
  component: CustomAgentListPage,
});
