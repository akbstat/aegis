import { createFileRoute, Outlet } from "@tanstack/react-router";

import { requireAdminOrRoot } from "../../../../shared/auth/requireAdminOrRoot";

// Pathful layout that gates every `/agent/*` route on the current
// user's role. Only `root` and `admin` may enter; everyone else is
// bounced to the home page (they're authenticated, just not authorized
// for this section).
//
// Lives under `/_authed/_layout/agent/` so the page still renders
// inside `AppLayout` (the sidebar).
export const Route = createFileRoute("/_authed/_layout/agent")({
  beforeLoad: async () => {
    await requireAdminOrRoot();
  },
  component: () => <Outlet />,
});
