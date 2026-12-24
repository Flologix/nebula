import { useEffect, useState } from "react";
import { desktop } from "./backend";
import { wirePairTarget } from "./transcript";

/** Said under a card whose Allow covers two chats from now on. */
export const PAIR_NOTE =
  "Allow lets these two chats message each other from now on, both ways, and start each other's work. Neither can approve anything for the other. End it any time in Teams › Advanced.";

/**
 * The inbox a card's Allow opens for good, when it's a chat's message to another of the person's chats; null for any
 * other card (and until that's known): its Allow is for this once.
 */
export function usePair(chatId: string | null | undefined, card: { tool?: string; scope?: string; agent?: string | null } | null): string | null {
  const to = chatId && card?.tool && card.scope ? wirePairTarget({ tool: card.tool, scope: card.scope, agent: card.agent }) : null;
  const [pair, setPair] = useState<string | null>(null);
  useEffect(() => {
    setPair(null);
    if (!chatId || !to) return;
    let live = true;
    desktop.canPairChats(chatId, to).then(
      (can) => live && setPair(can ? to : null),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [chatId, to]);
  return pair;
}
