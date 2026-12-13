import { createFileRoute } from "@tanstack/react-router";
import { HomePage } from "../../../features/home/pages/HomePage";

/**
 * The conversation the chat is showing is named by the address, so that
 * the user comes back to the conversation they left — and so that a
 * conversation can be linked to.
 */
export const homeSearch = (raw: Record<string, unknown>): {
  conversation?: string;
} => ({
  conversation:
    typeof raw.conversation === "string" && raw.conversation !== ""
      ? raw.conversation
      : undefined,
});

export const Route = createFileRoute("/_authed/_layout/")({
  validateSearch: homeSearch,
  component: HomePage,
});
