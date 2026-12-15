import type { ComponentType } from "react";
import {
  Box,
  Card,
  CardActionArea,
  CardContent,
  Chip,
  Typography,
} from "@aegis/ui/mui";

/** One entry the application holds about the agent. */
export interface AgentConfigurationEntry {
  /** The route the entry opens. */
  to: string;
  title: string;
  /** One line saying what the entry is. */
  description: string;
  icon: ComponentType;
  /** How many records the entry holds, when the count is known. */
  count: number | undefined;
}

export interface AgentConfigurationCardsProps {
  entries: AgentConfigurationEntry[];
  onOpen: (to: string) => void;
}

/**
 * The hub's cards: one per entry the application holds about the agent,
 * each carrying what it is and how much of it there is.
 */
export function AgentConfigurationCards({
  entries,
  onOpen,
}: AgentConfigurationCardsProps) {
  return (
    <Box
      sx={{
        display: "grid",
        gap: 2,
        gridTemplateColumns: "repeat(auto-fill, minmax(280px, 1fr))",
      }}
    >
      {entries.map((entry) => {
        const Icon = entry.icon;
        return (
          <Card key={entry.to} variant="outlined">
            <CardActionArea onClick={() => onOpen(entry.to)}>
              <CardContent>
                <Box sx={{ display: "flex", alignItems: "center", gap: 1 }}>
                  <Icon />
                  <Typography variant="h6">{entry.title}</Typography>
                  {entry.count !== undefined && (
                    <Chip size="small" label={entry.count} />
                  )}
                </Box>
                <Typography variant="body2" color="text.secondary" sx={{ mt: 1 }}>
                  {entry.description}
                </Typography>
              </CardContent>
            </CardActionArea>
          </Card>
        );
      })}
    </Box>
  );
}
