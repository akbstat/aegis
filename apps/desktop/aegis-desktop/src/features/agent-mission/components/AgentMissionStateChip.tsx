import { Chip } from "@aegis/ui/mui";
import { useI18n, type TranslationKey } from "@aegis/ui/i18n";

import type { AgentMissionState } from "../../../shared/api";

/**
 * The label each state carries.
 *
 * The catalogue is reached through a map rather than through a key built
 * at runtime, so the translator sees every key.
 */
const STATE_LABEL: Record<AgentMissionState, TranslationKey> = {
  notStarted: "agentMission.state.notStarted",
  queued: "agentMission.state.queued",
  running: "agentMission.state.running",
  done: "agentMission.state.done",
  failed: "agentMission.state.failed",
};

/**
 * The chip that says how a mission's work stands.
 *
 * A mission the agent has finished and a mission it could not finish are
 * told apart by colour as well as by wording: the user must not mistake
 * a failure for work they can rely on.
 */
export function AgentMissionStateChip({ state }: { state: AgentMissionState }) {
  const { t } = useI18n();
  const color =
    state === "failed"
      ? "error"
      : state === "done"
        ? "success"
        : state === "running" || state === "queued"
          ? "info"
          : "default";
  return (
    <Chip size="small" color={color} label={t(STATE_LABEL[state])} />
  );
}
