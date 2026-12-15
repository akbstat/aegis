import React from "react";
import { Outlet, useNavigate } from "@tanstack/react-router";
import { Box } from "@aegis/ui/mui";
import { Sidebar, type MenuItem, type SidebarProps } from "@aegis/ui";
import {
  AccountTree as AccountTreeIcon,
  AdminPanelSettings as AdminPanelSettingsIcon,
  Bookmark as BookmarkIcon,
  Build as BuildIcon,
  Description as DescriptionIcon,
  Home as HomeIcon,
  Key as KeyIcon,
  LibraryBooks as LibraryBooksIcon,
  People as PeopleIcon,
  Psychology as PsychologyIcon,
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
const AgentConfigurationsMenuIcon = () => <SmartToyIcon />;
const AgentCredentialsMenuIcon = () => <KeyIcon />;
const AgentCustomAgentsMenuIcon = () => <PsychologyIcon />;
const AgentToolsMenuIcon = () => <BuildIcon />;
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
    ],
  };

  // The agent's records have a section of their own: a group of three
  // entries, and a hub of its own that the section's own row opens.
  const agentEntry: MenuItem = {
    link: "/agent",
    title: t("nav.agentConfigurations"),
    icon: AgentConfigurationsMenuIcon,
    navigates: true,
    subMenu: [
      {
        link: "/agent/credentials",
        title: t("nav.agentConfigurations.credentials"),
        icon: AgentCredentialsMenuIcon,
      },
      {
        link: "/agent/custom-agents",
        title: t("nav.agentConfigurations.customAgents"),
        icon: AgentCustomAgentsMenuIcon,
      },
      {
        link: "/agent/tools",
        title: t("nav.agentConfigurations.tools"),
        icon: AgentToolsMenuIcon,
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
        managementEntry, // Management (submenu: Users)
        agentEntry, // Agent Configurations (submenu: the three entries)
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
    expandLabel: t("sidebar.expand"),
    collapseLabel: t("sidebar.collapse"),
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
