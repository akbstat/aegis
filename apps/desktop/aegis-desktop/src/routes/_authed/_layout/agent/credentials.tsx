import { createFileRoute } from "@tanstack/react-router";

import { AgentCredentialListPage } from "../../../../features/agent";

export const Route = createFileRoute("/_authed/_layout/agent/credentials")({
  component: AgentCredentialListPage,
});
