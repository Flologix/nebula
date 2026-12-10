import { useEffect, useState } from "react";
import { PROFILE_EVENT, keepOutput } from "../lib/profile";
import { desktop } from "../lib/backend";
import { duration } from "../lib/format";
import { harnessTitle } from "../lib/harness";
import { FEW_CHANGES, MEASURES, type Measure, type OutputNumbers, type OutputRow, type OutputView, canCompare, change } from "../lib/output";

const DAY_MS = 86_400_000;
const projectName = (folder: string) => folder.split(/[\\/]/).pop() ?? folder;
const dayText = (ms: number) => new Date(ms).toLocaleDateString(undefined, { month: "short", day: "numeric" });

/**
 * One measure over the window, a step a point (a day, or a week past 14 days), as a thin line: the steps with no
 * change are gaps, not zeros. Hovering a step says its value.
 */
function Trend({ view, measure }: { view: OutputView; measure: Measure }) {
  const values = view.trend.map((n) => measure.of(n));
  const known = values.filter((v): v is number => v !== null);
  if (known.length === 0) return <div className="output-trend empty" />;
  const [w, h, pad] = [120, 28, 3];
  const max = Math.max(...known);
  const min = Math.min(...known);
  const x = (i: number) => (values.length === 1 ? w / 2 : (i / (values.length - 1)) * w);
  const y = (v: number) => (max === min ? h / 2 : pad + (1 - (v - min) / (max - min)) * (h - 2 * pad));
  // Runs of known values, each its own line.
  const runs: string[] = [];
  let run: string[] = [];
  values.forEach((v, i) => {
    if (v === null) {
      if (run.length > 1) runs.push(run.join(" "));
      run = [];
    } else run.push(`${x(i).toFixed(1)},${y(v).toFixed(1)}`);
  });
  if (run.length > 1) runs.push(run.join(" "));
  const lastAt = values.map((v, i) => (v === null ? -1 : i)).reduce((a, b) => Math.max(a, b));
  const step = view.stepDays * DAY_MS;
  return (
    <svg className="output-trend" viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" role="img" aria-label={`${measure.label}, ${view.stepDays === 1 ? "by day" : "by week"}`}>
      {runs.map((points) => (
        <polyline key={points} className="output-trend-line" points={points} vectorEffect="non-scaling-stroke" />
      ))}
      {values.map((v, i) =>
        v === null ? null : (
          // The last point, and a point with no neighbour to draw a line to: a day between gaps is a dot, not nothing.
          <circle
            key={i}
            className="output-trend-dot"
            cx={x(i)}
            cy={y(v)}
            r={i === lastAt || ((values[i - 1] ?? null) === null && (values[i + 1] ?? null) === null) ? 2.5 : 0}
            vectorEffect="non-scaling-stroke"
          />
        ),
      )}
      {values.map((v, i) => (
        <rect key={`hit${i}`} className="output-trend-hit" x={x(i) - w / values.length / 2} y={0} width={w / values.length} height={h}>
          <title>
            {`${view.stepDays === 1 ? dayText(view.sinceMs + i * step) : `week of ${dayText(view.sinceMs + i * step)}`}: ${v === null ? "no change" : measure.text(v)}`}
          </title>
        </rect>
      ))}
    </svg>
  );
}

function Tile({ view, measure }: { view: OutputView; measure: Measure }) {
  const value = measure.of(view.now);
  const moved = canCompare(view) ? change(measure, view.now, view.before) : null;
  return (
    <div className="output-tile" title={measure.about}>
      <div className="output-value">{value === null ? "—" : measure.text(value)}</div>
      <div className="output-label">{measure.id === "done" && value === 1 ? "chat done" : measure.label}</div>
      <div className="output-change" title={moved ? `${moved.better ? "Better" : "Worse"} than the days before` : "Nothing to compare with in the days before"}>
        {moved ? (
          <>
            {moved.text} <span className="muted">{moved.better ? "better" : "worse"}</span>
          </>
        ) : (
          <span className="muted">no comparison</span>
        )}
      </div>
      <Trend view={view} measure={measure} />
    </div>
  );
}

/** A row's measures as table cells, faint when there are too few changes for them to mean much. */
function cells(n: OutputNumbers) {
  return MEASURES.map((m) => {
    const v = m.of(n);
    return <td key={m.id}>{v === null || (m.more && v === 0) ? "—" : m.text(v)}</td>;
  });
}

function OutputTable({ rows, kind }: { rows: OutputRow[]; kind: "project" | "agent" }) {
  return (
    <table className="act-table output-table">
      <thead>
        <tr>
          <th>{kind === "project" ? "Project" : "Agent"}</th>
          <th title="Commits that stayed on the main branch">Changes</th>
          {MEASURES.map((m) => (
            <th key={m.id} title={m.about}>
              {m.id === "minutes" ? "Yours/change" : m.id === "cost" ? "$/change" : m.id === "done" ? "Done" : m.label[0].toUpperCase() + m.label.slice(1)}
            </th>
          ))}
          <th title="Your time in all: prompts and the wait before each">Your time</th>
          {kind === "project" && <th title="Chats here with a prompt in these days that no commit was matched to: research, planning, questions">Chats with no commit</th>}
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.key} className={`act-row${r.now.changes < FEW_CHANGES ? " quiet" : ""}`} title={r.now.changes < FEW_CHANGES ? `Fewer than ${FEW_CHANGES} changes: the per-change numbers are rough` : undefined}>
            <td className="act-name" title={kind === "project" ? r.key : r.with.map(projectName).join(", ")}>
              {kind === "project" ? (r.key ? projectName(r.key) : "Home") : r.key ? harnessTitle(r.key) : "No chat (by hand)"}
              {kind === "project" && r.with.length > 0 && <span className="act-kind">{r.with.map(harnessTitle).join(", ")}</span>}
            </td>
            <td>{r.now.changes || "—"}</td>
            {cells(r.now)}
            <td>{duration(r.now.yourMinutes)}</td>
            {kind === "project" && <td>{r.now.chatsWithoutCommit ? `${r.now.chatsWithoutCommit} of ${r.now.chats}` : "—"}</td>}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/**
 * Output ([`output.rs`]): what the agents' work came to, beside the same number of days before, from the agents'
 * histories and git. Four lower-is-better measures (your time per accepted change, lead time, the share reworked and
 * the cost per change) and the chats you marked done. By project and by agent under them. On this computer only, like the rest of
 * Activity, unless the person keeps Output in their account: then the account's days fill what the histories don't reach.
 */
export function OutputPanel({ folders, roots }: { folders: string[]; roots: string[] }) {
  const [days, setDays] = useState(30);
  // The view with the days it's for: switching days shows "Reading…" until the new one is there, not the old numbers
  // under the new heading.
  const [loaded, setLoaded] = useState<{ days: number; view: OutputView } | null>(null);
  const view = loaded?.days === days ? loaded.view : null;
  const [error, setError] = useState<string | null>(null);
  const [by, setBy] = useState<"project" | "agent">("project");
  // Keep Output in my account (Settings › Plan & account), here or from another computer.
  const [keep, setKeep] = useState(keepOutput);
  useEffect(() => {
    const changed = () => setKeep(keepOutput());
    window.addEventListener(PROFILE_EVENT, changed);
    return () => window.removeEventListener(PROFILE_EVENT, changed);
  }, []);
  const key = JSON.stringify([folders, roots]);
  useEffect(() => {
    let live = true;
    const [f, r] = JSON.parse(key) as [string[], string[]];
    const load = () =>
      desktop.projectOutput(days, f, r, keep).then(
        (v) => live && (setLoaded({ days, view: v }), setError(null)),
        (e) => live && setError(String(e)),
      );
    void load();
    const timer = setInterval(load, 5 * 60_000);
    return () => ((live = false), clearInterval(timer));
  }, [days, key, keep]);
  const rows = view ? (by === "project" ? view.projects : view.agents) : [];
  return (
    <div className="act-section output">
      <div className="act-head">
        <h3>Output</h3>
        <span className="muted">changes that stayed on the main branch, and what each took · against the {days} days before</span>
        <span className="segmented act-total" role="radiogroup" aria-label="Days">
          {[7, 30, 90].map((d) => (
            <button key={d} role="radio" aria-checked={days === d} className={days === d ? "on" : ""} onClick={() => setDays(d)}>
              {d} days
            </button>
          ))}
        </span>
      </div>
      {error && <p className="error">{error}</p>}
      {view?.problems.map((p) => (
        <p key={p} className="muted">
          {p}
        </p>
      ))}
      {!view && !error && <p className="muted">Reading the agents' history and git…</p>}
      {view && view.now.changes === 0 && view.now.chats === 0 && view.now.done === 0 && <p className="muted">No chats or commits in these days.</p>}
      {view && (view.now.changes > 0 || view.now.chats > 0 || view.now.done > 0) && (
        <>
          <div className="output-tiles">
            {MEASURES.map((m) => (
              <Tile key={m.id} view={view} measure={m} />
            ))}
          </div>
          <p className="muted output-sum">
            {view.now.changes} {view.now.changes === 1 ? "change" : "changes"}
            {canCompare(view) ? ` (${view.before.changes} before)` : ""} · your time {duration(view.now.yourMinutes)}, the agents'{" "}
            {duration(view.now.agentMinutes)} · {view.now.chatsWithoutCommit} of {view.now.chats} chats ended with no commit
            {view.now.partlyPriced && " · some models have no known price"}
          </p>
          {!canCompare(view) && view.historyFromMs !== null && (
            <p className="muted output-sum">
              No comparison: the agents' histories start {dayText(view.historyFromMs)}, after the {days} days before began (Claude Code deletes chats after 30
              days unless <code>cleanupPeriodDays</code> is set higher in its settings).
              {!keep && " Signed in, turn on Keep Output in Settings › Plan & account to keep each day from now on."}
            </p>
          )}
          <div className="work-controls">
            <span className="segmented" role="radiogroup" aria-label="By">
              {(["project", "agent"] as const).map((b) => (
                <button key={b} role="radio" aria-checked={by === b} className={by === b ? "on" : ""} onClick={() => setBy(b)}>
                  By {b}
                </button>
              ))}
            </span>
          </div>
          {rows.length > 0 && (
            <div className="output-table-wrap">
              <OutputTable rows={rows} kind={by} />
            </div>
          )}
          <p className="muted output-note">
            Measured against your own past, not a guess at the time by hand. A change is a commit of any size; work with no commit (research, planning, mail)
            counts when you mark its chat done (right-click it). Rework is a guess from commit subjects. Marv's own chats aren't counted yet.
            {keep ? " Each finished day is kept in your account (Settings › Plan & account lists and deletes them)." : ""}
          </p>
        </>
      )}
    </div>
  );
}
