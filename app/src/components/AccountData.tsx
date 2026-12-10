import { useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { desktop } from "../lib/backend";
import { type KeptDay, keptSummary } from "../lib/output";
import { PROFILE_EVENT, keepOutput, setKeepOutput, setSyncSettings, syncSettings, touchProfile } from "../lib/profile";

/**
 * Settings › Plan & account, signed in: what the account keeps for this person and their switches. Settings sync
 * (theme, pinned projects, archive days; on unless turned off) and Output's days (off until turned on: each day's
 * numbers and project names, never paths, prompts or code), listed by project with Delete, and Delete all.
 */
export function AccountData() {
  const [sync, setSync] = useState(syncSettings);
  const [keep, setKeep] = useState(keepOutput);
  const [kept, setKept] = useState<KeptDay[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = () =>
    desktop.accountOutput().then(
      (days) => (setKept(days), setError(null)),
      (e) => setError(String(e)),
    );
  useEffect(() => {
    void load();
    // The switch can arrive from another computer.
    const changed = () => setKeep(keepOutput());
    window.addEventListener(PROFILE_EVENT, changed);
    return () => window.removeEventListener(PROFILE_EVENT, changed);
  }, []);

  async function forget(project: string | null) {
    const question =
      project === null
        ? "Delete all of Output's days kept in your account? Output on this computer still counts what the agents' histories hold."
        : `Delete the days kept for ${project}?`;
    if (!(await ask(question, { title: "Nebula", kind: "warning" }))) return;
    setBusy(true);
    try {
      await desktop.accountOutputForget(project);
      await load();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  const summary = kept ? keptSummary(kept) : null;
  return (
    <div className="account-data">
      <h3 className="settings-sub">What your account keeps</h3>
      <label className="sign-in-updates small">
        <input type="checkbox" checked={sync} onChange={(e) => (setSync(e.target.checked), setSyncSettings(e.target.checked), e.target.checked && touchProfile())} />
        Sync settings across your computers: theme, pinned projects and when idle chats archive
      </label>
      <label className="sign-in-updates small">
        <input type="checkbox" checked={keep} onChange={(e) => (setKeep(e.target.checked), setKeepOutput(e.target.checked))} />
        Keep Output in my account: each day's numbers and project names (never paths, prompts or code), so months still compare after the agents delete
        their chats
      </label>
      {error && <p className="notice error">{error}</p>}
      {summary && summary.days === 0 && <p className="muted small">No days kept yet.{keep ? " Open Activity › Output to send the finished days." : ""}</p>}
      {summary && summary.days > 0 && (
        <>
          <p className="small">
            {summary.days} {summary.days === 1 ? "day" : "days"} kept, {summary.first} to {summary.last}
          </p>
          <ul className="account-kept">
            {summary.projects.map((p) => (
              <li key={p.name}>
                <span className="grow">{p.name}</span>
                <span className="muted small">
                  {p.days} {p.days === 1 ? "day" : "days"}
                </span>
                <button className="link" disabled={busy} onClick={() => void forget(p.name)} aria-label={`Delete the days kept for ${p.name}`}>
                  Delete
                </button>
              </li>
            ))}
          </ul>
          <button className="btn plain-quiet" disabled={busy} onClick={() => void forget(null)}>
            Delete all kept days
          </button>
        </>
      )}
    </div>
  );
}
