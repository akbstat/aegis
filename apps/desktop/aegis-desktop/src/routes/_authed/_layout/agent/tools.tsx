import { createFileRoute } from "@tanstack/react-router";

import { RegisteredToolListPage } from "../../../../features/agent/pages/RegisteredToolListPage";

export const Route = createFileRoute("/_authed/_layout/agent/tools")({
  component: RegisteredToolListPage,
});
