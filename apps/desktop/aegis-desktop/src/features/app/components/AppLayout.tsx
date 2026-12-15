import React from "react";
import { Outlet, useNavigate } from "@tanstack/react-router";
import { Box } from "@aegis/ui/mui";
import { Sidebar, type MenuItem, type SidebarProps } from "@aegis/ui";
import {
  AccountTree as AccountTreeIcon,
  AdminPanelSettings as AdminPanelSettingsIcon,
  Bookmark as BookmarkIcon,
  Description as DescriptionIcon,
  Home as HomeIcon,
  LibraryBooks as LibraryBooksIcon,
  People as PeopleIcon,
  Settings as SettingsIcon,
  SmartToy as SmartToyIcon,
  Workspaces as WorkspacesIcon,
} from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";
import { useCurrentUser } from "../../auth";
import { UserFooter } from "../../auth/components/UserFooter";
import { UpdateReadyDialog } from "../../updater";

const HomeMenuIcon = () => <HomeIcon />;
const ProjectsMenuIcon = () => <WorkspacesIcon />;
const SettingsMenuIcon = () => <SettingsIcon />;
const ManagementMenuIcon = () => <AdminPanelSettingsIcon />;
const UsersMenuIcon = () => <PeopleIcon />;
const AgentMenuIcon = () => <SmartToyIcon />;
const KnowledgeBaseMenuIcon = () => <LibraryBooksIcon />;
const MetadataMenuIcon = () => <DescriptionIcon />;
const TemplatesMenuIcon = () => <AccountTreeIcon />;
const ReferencesMenuIcon = () => <BookmarkIcon />;

/**
 * Authenticated app shell: the `Sidebar` plus the active child route.
 * Lives in `src/pages/` (not a route file) so TanStack Router can code-
 * split the route file cleanly. The route file imports this as the
 * component for `/_layout`.
 */
export function AppLayout() {
  const { t } = useI18n();
  const navigate = useNavigate();
  const [sidebarOpen, setSidebarOpen] = React.useState(true);
  const currentUser = useCurrentUser();

  const role = currentUser.data?.role;
  const canManage = role === "root" || role === "admin";

  // The management section holds the users and the agent's records. The
  // agent's own entry opens the hub, and the hub is the way in to the
  // three lists under it.
  const managementEntry: MenuItem = {
    link: "#management",
    title: t("nav.management"),
    icon: ManagementMenuIcon,
    subMenu: [
      {
        link: "/management/users",
        title: t("nav.management.users"),
        icon: UsersMenuIcon,
      },
      {
        link: "/agent",
        title: t("nav.agent"),
        icon: AgentMenuIcon,
      },
    ],
  };

  const metadataEntry: MenuItem = {
    link: "#metadata",
    title: t("nav.knowledgeBase"),
    icon: KnowledgeBaseMenuIcon,
    subMenu: [
      {
        link: "/metadata",
        title: t("nav.metadata"),
        icon: MetadataMenuIcon,
      },
      {
        link: "/templates",
        title: t("nav.templates"),
        icon: TemplatesMenuIcon,
      },
      {
        link: "/references",
        title: t("nav.references"),
        icon: ReferencesMenuIcon,
      },
    ],
  };

  const baseMenu: MenuItem[] = [
    { link: "/", title: t("nav.home"), icon: HomeMenuIcon },
    { link: "/projects", title: t("nav.projects"), icon: ProjectsMenuIcon },
    metadataEntry, // Knowledge Base (submenu: Metadata)
    { link: "/settings", title: t("nav.settings"), icon: SettingsMenuIcon },
  ];

  const menu: MenuItem[] = canManage
    ? [
        ...baseMenu.slice(0, 3), // Home, Projects, Knowledge Base
        managementEntry, // Management (submenu: Users, Agent)
        ...baseMenu.slice(3), // Settings
      ]
    : baseMenu;

  const sidebarProps: SidebarProps = {
    title: t("app.title"),
    menu,
    open: sidebarOpen,
    onToggle: () => setSidebarOpen((o) => !o),
    onNavigate: (link) => navigate({ to: link }),
    footer: <UserFooter sidebarOpen={sidebarOpen} />,
  };

  return (
    <Box sx={{ display: "flex", minHeight: "100vh" }}>
      <Sidebar {...sidebarProps} />
      <Box
        component="main"
        sx={{
          flexGrow: 1,
          transition: "margin 0.3s",
        }}
      >
        <UpdateReadyDialog />
        <Outlet />
      </Box>
    </Box>
  );
}
