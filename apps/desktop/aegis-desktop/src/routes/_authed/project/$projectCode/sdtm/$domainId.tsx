import { createFileRoute } from "@tanstack/react-router";

import { ProjectSdtmDomainDetailPage } from "../../../../../features/project-sdtm";

export const Route = createFileRoute(
  "/_authed/project/$projectCode/sdtm/$domainId",
)({
  validateSearch: (raw): { versionId?: number } => ({
    versionId:
      typeof raw.versionId === "string"
        ? raw.versionId === ""
          ? undefined
          : Number(raw.versionId)
        : typeof raw.versionId === "number"
          ? raw.versionId
          : undefined,
  }),
  component: ProjectSdtmDomainDetailPage,
});
