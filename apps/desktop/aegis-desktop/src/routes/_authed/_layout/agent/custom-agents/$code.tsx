import { createFileRoute } from "@tanstack/react-router";

import { CustomAgentEditPage } from "../../../../../features/agent/pages/CustomAgentEditPage";

export const Route = createFileRoute(
  "/_authed/_layout/agent/custom-agents/$code",
)({
  // The code is the custom agent's only identity, and it is what the
  // route carries.
  component: () => (
    <CustomAgentEditPage mode="edit" code={Route.useParams().code} />
  ),
});
