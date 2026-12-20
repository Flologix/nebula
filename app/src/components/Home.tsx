import { useState } from "react";
import { type Away, type ChatRecord, type LiveChat } from "../lib/backend";
import { harnessTitle } from "../lib/harness";
import { ago } from "../lib/format";
import { type Need, type Place, chatTone, greeting, homeChats as sortHome, lastActive } from "../lib/places";
import { awayText } from "./Activity";
import { Inbox } from "./Inbox";
import { ToneMarv } from "./Martian";

/**
 * Kernel #53, Home: what needs you (approvals waiting in any chat, grants paused at their cap or held, budgets reached),
 * each with Open, the Home chats (a chat for anything on this computer, in the home folder), and your recent chats in
 * every folder, with "while you were away" in one line (runtime-kernel §20.3: the kernel's counts, never a message's
 * words). The kernel's own log stays out of it: names and hops were the machine's view, not the person's.
 * Live chats (home or folder) lead the list under "Live now", so a running chat is one click away; the rest are
 * ordered by when they were last active, not when they started.
 */
export function Home({
  needs,
  running,
  todayUsd,
  capUsd,
  away,
  onOpenChat,
  onPlace,
  homeChats,
  recent,
  live,
  touched,
  onNewHomeChat,
  onAsk,
  allChats,
  home: homeDir,
}: {
  needs: Need[];
  running: number;
  todayUsd: number | null;
  /** The everything budget, when set. */
  capUsd: number | null;
  away: Away | null;
  onOpenChat: (id: string) => void;
  onPlace: (place: Place) => void;
  /** The chats in the home folder, any order. */
  homeChats: ChatRecord[];
  /** The chats in folders, any order: the newest are shown. */
  recent: ChatRecord[];
  live: LiveChat[];
  /** When each chat was last seen working or opened, in seconds (App keeps it). */
  touched: Record<string, number>;
  /** A new Home chat (its draft, in Folders). */
  onNewHomeChat: () => void;
  /** A new Home chat with Marv, asked this. */
  onAsk: (text: string) => void;
  /** Every chat, full records (the inbox's). */
  allChats: ChatRecord[];
  /** The home folder. */
  home: string;
}) {
  const [question, setQuestion] = useState("");
  const summary = [`${running} running`, `${needs.length} need${needs.length === 1 ? "s" : ""} you`];
  if (todayUsd !== null) summary.push(`today $${todayUsd.toFixed(2)}${capUsd !== null ? ` of $${capUsd.toFixed(2)}` : ""}`);
  const folderOf = (c: ChatRecord) => c.folder.split(/[\\/]/).filter(Boolean).pop() ?? c.folder;
  const folders = sortHome(recent, live, touched);
  const home = sortHome(homeChats, live, touched);
  const liveNow = sortHome([...home.live, ...folders.live], live, touched).live;
  const shown = folders.recent.slice(0, 8);
  const row = (c: ChatRecord, where: string) => {
    const { tone, word } = chatTone(live.find((l) => l.id === c.id));
    return (
      <button key={c.id} className="chat-row" onClick={() => onOpenChat(c.id)} title={word}>
        <ToneMarv tone={tone} />
        <span className="title">{c.title}</span>
        <span className="faint small">
          {where ? `${where} · ` : ""}
          {tone === "off" || tone === "sleeping" ? ago(lastActive(c, touched)) : word}
        </span>
      </button>
    );
  };
  const whereOf = (c: ChatRecord) => (homeChats.includes(c) ? "Home" : `${folderOf(c)} · ${harnessTitle(c.harness)}`);

  return (
    <main className="place home" aria-label="Home">
      <div className="place-col">
        <div>
          <h1 className="place-title">{greeting(new Date().getHours())}</h1>
          <span className="place-meta">{summary.join(" · ")}</span>
        </div>
        <section className="home-ask">
          {/* A real field: the row was one button, and what the Mac test typed into it was lost (2026-12-10). */}
          <form
            className="home-ask-box"
            onSubmit={(e) => {
              e.preventDefault();
              const text = question.trim();
              if (!text) return onNewHomeChat();
              setQuestion("");
              onAsk(text);
            }}
          >
            <input
              className="home-ask-input"
              value={question}
              onChange={(e) => setQuestion(e.target.value)}
              placeholder="Ask Marv anything on this computer…"
              aria-label="Ask Marv anything on this computer"
              title="A chat with Marv in your home folder: anything on this computer"
            />
            <button type="submit" className="btn primary">
              {question.trim() ? "Ask" : "New chat"}
            </button>
          </form>
          {home.recent.length > 0 && <div className="home-recent">{home.recent.slice(0, 5).map((c) => row(c, ""))}</div>}
        </section>
        <Inbox chats={allChats} touched={touched} home={homeDir} onChat={onOpenChat} />
        {liveNow.length > 0 && (
          <section>
            <h2 className="place-h">Live now</h2>
            <div className="home-recent">{liveNow.map((c) => row(c, whereOf(c)))}</div>
          </section>
        )}
        <section>
          <h2 className="place-h needs">Needs you</h2>
          {needs.length === 0 && <p className="faint place-empty">Nothing needs you.</p>}
          {needs.map((n) => (
            <div key={n.key} className="place-row">
              <span className="grow">
                <b>{n.title}</b> <span className="muted">{n.what}</span>
              </span>
              <button className="btn" onClick={() => (n.chat ? onOpenChat(n.chat) : n.place && onPlace(n.place))}>
                Open
              </button>
            </div>
          ))}
        </section>
        <section>
          <h2 className="place-h">{away ? "While you were away" : "Recent chats"}</h2>
          {away && <p className="away-sum">{awayText(away)}</p>}
          {shown.length === 0 && folders.live.length === 0 && <p className="faint place-empty">No chats in your folders yet.</p>}
          <div className="home-recent">{shown.map((c) => row(c, whereOf(c)))}</div>
        </section>
      </div>
    </main>
  );
}
