import { createFileRoute } from "@tanstack/react-router";

import { ProjectSdtmDomainListPage } from "../../../../../features/project-sdtm";

export const Route = createFileRoute(
  "/_authed/project/$projectCode/sdtm/",
)({
  component: ProjectSdtmDomainListPage,
});
