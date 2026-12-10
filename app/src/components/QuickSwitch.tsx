import { useEffect, useRef, useState } from "react";
import type { ChatRecord, LiveChat } from "../lib/backend";
import { searchChats, shortFolder } from "../lib/chatlist";
import { harnessTitle } from "../lib/harness";
import { chatTone } from "../lib/places";
import { Icon } from "./icons";
import { ToneMarv } from "./Martian";

/**
 * Ctrl+K: any chat in any folder or space, archived ones too, by typing a few words of its title, folder, agent or
 * what it did. ↑↓ pick, Enter opens (an archived chat comes back), Esc closes.
 */
export function QuickSwitch({
  chats,
  live,
  touched,
  home,
  onOpen,
  onClose,
}: {
  chats: ChatRecord[];
  live: LiveChat[];
  touched: Record<string, number>;
  /** The home folder: its chats' folder shows as "Home". */
  home?: string;
  onOpen: (chat: ChatRecord) => void;
  onClose: () => void;
}) {
  const [query, setQuery] = useState("");
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const found = searchChats(chats, query, touched, live, 50, home);
  const states = new Map(live.map((l) => [l.id, l]));
  const pick = Math.min(at, Math.max(0, found.length - 1));

  useEffect(() => {
    list.current?.querySelector(".switch-row.on")?.scrollIntoView({ block: "nearest" });
  }, [pick]);
  // Closed without picking (Esc, a click outside): focus goes back where it was, a terminal most often. Left on the
  // page, what was typed next reached nothing.
  useEffect(() => {
    const before = document.activeElement;
    return () => {
      if (before instanceof HTMLElement && before.isConnected && document.activeElement === document.body) before.focus();
    };
  }, []);

  return (
    <div className="modal switcher" onMouseDown={onClose}>
      <div className="modal-card switch-card" role="dialog" aria-label="Go to a chat" onMouseDown={(e) => e.stopPropagation()}>
        <input
          className="switch-input"
          autoFocus
          spellCheck={false}
          placeholder="Go to a chat: its name, folder, agent or what it did"
          value={query}
          onChange={(e) => (setQuery(e.target.value), setAt(0))}
          onKeyDown={(e) => {
            if (e.key === "Escape") onClose();
            else if (e.key === "Enter" && found[pick]) onOpen(found[pick]);
            else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              setAt(e.key === "ArrowDown" ? Math.min(pick + 1, found.length - 1) : Math.max(pick - 1, 0));
            }
          }}
        />
        <div className="switch-list" ref={list} role="listbox">
          {found.length === 0 && <p className="nav-empty">No chat matches “{query}”.</p>}
          {found.map((c, i) => {
            const { tone, word } = chatTone(states.get(c.id));
            return (
              <div
                key={c.id}
                role="option"
                aria-selected={i === pick}
                className={`switch-row${i === pick ? " on" : ""}`}
                onMouseMove={() => i !== pick && setAt(i)}
                onClick={() => onOpen(c)}
              >
                <span className="switch-lead">
                  <ToneMarv tone={tone} title={word} />
                </span>
                <span className="switch-text">
                  <span className="switch-title">
                    {c.pinned && <Icon name="pin" size={11} />}
                    {c.title || "untitled"}
                  </span>
                  {c.summary && <span className="switch-summary">{c.summary}</span>}
                </span>
                <span className="switch-meta">
                  {c.archived && <span className="nav-badge">archived</span>}
                  <span className="nav-badge agent">{harnessTitle(c.harness ?? null)}</span>
                  <span className="faint">{shortFolder(c.folder, home)}</span>
                </span>
              </div>
            );
          })}
        </div>
        <p className="switch-foot faint">↑↓ to pick · Enter to open · Esc to close</p>
      </div>
    </div>
  );
}
