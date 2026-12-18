import { invoke } from "@tauri-apps/api/core";
import type { Mock } from "vitest";

export type CommandHandlers = Record<
  string,
  (args?: Record<string, unknown>) => unknown
>;

/**
 * The mocked `invoke`. The importing test file must itself call
 * `vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }))` — `vi.mock`
 * is hoisted per-file and cannot be applied from a helper module.
 */
export const mockInvoke = invoke as unknown as Mock;

/**
 * Dispatch mocked Tauri commands by name rather than by call order, so a
 * test does not break when an unrelated command joins a page's startup
 * sequence. A handler that throws becomes a rejected promise, which is how
 * a genuinely failing command surfaces to the caller.
 */
export function mockCommands(handlers: CommandHandlers): void {
  mockInvoke.mockImplementation(
    (cmd: string, args?: Record<string, unknown>) => {
      const handler = handlers[cmd];
      if (!handler) {
        return Promise.reject(new Error(`unexpected tauri command: ${cmd}`));
      }
      try {
        return Promise.resolve(handler(args));
      } catch (e) {
        return Promise.reject(e);
      }
    },
  );
}

/** Build the `ApiError` shape Tauri rejects an HTTP failure with. */
export function httpError(status: number, code: string, message = "err") {
  return { kind: "http", status, code, message };
}

/**
 * The channel the desktop was handed for a command.
 *
 * The real `Channel` asks the Tauri runtime to register a callback, so
 * a test stands one in. A test that needs to drive what the desktop
 * says — a reply that is still arriving, say — reaches it through here.
 *
 * The channel is kept once it is found: the desktop opens a
 * subscription once, and the subscription outlives the view that
 * opened it, so the record of it is gone from the calls by the time
 * the next test runs.
 */
const channels = new Map<string, unknown>();

export function theChannelFor<T = never>(command: string):
  | { onmessage: (event: T) => void }
  | undefined {
  const cached = channels.get(command);
  if (cached !== undefined) {
    return cached as { onmessage: (event: T) => void };
  }
  const call = mockInvoke.mock.calls.find(([name]) => name === command);
  const args = call?.[1] as Record<string, unknown> | undefined;
  const channel = args?.channel as { onmessage: (event: T) => void } | undefined;
  if (channel !== undefined) {
    channels.set(command, channel);
  }
  return channel;
}
