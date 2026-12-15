import { createFileRoute } from "@tanstack/react-router";

import { AgentConfigurationPage } from "../../../../features/agent";

export const Route = createFileRoute("/_authed/_layout/agent/")({
  component: AgentConfigurationPage,
});
