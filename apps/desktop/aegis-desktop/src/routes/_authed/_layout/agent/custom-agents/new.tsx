import { createFileRoute } from "@tanstack/react-router";

import { CustomAgentEditPage } from "../../../../../features/agent/pages/CustomAgentEditPage";

export const Route = createFileRoute("/_authed/_layout/agent/custom-agents/new")({
  component: () => <CustomAgentEditPage mode="create" />,
});
