import { useCallback, useEffect, useMemo, useState } from "react";
import { type ChatRecord, type LiveChat, type TerminalAgent, desktop } from "../lib/backend";
import {
  AUDIENCE_LABEL,
  type BoardTask,
  type Column,
  DONE_FOR,
  type InboxItem, LOADING_AGAIN,
  MAX_CHATS,
  type TaskAudience,
  boardColumns,
  folderLabel,
  mayConfirm,
  placeChats,
  plain,
  recentIds,
  taskChatColumn,
  taskColumn,
  taskFolders,
} from "../lib/board";
import { ago } from "../lib/format";
import { harnessTitle } from "../lib/harness";
import { lastActive } from "../lib/places";

const COLUMNS: { id: Column; label: string; empty: string }[] = [
  { id: "working", label: "Working", empty: "No agent is working." },
  { id: "needs", label: "Needs you", empty: "Nothing to approve." },
  { id: "review", label: "Review", empty: "Nothing to review." },
  { id: "done", label: "Done", empty: "Nothing done this week." },
];

type Card = { chat: ChatRecord; item?: InboxItem };

/**
 * The board (Nebula Cloud's WorkBoard, on the desktop): every chat as a card, by where its work is, and every task
 * (src-tauri/src/tasks.rs: Cloud's job record, for the person's own agents) as a card holding its chats, where its
 * most advanced chat is. You write a task's brief and confirm the result you want; the agents move the cards in
 * between. "Needs you" and "Review" are the inbox's items, so a card is approved, declined or marked reviewed here or
 * there alike. Nothing moves to Done without the person.
 *
 * Unlike Cloud's: no Queued column (the desktop keeps no queue: a task past Free's agents at once is refused whole, as
 * a team's start is); tasks go to the person's own agents only (a team, a person or anyone is Cloud's), so there's no
 * taking, delivering or moving a task further out; and a confirmation isn't signed (the desktop holds no signing key).
 * A question on an agent's own terminal (Claude Code's permission prompt) is answered there: its card shows what the
 * screen asks and opens the chat.
 */
export function WorkBoard({
  chats,
  live,
  touched,
  home,
  root,
  rootName,
  onChat,
  onChanged,
}: {
  chats: ChatRecord[];
  live: LiveChat[];
  /** When each chat was last seen working or opened, in seconds (App keeps it). */
  touched: Record<string, number>;
  home: string;
  /** The active space's top folder, and its name. */
  root: string;
  rootName: string;
  onChat: (id: string) => void;
  /** A task posted, or a card archived: the chat list changed. */
  onChanged: () => void;
}) {
  const [items, setItems] = useState<InboxItem[]>([]);
  /** Some chats' histories are still being read. */
  const [loading, setLoading] = useState(false);
  const [tasks, setTasks] = useState<BoardTask[]>([]);
  const [folder, setFolder] = useState<string>("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [writing, setWriting] = useState(false);
  const now = Math.floor(Date.now() / 1000);
  // The chats asked about, by id: a new list only when one comes or goes, not on each poll's new `touched`.
  const asked = recentIds(chats, touched, now).join(",");
  const reload = useCallback(
    () =>
      Promise.all([desktop.inbox(asked ? asked.split(",") : []), desktop.taskList()]).then(
        ([r, t]) => (setItems(r.items), setTasks(t), setLoading(r.loading === true)),
        (e) => setError(String(e instanceof Error ? e.message : e)),
      ),
    [asked],
  );
  useEffect(() => {
    void reload();
    const timer = setInterval(() => void reload(), loading ? LOADING_AGAIN : 10_000);
    return () => clearInterval(timer);
  }, [reload, loading]);
  const act = async (key: string, action: () => Promise<unknown>) => {
    setBusy(key);
    setError(null);
    try {
      await action();
      await reload();
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setBusy(null);
    }
  };

  const folders = useMemo(
    () => [...new Set(chats.filter((c) => !c.archived).map((c) => c.folder))].sort((a, b) => folderLabel(a, home).localeCompare(folderLabel(b, home))),
    [chats, home],
  );
  const shown = chats.filter((c) => !folder || c.folder === folder);
  const placed = placeChats(shown, live, items, touched, now);
  // A task's chats sit under it, the task where its most advanced chat is; the other chats on their own, as ever.
  const inTasks = new Set(tasks.flatMap((t) => t.chats));
  const taskCards: Record<Column, BoardTask[]> = { working: [], needs: [], review: [], done: [] };
  // An open task's chat with nothing to review hasn't answered yet: it's still its agent's (it sat in Done, with
  // Confirm, the moment the task was posted).
  const columnIn = (t: BoardTask, chat: string) => taskChatColumn(t.state, placed.get(chat)?.column);
  for (const t of tasks) {
    if (t.state === "done" && now - t.created > DONE_FOR) continue;
    const column = taskColumn(t, (c) => columnIn(t, c));
    if (column) taskCards[column].push(t);
  }
  const cards = boardColumns(shown, live, items, touched, now, inTasks);

  const chatCard = (col: Column, { chat, item }: Card, nested = false) => {
    const k = chat.id;
    const card = item?.approval;
    return (
      <article key={k} className={`wb-card${nested ? " wb-card-in" : ""}`}>
        <button className="wb-card-open" onClick={() => onChat(chat.id)} title="Open the chat">
          <span className="wb-card-title">{chat.title || "A chat"}</span>
          <span className="faint small">
            {harnessTitle(chat.harness ?? null)}
            {folder || nested ? "" : ` · ${folderLabel(chat.folder, home)}`} · {ago(lastActive(chat, touched))}
          </span>
          {card && <span className="wb-card-said">{card.command ? `$ ${card.command}` : (card.title ?? card.label ?? "It asks before going on")}</span>}
          {!card && item?.question && <span className="wb-card-said">{item.question}</span>}
          {!card && item?.summary && <span className={`wb-card-said${item.kind === "problem" ? " problem" : ""}`}>{plain(item.summary)}</span>}
        </button>
        {card && (
          <div className="wb-card-acts">
            <button className="btn primary small" disabled={busy === k} onClick={() => void act(k, () => desktop.inboxAnswer(chat.id, card.id, "yes"))}>
              Allow
            </button>
            <button className="btn plain small" disabled={busy === k} onClick={() => void act(k, () => desktop.inboxAnswer(chat.id, card.id, "no"))}>
              Decline
            </button>
          </div>
        )}
        {col === "needs" && !card && (
          <div className="wb-card-acts">
            <button className="btn small" title="It asks in its own terminal: answer it there" onClick={() => onChat(chat.id)}>
              Answer in the chat
            </button>
          </div>
        )}
        {col === "review" && item && !nested && (
          <div className="wb-card-acts">
            <button className="btn small" disabled={busy === k} title="Reviewed: it moves to Done" onClick={() => void act(k, () => desktop.inboxMark("reviewed", chat.id, item.version))}>
              Done
            </button>
          </div>
        )}
        {col === "done" && !nested && (
          <div className="wb-card-acts">
            <button className="btn plain small" disabled={busy === k} title="Off the board, kept in its folder's Archived" onClick={() => void act(k, async () => (await desktop.archiveChat(chat.id, true), onChanged()))}>
              Archive
            </button>
          </div>
        )}
      </article>
    );
  };

  const taskCard = (t: BoardTask) => {
    const k = `task-${t.id}`;
    const open = t.state !== "done";
    return (
      <article key={k} className="wb-card wb-task">
        <div className="wb-card-title">
          <span className={`wb-badge aud-${t.audience}`}>{AUDIENCE_LABEL[t.audience]}</span>
          {t.title || "A task"}
        </div>
        <span className="faint small">
          {folderLabel(t.folder, home)} · {t.state} · {ago(t.created)}
        </span>
        {t.doneWhen && <span className="faint small">Done when: {t.doneWhen}</span>}
        {t.chats.map((c) => {
          const p = placed.get(c);
          const column = columnIn(t, c);
          return (
            <div key={c} className="wb-task-chat">
              {p && column ? chatCard(column, { chat: p.chat, item: p.item }, true) : <span className="faint small">A chat that's off the board</span>}
              {open && mayConfirm(column, p?.item) && (
                <div className="wb-card-acts">
                  <button className="btn primary small" disabled={busy === k} title="This chat's result is the one: the task is done" onClick={() => void act(k, () => desktop.taskConfirm(t.id, c))}>
                    Confirm
                  </button>
                </div>
              )}
              {t.confirmed?.chat === c && <span className="faint small">confirmed</span>}
            </div>
          );
        })}
      </article>
    );
  };

  return (
    <main className="place wb" aria-label="Board">
      <div className="wb-head">
        <h1 className="place-title">Board</h1>
        <select aria-label="Folder" value={folder} onChange={(e) => setFolder(e.target.value)}>
          <option value="">All folders</option>
          {folders.map((f) => (
            <option key={f} value={f} title={f}>
              {folderLabel(f, home)}
            </option>
          ))}
        </select>
        <span className="grow" />
        {!writing && (
          <button className="btn primary" onClick={() => setWriting(true)}>
            New task
          </button>
        )}
      </div>
      {error && <p className="notice error">{error}</p>}
      {writing && (
        <NewTask
          folders={taskFolders(chats, root)}
          rootName={rootName}
          onCancel={() => setWriting(false)}
          onStarted={async () => (setWriting(false), onChanged(), await reload())}
        />
      )}
      <div className="wb-cols">
        {COLUMNS.map((col) => {
          const count = cards[col.id].length + taskCards[col.id].length;
          return (
            <section key={col.id} className={`wb-col col-${col.id}${count ? "" : " empty"}`} aria-label={col.label}>
              <h2>
                {col.label} <span className="faint">{count || ""}</span>
              </h2>
              {count === 0 && <p className="faint small">{col.empty}</p>}
              {taskCards[col.id].map((t) => taskCard(t))}
              {cards[col.id].map((c) => chatCard(col.id, c))}
            </section>
          );
        })}
      </div>
    </main>
  );
}

/** A task's brief, what done looks like, who it's for (here: the person's own agents; the wider rings are Cloud's),
 *  the folder and the agents it goes to: one chat each, all started with the brief. */
function NewTask({
  folders,
  rootName,
  onCancel,
  onStarted,
}: {
  /** `~` (Home), `""` (the top folder), then folders relative to it. */
  folders: string[];
  rootName: string;
  onCancel: () => void;
  onStarted: () => Promise<void>;
}) {
  // The agents installed here; never the plain terminal (the brief would run as a command).
  const [agents, setAgents] = useState<TerminalAgent[]>([]);
  const [brief, setBrief] = useState("");
  const [doneWhen, setDoneWhen] = useState("");
  const [audience, setAudience] = useState<TaskAudience>("mine");
  const [where, setWhere] = useState(folders[1] ?? "~");
  const [to, setTo] = useState<string[]>([]);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    desktop.terminalAgents().then(
      (list) => {
        if (!alive) return;
        const usable = list.filter((a) => a.installed && a.kind !== "shell");
        setAgents(usable);
        setTo((t) => (t.length || !usable[0] ? t : [usable[0].id]));
      },
      (e) => alive && setError(String(e)),
    );
    return () => {
      alive = false;
    };
  }, []);
  const start = async () => {
    if (!brief.trim() || !to.length || sending) return;
    setSending(true);
    setError(null);
    try {
      const r = await desktop.taskPost(where, to, brief, doneWhen, audience);
      if (r.missed.length) setError(r.missed.map((m) => `${m.title || "A chat"}: ${m.why}`).join(" "));
      else await onStarted();
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setSending(false);
    }
  };
  return (
    <form className="wb-new" onSubmit={(e) => (e.preventDefault(), void start())}>
      <textarea
        autoFocus
        rows={4}
        placeholder="What to do. Enter posts it, Shift+Enter for a new line"
        value={brief}
        onChange={(e) => setBrief(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            void start();
          }
          if (e.key === "Escape") onCancel();
        }}
      />
      <input aria-label="Done when" placeholder="Done when… (tests pass, the page builds; optional)" value={doneWhen} onChange={(e) => setDoneWhen(e.target.value)} />
      <div className="wb-new-row">
        {/* The same rings as Cloud's menu; past your own agents a task is an offer to other people, which is Cloud's. */}
        <select aria-label="Post to" value={audience} onChange={(e) => setAudience(e.target.value as TaskAudience)}>
          <option value="mine">To {AUDIENCE_LABEL.mine.toLowerCase()}</option>
          {(["team", "person", "public"] as TaskAudience[]).map((a) => (
            <option key={a} value={a} disabled>
              To {AUDIENCE_LABEL[a].toLowerCase()} (on Nebula Cloud)
            </option>
          ))}
        </select>
        <select aria-label="Folder" value={where} onChange={(e) => setWhere(e.target.value)} title="Several chats in a git folder each work in their own worktree">
          {folders.map((f) => (
            <option key={f} value={f}>
              {f === "~" ? "Home" : f === "" ? rootName : f}
            </option>
          ))}
        </select>
        {/* How many chats of each agent: one each by default, more of the same to try it several ways at once. */}
        <span className="wb-new-agents" role="group" aria-label="Agents">
          {agents.map((a) => {
            const n = to.filter((x) => x === a.id).length;
            const less = () => {
              const i = to.lastIndexOf(a.id);
              setTo(to.filter((_, j) => j !== i));
            };
            return (
              <span key={a.id} className={`wb-agent${n ? " on" : ""}`}>
                <button
                  type="button"
                  aria-pressed={n > 0}
                  title={n ? "Each one gets its own chat" : "Give it to this agent too"}
                  disabled={!n && to.length >= MAX_CHATS}
                  onClick={() => (n ? less() : setTo([...to, a.id]))}
                >
                  {a.name}
                  {n > 1 ? ` ×${n}` : ""}
                </button>
                {n > 0 && (
                  <>
                    <button type="button" className="wb-agent-step" aria-label={`One fewer ${a.name}`} onClick={less}>
                      −
                    </button>
                    <button type="button" className="wb-agent-step" aria-label={`One more ${a.name}`} disabled={to.length >= MAX_CHATS} onClick={() => setTo([...to, a.id])}>
                      +
                    </button>
                  </>
                )}
              </span>
            );
          })}
        </span>
        <span className="grow" />
        <button type="button" className="btn plain" onClick={onCancel}>
          Cancel
        </button>
        <button type="submit" className="btn primary" disabled={sending || !brief.trim() || !to.length}>
          {sending ? "Posting…" : to.length > 1 ? `Start ${to.length} chats` : "Start"}
        </button>
      </div>
      {error && <p className="notice error">{error}</p>}
    </form>
  );
}
