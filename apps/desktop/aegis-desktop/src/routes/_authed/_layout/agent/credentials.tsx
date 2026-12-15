import { createFileRoute } from "@tanstack/react-router";

import { AgentCredentialListPage } from "../../../../features/agent/pages/AgentCredentialListPage";

export const Route = createFileRoute("/_authed/_layout/agent/credentials")({
  component: AgentCredentialListPage,
});
