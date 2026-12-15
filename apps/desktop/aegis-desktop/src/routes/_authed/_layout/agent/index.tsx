import { createFileRoute } from "@tanstack/react-router";

import { AgentConfigurationPage } from "../../../../features/agent/pages/AgentConfigurationPage";

export const Route = createFileRoute("/_authed/_layout/agent/")({
  component: AgentConfigurationPage,
});
