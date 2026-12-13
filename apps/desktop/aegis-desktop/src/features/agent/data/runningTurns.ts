import { Channel } from "@tauri-apps/api/core";

import {
  api,
  type AgentSubscriptionEvent,
  type RunningTurnView,
} from "../../../shared/api";

// The turns that are running, and what they have said so far.
//
// The store lives outside React, and it outlives the chat that opened
// it: a reply that is running belongs to the desktop, not to the view
// that happens to be showing it. The user may look away — at another
// conversation, at another page — and the reply carries on without
// them.
//
// The desktop is the one account of a running reply. It holds what the
// model has produced, and this store is what it says; there is no
// second account kept here.

class RunningTurns {
  private turns = new Map<string, RunningTurnView>();
  private listeners = new Set<() => void>();
  private opened = false;

  /**
   * The turns that are running, as they stand.
   */
  running(): RunningTurnView[] {
    return Array.from(this.turns.values());
  }

  /**
   * The reply that is still arriving in a conversation, if there is one.
   *
   * A reply that is running comes first: a conversation that has one is
   * being answered now, whatever else it said before.
   */
  in(conversationId: string): RunningTurnView | undefined {
    return runningTurnIn(this.running(), conversationId);
  }

  /**
   * Listen for the running turns moving.
   *
   * The subscription to the desktop is opened once, and it outlives the
   * listener: the reply does not stop arriving because the view that
   * was watching it has gone.
   */
  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    this.open();
    return () => {
      this.listeners.delete(listener);
    };
  }

  /**
   * Open the subscription to the desktop.
   */
  private open(): void {
    if (this.opened) return;
    this.opened = true;
    const channel = new Channel<AgentSubscriptionEvent>((event) =>
      this.apply(event),
    );
    void api.subscribeAgentTurns(channel).catch(() => undefined);
  }

  /**
   * Take what the desktop said.
   *
   * A snapshot is the whole of what is running, so it replaces what is
   * known. An update is one turn as it stands, so it replaces that one.
   */
  private apply(event: AgentSubscriptionEvent): void {
    if (event.type === "snapshot") {
      this.turns = new Map(
        event.turns.map((turn) => [turn.turnId, turn]),
      );
    } else {
      this.turns.set(event.turnId, event);
    }
    for (const listener of this.listeners) listener();
  }
}

/**
 * The reply in a conversation, if there is one.
 *
 * A reply that is running comes first: a conversation that has one is
 * being answered now, whatever else it said before. A reply that has
 * ended is still the conversation's last word, so it is offered too.
 */
export function runningTurnIn(
  turns: readonly RunningTurnView[],
  conversationId: string,
): RunningTurnView | undefined {
  const forConversation = turns.filter(
    (turn) => turn.conversationId === conversationId,
  );
  return (
    forConversation.find((turn) => turn.status === "streaming") ??
    forConversation[forConversation.length - 1]
  );
}

/** The turns that are running. */
export const runningTurns = new RunningTurns();
