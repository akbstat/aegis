import { createFileRoute } from "@tanstack/react-router";

import { CustomAgentListPage } from "../../../../../features/agent/pages/CustomAgentListPage";

export const Route = createFileRoute("/_authed/_layout/agent/custom-agents/")({
  component: CustomAgentListPage,
});
