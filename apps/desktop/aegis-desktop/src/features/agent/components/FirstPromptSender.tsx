import {
  createContext,
  forwardRef,
  useContext,
  useEffect,
  useRef,
  type CSSProperties,
  type ReactNode,
} from "react";
import { useChat } from "@aegis/ui/chat/core";

/**
 * The prompt the chat sends for itself.
 *
 * The context carries it from the chat surface — which is outside the
 * runtime — to the sender, which is inside it. The sender has to be
 * inside: it sends through the runtime's own action, so that the thread
 * is the runtime's bookkeeping and the reply is the one the runtime
 * keeps.
 */
const FirstPromptContext = createContext<string | undefined>(undefined);

/** The prompt the chat sends for itself. */
export const FirstPromptProvider = FirstPromptContext.Provider;

/**
 * Sends the chat's first prompt, once, when the chat opens.
 *
 * A page that wants the agent to begin the work says what it wants
 * said, and the chat sends it as the turn's user message. A page that
 * names a conversation is continuing one, so it says nothing and the
 * prompt is not sent.
 */
export function FirstPromptSender() {
  const prompt = useContext(FirstPromptContext);
  const { sendMessage } = useChat();
  const sent = useRef(false);

  useEffect(() => {
    if (prompt === undefined) return;
    // Once is once: the prompt starts the work, and the work is the
    // agent's to carry on from.
    if (sent.current) return;
    sent.current = true;
    void sendMessage({
      id: crypto.randomUUID(),
      parts: [{ type: "text", text: prompt }],
    });
  }, [prompt, sendMessage]);

  return null;
}

/**
 * The chat's thread pane, with the first prompt's sender in it.
 *
 * The pane is the runtime's own — its layout, its scrolling, the thread
 * and the composer inside it. The sender is added beside them, so that
 * the prompt goes out through the runtime rather than around it.
 */
export const ChatThreadPane = forwardRef(function ChatThreadPane(
  props: {
    children?: ReactNode;
    className?: string;
    style?: CSSProperties;
  },
  ref: React.Ref<HTMLDivElement>,
) {
  return (
    <div ref={ref} className={props.className} style={props.style}>
      {props.children}
      <FirstPromptSender />
    </div>
  );
});
