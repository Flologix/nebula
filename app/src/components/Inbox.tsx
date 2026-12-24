import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import Markdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { type ChatRecord, desktop } from "../lib/backend";
import { type AnswerState, type InboxGroup, type InboxItem, type InboxPreview, LOADING_AGAIN, folderLabel, mailAgo, readKey, recentIds, runs, sentWords } from "../lib/board";
import { harnessTitle } from "../lib/harness";
import { PAIR_NOTE, usePair } from "../lib/pair";
import { lastActive } from "../lib/places";

/** Links in a message open in the browser, not over the inbox. */
const MD: Components = {
  a: ({ href, children }) => (
    <a
      href={href}
      onClick={(e) => {
        e.preventDefault();
        if (href) void desktop.openUrl(href);
      }}
    >
      {children}
    </a>
  ),
};

/** What was said, as written: agents answer in Markdown (lists, bold, code), so it's shown formatted, not as stars. */
function Said({ text }: { text: string }) {
  return (
    <div className="mail-md">
      <Markdown remarkPlugins={[remarkGfm]} components={MD}>
        {text}
      </Markdown>
    </div>
  );
}

const TAG: Record<InboxItem["kind"], string> = { approval: "Waiting", problem: "Problem", done: "Done" };

/** How a group thread's chat stands, in a word. */
const ANSWER: Record<AnswerState, string> = {
  sent: "sent",
  working: "working",
  waiting: "waiting on you",
  done: "answered",
  problem: "stopped with a problem",
  stopped: "stopped",
};

const agentName = (agent: string) => harnessTitle(agent === "marv" ? null : agent);
const agoWords = (at: number) => (mailAgo(at) === "now" ? "just now" : `${mailAgo(at)} ago`);
const keyOf = (it: InboxItem) => `${it.chat}:${it.approval?.id ?? it.kind}`;

/** A row in the list: one chat's item, or a group thread (a message sent to several chats, with their answers). */
type Row = { type: "item"; key: string; item: InboxItem; at: number } | { type: "group"; key: string; group: InboxGroup; at: number };

const readOf = (r: Row) => (r.type === "item" ? r.item.read : r.group.read);
/** Most urgent first: a blocked agent, then a problem, then the rest. */
const rankOf = (r: Row) => {
  if (r.type === "item") return r.item.kind === "approval" ? 0 : r.item.kind === "problem" ? 1 : 2;
  return r.group.answers.some((a) => a.state === "waiting") ? 0 : r.group.answers.some((a) => a.state === "problem") ? 1 : 2;
};

/** The list as last seen, shown at once when Home opens again, while it's asked for anew. */
let lastSeen: Row[] | null = null;

/** How many rows a page holds: a screenful, with arrows to the next. */
const PAGE = 10;

/** What the row says after its subject: the card's question, the terminal's, or the first line of the reply or error. */
const snippetOf = (it: InboxItem) =>
  it.approval
    ? (it.approval.title ?? "It asks") + (it.approval.command ? `: ${it.approval.command}` : "")
    : (it.question?.split("\n").filter((l) => l.trim()).pop() ?? it.summary ?? "");

const firstLine = (text: string) => text.split("\n").find((l) => l.trim())?.trim() ?? "";

/** Marks `r` read at the version it was shown: still in the inbox, no longer new. */
const markRead = (r: Row) =>
  desktop.inboxMark("read", r.type === "item" ? readKey(r.item) : `group:${r.group.id}`, r.type === "item" ? r.item.version : r.group.version).catch(() => {});

/**
 * Agent mail (Nebula Cloud's Inbox, on the desktop; src-tauri/src/inbox.rs): what needs the person across every chat,
 * as a mail list they can work through in bulk, a page at a time, with a reading pane to answer a card or reply into
 * the chat (typed into its agent's terminal). New items stand out until opened; archiving takes one off the list
 * (until the chat says more), deleting removes the chat. A message sent to several chats at once is one thread, with
 * each chat's answer under it. Polled while Home is open.
 */
export function Inbox({
  chats,
  touched,
  home,
  onChat,
}: {
  chats: ChatRecord[];
  touched: Record<string, number>;
  home: string;
  onChat: (id: string) => void;
}) {
  const [rows, setRows] = useState<Row[] | null>(lastSeen);
  /** Chats whose history is still being read: their rows come. */
  const [loading, setLoading] = useState(false);
  const [open, setOpen] = useState<string | null>(null);
  // The row being read, kept while it's open: answering or replying takes it off the list, and the pane stays to say
  // so until the person moves on.
  const [reading, setReading] = useState<Row | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [page, setPage] = useState(0);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const asked = recentIds(chats, touched, Math.floor(Date.now() / 1000)).join(",");
  // When a row happened: the chat's last activity as the page knows it (a history keeps no times), or the thread's.
  const atRef = useRef<(id: string) => number>(() => 0);
  atRef.current = (id) => {
    const c = chats.find((x) => x.id === id);
    return c ? lastActive(c, touched) : 0;
  };
  const reload = useCallback(
    () =>
      desktop.inbox(asked ? asked.split(",") : []).then(
        (r) => {
          const all: Row[] = [
            ...r.items.map((item): Row => ({ type: "item", key: keyOf(item), item, at: atRef.current(item.chat) })),
            ...r.groups.map((group): Row => ({ type: "group", key: `group:${group.id}`, group, at: Math.max(group.at, ...group.answers.map((a) => atRef.current(a.chat))) })),
          ];
          all.sort((a, b) => rankOf(a) - rankOf(b) || b.at - a.at);
          setRows(all);
          setLoading(r.loading === true);
        },
        () => (setRows((i) => i ?? []), setLoading(false)),
      ),
    [asked],
  );
  useEffect(() => {
    void reload();
    const timer = setInterval(() => document.visibilityState === "visible" && void reload(), 8_000);
    return () => clearInterval(timer);
  }, [reload]);
  useEffect(() => {
    if (!loading) return;
    const timer = setInterval(() => void reload(), LOADING_AGAIN);
    return () => clearInterval(timer);
  }, [loading, reload]);
  useEffect(() => {
    lastSeen = rows;
  }, [rows]);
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
  const list = rows ?? [];
  const pages = Math.max(1, Math.ceil(list.length / PAGE));
  // The list shrinks as items are archived: never left on a page past its end.
  useEffect(() => setPage((p) => Math.min(p, pages - 1)), [pages]);
  const shown = list.slice(page * PAGE, page * PAGE + PAGE);
  const current = useMemo(() => list.find((r) => r.key === open) ?? (reading?.key === open ? reading : null), [list, open, reading]);
  const chosen = list.filter((r) => picked.has(r.key));
  const toggle = (k: string) => setPicked((p) => (p.has(k) ? new Set([...p].filter((x) => x !== k)) : new Set([...p, k])));
  const read = (r: Row) => {
    setOpen(r.key);
    setReading(r);
    if (!readOf(r)) {
      void markRead(r);
      setRows(
        (all) =>
          all?.map((x) =>
            x.key !== r.key ? x : x.type === "item" ? { ...x, item: { ...x.item, read: true } } : { ...x, group: { ...x.group, read: true } },
          ) ?? all,
      );
    }
  };
  const close = () => (setOpen(null), setReading(null));
  /** After archiving or deleting the open row: on to the next one (not of the same chat), as a mail client does. */
  const next = (r: Row) => {
    const at = list.findIndex((x) => x.key === r.key);
    const chat = r.type === "item" ? r.item.chat : null;
    const after = at < 0 ? undefined : list.slice(at + 1).find((x) => x.type === "group" || x.item.chat !== chat);
    if (after) read(after);
    else close();
  };
  /** Deletes the chats behind `these`, history and all, once the person says so. */
  const remove = async (these: InboxItem[]) => {
    const ids = [...new Set(these.map((it) => it.chat))];
    const what = ids.length === 1 ? `"${these[0].title || "this chat"}"` : `${ids.length} chats`;
    if (!window.confirm(`Delete ${what} and the history? This can't be undone.`)) return false;
    for (const c of ids) await desktop.deleteChat(c);
    return true;
  };
  const items = chosen.flatMap((r) => (r.type === "item" ? [r.item] : []));
  const threads = chosen.flatMap((r) => (r.type === "group" ? [r.group] : []));
  /** Bulk: cards answered, finished chats and threads archived, or chats deleted. */
  const bulk = (what: "archive" | "yes" | "no" | "delete") =>
    act("bulk", async () => {
      if (what === "delete") {
        if (!(await remove(items))) return;
      } else {
        for (const it of items) {
          if (what === "archive" && it.kind !== "approval") await desktop.inboxMark("reviewed", it.chat, it.version);
          if (what !== "archive" && it.approval) await desktop.inboxAnswer(it.chat, it.approval.id, what);
        }
        if (what === "archive") for (const g of threads) await desktop.inboxGroupArchive(g.id);
      }
      if (current && picked.has(current.key)) close();
      setPicked(new Set());
    });
  if (!rows?.length && !reading) {
    // Nothing yet, or nothing at all: said only while it isn't known which.
    if (asked && (!rows || loading))
      return (
        <section className="mail" aria-label="Inbox" aria-busy="true">
          <header className="mail-head">
            <h2 className="inbox-h">Inbox</h2>
            <span className="faint small">Loading…</span>
          </header>
        </section>
      );
    return null;
  }
  const cards = items.filter((it) => it.approval).length;
  const archivable = items.filter((it) => it.kind !== "approval").length + threads.length;
  const unread = list.filter((r) => !readOf(r)).length;
  const pageAll = shown.length > 0 && shown.every((r) => picked.has(r.key));
  return (
    <section className={`mail${current ? " mail-reading" : ""}`} aria-label="Inbox">
      <header className="mail-head">
        <label className="mail-all" title="Select this page">
          <input
            type="checkbox"
            checked={pageAll}
            onChange={(e) =>
              setPicked((p) => {
                const n = new Set(p);
                for (const r of shown) e.target.checked ? n.add(r.key) : n.delete(r.key);
                return n;
              })
            }
          />
        </label>
        <h2 className="inbox-h">
          Inbox <span className="inbox-count" title={`${unread} new of ${list.length}`}>{unread || list.length}</span>
        </h2>
        {chosen.length > 0 && (
          <span className="mail-bulk">
            {archivable > 0 && (
              <button className="btn" disabled={busy === "bulk"} title="Off the list until the chat says more" onClick={() => void bulk("archive")}>
                Archive {archivable}
              </button>
            )}
            {cards > 0 && (
              <>
                <button className="btn" disabled={busy === "bulk"} onClick={() => void bulk("yes")}>
                  Allow {cards}
                </button>
                <button className="btn plain" disabled={busy === "bulk"} onClick={() => void bulk("no")}>
                  Decline {cards}
                </button>
              </>
            )}
            {items.length > 0 && (
              <button className="btn plain danger" disabled={busy === "bulk"} title="Delete these chats and their history" onClick={() => void bulk("delete")}>
                Delete
              </button>
            )}
          </span>
        )}
        {loading && <span className="faint small">Loading more…</span>}
        <span className="mail-pages faint small">
          {page * PAGE + 1}–{Math.min(list.length, page * PAGE + PAGE)} of {list.length}
          <button className="icon-btn" title="Newer" aria-label="Previous page" disabled={page === 0} onClick={() => setPage(page - 1)}>
            ‹
          </button>
          <button className="icon-btn" title="Older" aria-label="Next page" disabled={page >= pages - 1} onClick={() => setPage(page + 1)}>
            ›
          </button>
        </span>
      </header>
      {error && <p className="notice error">{error}</p>}
      <div className="mail-body">
        <ul className="mail-list">
          {shown.map((r) => (
            <li key={r.key} className={`mail-row mail-${r.type === "item" ? r.item.kind : "group"}${readOf(r) ? " read" : " unread"}${open === r.key ? " on" : ""}`}>
              <input type="checkbox" aria-label="Select" checked={picked.has(r.key)} onChange={() => toggle(r.key)} />
              <button className="mail-open" onClick={() => read(r)}>
                {r.type === "item" ? <ItemLine item={r.item} at={r.at} home={home} /> : <GroupLine group={r.group} at={r.at} />}
              </button>
            </li>
          ))}
        </ul>
        {current?.type === "item" && (
          <Reading
            item={current.item}
            at={current.at}
            home={home}
            chats={chats}
            busy={busy}
            act={act}
            onChat={onChat}
            onClose={close}
            onArchive={() => void act(current.key, async () => (await desktop.inboxMark("reviewed", current.item.chat, current.item.version), next(current)))}
            onDelete={() => void act(current.key, async () => (await remove([current.item])) && next(current))}
          />
        )}
        {current?.type === "group" && (
          <GroupReading
            key={current.group.id}
            group={current.group}
            at={current.at}
            home={home}
            busy={busy}
            act={act}
            onChat={onChat}
            onClose={close}
            onArchive={() => void act(current.key, async () => (await desktop.inboxGroupArchive(current.group.id), next(current)))}
          />
        )}
      </div>
    </section>
  );
}

/** A chat's row: the agent as the sender, the chat's title as the subject, then what it said. */
function ItemLine({ item: it, at, home }: { item: InboxItem; at: number; home: string }) {
  return (
    <>
      <span className="mail-from">{agentName(it.agent)}</span>
      <span className="mail-line">
        <span className="mail-subject">{it.title || "A chat"}</span>
        <span className="mail-snippet">
          {" — "}
          {folderLabel(it.folder, home)} · {snippetOf(it)}
        </span>
      </span>
      <span className={`mail-tag tag-${it.kind}`}>{TAG[it.kind]}</span>
      <span className="mail-time small">{mailAgo(at)}</span>
    </>
  );
}

/** A group thread's row: who it went to, the person's latest message as the subject, and how many answered. */
function GroupLine({ group: g, at }: { group: InboxGroup; at: number }) {
  const answered = g.answers.filter((a) => a.state === "done").length;
  const stopped = g.answers.filter((a) => a.state === "problem" || a.state === "stopped").length;
  const latest = g.answers.find((a) => a.said);
  return (
    <>
      <span className="mail-from">To {g.answers.length} chats</span>
      <span className="mail-line">
        <span className="mail-subject">{firstLine(g.messages[g.messages.length - 1]?.text ?? "") || "A message"}</span>
        <span className="mail-snippet">
          {" — "}
          {answered} of {g.answers.length} answered
          {stopped ? ` · ${stopped} stopped` : ""}
          {latest ? ` · ${latest.title || agentName(latest.agent)}: ${latest.said}` : ""}
        </span>
      </span>
      <span className="mail-tag tag-group">Thread</span>
      <span className="mail-time small">{mailAgo(at)}</span>
    </>
  );
}

/** The reply box: Enter sends (Shift+Enter is a new line), and, with `chats`, other chats can be Cc'd so the same
 *  message goes to them too. `onSend` says how it went. */
function Composer({
  chats,
  exclude,
  home,
  placeholder,
  sending,
  onSend,
}: {
  chats?: ChatRecord[];
  exclude: string;
  home: string;
  placeholder: string;
  sending: boolean;
  onSend: (text: string, cc: ChatRecord[]) => Promise<string | undefined>;
}) {
  const [reply, setReply] = useState("");
  const [sent, setSent] = useState<string | null>(null);
  // Other chats the reply goes to as well, as mail's Cc: the same message, each chat carrying on with it.
  const [cc, setCc] = useState<ChatRecord[]>([]);
  const [ccFind, setCcFind] = useState<string | null>(null);
  // A second Enter before the first send is back would send it again (2026-12-20: a reply showed twice): `sending`
  // only changes on the next render, so the send in flight is kept here too.
  const inFlight = useRef(false);
  const send = async () => {
    if (!reply.trim() || sending || inFlight.current) return;
    inFlight.current = true;
    const said = await onSend(reply, cc).finally(() => (inFlight.current = false));
    if (said === undefined) return;
    setReply("");
    setSent(said);
    setCc([]);
    setCcFind(null);
  };
  const q = (ccFind ?? "").trim().toLowerCase();
  const ccOptions =
    ccFind === null || !chats
      ? []
      : chats
          // A plain Terminal chat is a shell: a message typed into it would run as a command.
          .filter((c) => !c.archived && c.id !== exclude && c.harness !== "terminal" && !cc.some((x) => x.id === c.id))
          .filter((c) => !q || `${c.title} ${folderLabel(c.folder, home)} ${harnessTitle(c.harness ?? null)}`.toLowerCase().includes(q))
          .sort((a, b) => b.created - a.created)
          .slice(0, 6);
  return (
    <form
      className="mail-reply"
      onSubmit={(e) => {
        e.preventDefault();
        void send();
      }}
    >
      {chats && (
        <div className="mail-cc">
          <span className="faint small">Cc</span>
          {cc.map((c) => (
            <span key={c.id} className="mail-cc-chip">
              {c.title || "A chat"}
              <button type="button" className="icon-btn" aria-label={`Remove ${c.title}`} onClick={() => setCc(cc.filter((x) => x.id !== c.id))}>
                ×
              </button>
            </span>
          ))}
          {ccFind === null ? (
            <button type="button" className="btn plain small" title="Send this reply to other chats too" onClick={() => setCcFind("")}>
              + Add a chat
            </button>
          ) : (
            <input
              autoFocus
              className="mail-cc-find"
              placeholder="Chat, folder or agent…"
              value={ccFind}
              onChange={(e) => setCcFind(e.target.value)}
              onBlur={() => setCcFind(null)}
              onKeyDown={(e) => {
                if (e.key === "Escape") setCcFind(null);
                if (e.key === "Enter") {
                  e.preventDefault();
                  if (ccOptions[0]) (setCc([...cc, ccOptions[0]]), setCcFind(""));
                }
              }}
            />
          )}
        </div>
      )}
      {ccOptions.length > 0 && (
        <ul className="mail-cc-options">
          {ccOptions.map((c) => (
            <li key={c.id}>
              {/* Picked on mouse-down, before the search box's blur closes the list. */}
              <button type="button" onMouseDown={(e) => (e.preventDefault(), setCc([...cc, c]), setCcFind(""))}>
                {c.title || "A chat"} <span className="faint small">{folderLabel(c.folder, home)}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      <textarea
        rows={3}
        placeholder={placeholder}
        value={reply}
        onChange={(e) => (setReply(e.target.value), setSent(null))}
        onKeyDown={(e) => {
          // Enter sends, as in the chat; Shift+Enter is a new line (and Enter while composing an IME word is the IME's).
          if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            void send();
          }
        }}
      />
      <div className="buttons">
        <button type="submit" className="btn primary" disabled={!reply.trim() || sending}>
          {sending ? "Sending…" : cc.length ? `Send to ${1 + cc.length}` : "Send"}
        </button>
        {sent && <span className="faint small">{sent}</span>}
      </div>
    </form>
  );
}

/** The reading pane: a card to answer (or what the terminal asks), the chat's conversation (the latest messages, and
 *  earlier ones on asking), and a reply that goes into the chat (and any chats Cc'd). */
function Reading({
  item,
  at,
  home,
  chats,
  busy,
  act,
  onChat,
  onClose,
  onArchive,
  onDelete,
}: {
  item: InboxItem;
  at: number;
  home: string;
  chats: ChatRecord[];
  busy: string | null;
  act: (key: string, action: () => Promise<unknown>) => Promise<void>;
  onChat: (id: string) => void;
  onClose: () => void;
  onArchive: () => void;
  onDelete: () => void;
}) {
  const [preview, setPreview] = useState<InboxPreview | null>(null);
  const load = useCallback(
    (last?: number) =>
      desktop.inboxPreview(item.chat, last).then(setPreview, () => setPreview({ messages: [], earlier: 0, working: false, readable: false })),
    [item.chat],
  );
  useEffect(() => {
    setPreview(null);
    void load();
  }, [load]);
  const card = item.approval;
  // A message to another of their chats: Allow covers the two from now on, as in the chat itself.
  const pairTo = usePair(item.chat, card);
  const k = keyOf(item);
  const messages = preview?.messages ?? null;
  const send = async (text: string, cc: ChatRecord[]) => {
    let said: string | undefined;
    await act(`${k}:reply`, async () => {
      // One chat: a reply. With Cc: one message to all of them, kept as a thread with their answers together.
      said = sentWords(await desktop.inboxSend([item.chat, ...cc.map((c) => c.id)], text));
      // The conversation with the reply in it, once its agent has it.
      await load(messages ? messages.length + 1 : undefined);
    });
    return said;
  };
  return (
    <article className="mail-pane" aria-label="Reading">
      <header>
        <button className="icon-btn mail-back" title="Back to the list" onClick={onClose}>
          ←
        </button>
        <div className="grow">
          <h3>{item.title || "A chat"}</h3>
          <span className="faint small">
            {agentName(item.agent)} · {folderLabel(item.folder, home)} · {TAG[item.kind]} · {agoWords(at)}
            {preview?.working ? " · working now" : ""}
          </span>
        </div>
        <button className="btn plain" onClick={() => onChat(item.chat)}>
          Open chat
        </button>
        {item.kind !== "approval" && (
          <button className="btn plain" disabled={busy === k} title="Off the list until the chat says more" onClick={onArchive}>
            Archive
          </button>
        )}
        <button className="btn plain danger" disabled={busy === k} title="Delete this chat and its history" onClick={onDelete}>
          Delete
        </button>
      </header>
      {card && (
        <div className="mail-card">
          <b>{card.title ?? "It asks"}</b>
          {card.agent ? <span className="faint"> · {card.agent}</span> : null}
          {(card.command || card.text) && <pre className="code inbox-detail">{card.command ? `$ ${card.command}` : card.text}</pre>}
          {pairTo && <span className="faint small">{PAIR_NOTE}</span>}
          <div className="buttons">
            <button
              className="btn primary"
              disabled={busy === k}
              onClick={() =>
                void act(k, async () => {
                  if (pairTo) await desktop.allowChatPair(item.chat, pairTo);
                  await desktop.inboxAnswer(item.chat, card.id, "yes");
                })
              }
            >
              Allow
            </button>
            {pairTo && (
              <button className="btn" disabled={busy === k} onClick={() => void act(k, () => desktop.inboxAnswer(item.chat, card.id, "yes"))}>
                Just this once
              </button>
            )}
            {!card.once && card.scope && (
              <button className="btn" disabled={busy === k} onClick={() => void act(k, () => desktop.inboxAnswer(item.chat, card.id, "always"))}>
                Allow {card.scope} for this chat
              </button>
            )}
            <button className="btn plain" disabled={busy === k} onClick={() => void act(k, () => desktop.inboxAnswer(item.chat, card.id, "no"))}>
              Decline
            </button>
          </div>
        </div>
      )}
      {!card && item.question && (
        <div className="mail-card">
          <b>It asks in its terminal</b>
          <pre className="code inbox-detail">{item.question}</pre>
          <div className="buttons">
            <button className="btn primary" onClick={() => onChat(item.chat)}>
              Answer in the chat
            </button>
          </div>
        </div>
      )}
      <div className="mail-thread">
        {(preview?.earlier ?? 0) > 0 && (
          <button className="btn plain small mail-earlier" onClick={() => void load(500)}>
            Show {preview!.earlier} earlier message{preview!.earlier === 1 ? "" : "s"}
          </button>
        )}
        {messages === null && <p className="faint">Loading…</p>}
        {preview && !preview.readable && <p className="faint">Nebula can't read {agentName(item.agent)}'s history: open the chat to see it.</p>}
        {preview?.readable && messages?.length === 0 && <p className="faint">Nothing said yet.</p>}
        {messages &&
          runs(messages).map((r, i) => (
            <div key={i} className={`mail-msg from-${r.from === "Person" ? "you" : "agent"}`}>
              <span className="mail-who">{r.from === "Person" ? "You" : agentName(item.agent)}</span>
              {r.texts.map((t, j) => (
                <Said key={j} text={t} />
              ))}
            </div>
          ))}
      </div>
      {item.agent !== "terminal" && (
        <Composer
          key={k}
          chats={chats}
          exclude={item.chat}
          home={home}
          sending={busy === `${k}:reply`}
          placeholder={
            preview?.working
              ? "It's working: what you write is typed into its terminal (Enter sends, Shift+Enter for a new line)"
              : "Reply: it goes into the chat, and the agent carries on (Enter sends, Shift+Enter for a new line)"
          }
          onSend={send}
        />
      )}
    </article>
  );
}

/** A group thread: what the person said to several chats, each chat's latest answer under it, and a reply to all. */
function GroupReading({
  group: g,
  at,
  home,
  busy,
  act,
  onChat,
  onClose,
  onArchive,
}: {
  group: InboxGroup;
  at: number;
  home: string;
  busy: string | null;
  act: (key: string, action: () => Promise<unknown>) => Promise<void>;
  onChat: (id: string) => void;
  onClose: () => void;
  onArchive: () => void;
}) {
  // Each chat's latest answer, in full (the list has only its first line).
  const [answers, setAnswers] = useState<Record<string, string>>({});
  const k = `group:${g.id}`;
  const states = g.answers.map((a) => `${a.chat}:${a.state}`).join(",");
  useEffect(() => {
    for (const a of g.answers)
      void desktop.inboxPreview(a.chat, 2).then(
        (p) => {
          const last = p.messages[p.messages.length - 1];
          setAnswers((x) => ({ ...x, [a.chat]: last?.from === "Agent" ? last.text : "" }));
        },
        () => {},
      );
    // Fetched again as the chats move on (a state changes).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [g.id, states]);
  const send = async (text: string) => {
    let said: string | undefined;
    await act(`${k}:reply`, async () => {
      said = sentWords(await desktop.inboxSend(g.answers.map((a) => a.chat), text, g.id));
    });
    return said;
  };
  return (
    <article className="mail-pane" aria-label="Reading">
      <header>
        <button className="icon-btn mail-back" title="Back to the list" onClick={onClose}>
          ←
        </button>
        <div className="grow">
          <h3>{firstLine(g.messages[g.messages.length - 1]?.text ?? "") || "A message"}</h3>
          <span className="faint small">
            To {g.answers.map((a) => a.title || "a chat").join(", ")} · {agoWords(at)}
          </span>
        </div>
        <button className="btn plain" disabled={busy === k} title="Off the list until you add to it" onClick={onArchive}>
          Archive
        </button>
      </header>
      <div className="mail-thread">
        {g.messages.map((m, i) => (
          <div key={i} className="mail-msg from-you">
            <span className="mail-who">You · {agoWords(m.at)}</span>
            <Said text={m.text} />
          </div>
        ))}
        {g.answers.map((a) => (
          <div key={a.chat} className={`mail-answer answer-${a.state}`}>
            <header>
              <b>{a.title || "A chat"}</b>
              <span className="faint small">
                {agentName(a.agent)} · {folderLabel(a.folder, home)} · {ANSWER[a.state]}
              </span>
              <button className="btn plain small" onClick={() => onChat(a.chat)}>
                Open chat
              </button>
            </header>
            {a.state === "done" || a.state === "problem" ? (
              <Said text={answers[a.chat] || a.said} />
            ) : (
              <p className="faint">
                {a.state === "waiting" ? "It's asking you something: open the chat to answer." : a.state === "stopped" ? "It stopped before answering." : "No answer yet."}
              </p>
            )}
          </div>
        ))}
      </div>
      <Composer
        key={k}
        exclude=""
        home={home}
        sending={busy === `${k}:reply`}
        placeholder={`Reply to all ${g.answers.length} (Enter sends, Shift+Enter for a new line)`}
        onSend={(text) => send(text)}
      />
    </article>
  );
}
