import { CircularProgress, Tooltip } from "@aegis/ui/mui";
import {
  CheckCircleOutlined,
  ErrorOutlined,
  HourglassEmptyOutlined,
  RadioButtonUncheckedOutlined,
  type SvgIconComponent,
} from "@aegis/ui/icons";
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
 * The shape each state carries.
 *
 * The state is told by a shape rather than by a word: the row carries the
 * mission's code and the state of its work, and nothing else. A mission
 * the agent has finished and a mission it could not finish are told apart
 * by their shapes as well as by their colour — the user must not mistake
 * a failure for work they can rely on.
 */
const STATE_SHAPE: Record<
  Exclude<AgentMissionState, "running">,
  SvgIconComponent
> = {
  notStarted: RadioButtonUncheckedOutlined,
  queued: HourglassEmptyOutlined,
  done: CheckCircleOutlined,
  failed: ErrorOutlined,
};

/**
 * The indicator that says how a mission's work stands.
 *
 * The shape tells the state, and the tooltip and the accessible name
 * tell it in words to anyone who cannot read the shape — a sighted
 * reader on hover, and a screen reader always.
 *
 * The mission the agent is working on is told by a spinner rather than by
 * a shape: it is the one state that is still moving.
 */
export function AgentMissionStateIndicator({
  state,
}: {
  state: AgentMissionState;
}) {
  const { t } = useI18n();
  const label = t(STATE_LABEL[state]);

  if (state === "running") {
    return (
      <Tooltip title={label}>
        <CircularProgress size={20} aria-label={label} />
      </Tooltip>
    );
  }

  const Shape = STATE_SHAPE[state];
  return (
    <Tooltip title={label}>
      <Shape
        fontSize="small"
        // The shape is not a decoration: it is the state, and it says
        // what it is to anyone who cannot see it.
        aria-hidden={false}
        role="img"
        aria-label={label}
        // The failure is red, and the others are grey: the user must
        // not mistake a failure for work they can rely on.
        sx={{ color: state === "failed" ? "error.main" : "text.secondary" }}
      />
    </Tooltip>
  );
}
