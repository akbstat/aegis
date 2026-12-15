import { useNavigate } from "@tanstack/react-router";
import { Box, Typography } from "@aegis/ui/mui";
import {
  Key as KeyIcon,
  Psychology as PsychologyIcon,
  Build as BuildIcon,
} from "@aegis/ui/icons";
import { useI18n } from "@aegis/ui/i18n";

import { AgentConfigurationCards } from "../components";
import {
  useListCredentials,
  useListCustomAgents,
  useListRegisteredTools,
} from "../data";

/**
 * The agent section's hub: the three entries the application holds
 * about the agent, each with a count of what exists and a way in.
 *
 * Who may reach the page is decided by the route guard at
 * `/_authed/_layout/agent`, so by the time this component mounts the
 * caller is already `root` or `admin`.
 */
export function AgentConfigurationPage() {
  const { t } = useI18n();
  const navigate = useNavigate();

  const credentials = useListCredentials();
  const customAgents = useListCustomAgents();
  const registeredTools = useListRegisteredTools();

  const entries = [
    {
      to: "/agent/credentials",
      title: t("agent.configuration.credentials.title"),
      description: t("agent.configuration.credentials.description"),
      icon: KeyIcon,
      count: credentials.data?.length,
    },
    {
      to: "/agent/custom-agents",
      title: t("agent.configuration.customAgents.title"),
      description: t("agent.configuration.customAgents.description"),
      icon: PsychologyIcon,
      count: customAgents.data?.length,
    },
    {
      to: "/agent/tools",
      title: t("agent.configuration.tools.title"),
      description: t("agent.configuration.tools.description"),
      icon: BuildIcon,
      count: registeredTools.data?.length,
    },
  ];

  return (
    <Box sx={{ p: 4, display: "flex", flexDirection: "column", gap: 2 }}>
      <Typography variant="h5">{t("agent.configuration.title")}</Typography>
      <AgentConfigurationCards
        entries={entries}
        onOpen={(to) => navigate({ to })}
      />
    </Box>
  );
}
