import { useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { type CloudSyncView, desktop } from "../lib/backend";

/**
 * Settings › Account, signed in: Desktop ↔ Cloud sync. Each GitHub repository among the chats has its own switch, off
 * until the person turns it on: its chats' list and conversations (never files) then show on Nebula Cloud under the
 * project cloned from the same repository. Turning one off makes Cloud forget its chats.
 */
export function CloudSync() {
  const [view, setView] = useState<CloudSyncView | null>(null);
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const shown = (v: CloudSyncView) => (setView(v), setName(v.name), setError(null));
  useEffect(() => {
    desktop.cloudSync().then(shown, (e) => setError(String(e)));
    // How the last look went changes on its own.
    const every = window.setInterval(() => desktop.cloudSync().then((v) => setView(v), () => {}), 30_000);
    return () => window.clearInterval(every);
  }, []);

  async function change(action: () => Promise<CloudSyncView>) {
    setBusy(true);
    try {
      shown(await action());
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function toggle(repo: string, on: boolean) {
    const question = on
      ? `Show ${repo}'s chats on Nebula Cloud? Their titles and what you and the agents said go to your Cloud account (never files), for you to read there.`
      : `Stop syncing ${repo}? Nebula Cloud forgets its chats from this computer.`;
    if (!(await ask(question, { title: "Nebula", kind: on ? "info" : "warning" }))) return;
    await change(() => desktop.setCloudSyncRepo(repo, on));
  }

  return (
    <div className="account-data">
      <h3 className="settings-sub">Nebula Cloud sync</h3>
      <p className="muted small">
        Read this computer's chats on Nebula Cloud, under the project cloned from the same GitHub repository. Only the chat list and the
        conversations go, never files. Off for every repository until you turn it on.
      </p>
      {view && view.repos.length === 0 && <p className="muted small">No chat here is in a GitHub repository yet.</p>}
      {view && view.repos.length > 0 && (
        <>
          <label className="small">
            This computer on Cloud{" "}
            <input
              value={name}
              maxLength={60}
              disabled={busy}
              onChange={(e) => setName(e.target.value)}
              onBlur={() => name.trim() && name !== view.name && void change(() => desktop.setCloudSyncName(name))}
            />
          </label>
          <ul className="account-kept">
            {view.repos.map((r) => (
              <li key={r.repo}>
                <span className="grow">{r.repo}</span>
                <span className="muted small">
                  {r.chats} {r.chats === 1 ? "chat" : "chats"}
                </span>
                <button
                  type="button"
                  role="switch"
                  aria-checked={r.on}
                  aria-label={`Sync ${r.repo}'s chats to Nebula Cloud`}
                  className={`toggle${r.on ? " on" : ""}`}
                  disabled={busy}
                  onClick={() => void toggle(r.repo, !r.on)}
                />
              </li>
            ))}
          </ul>
        </>
      )}
      {view?.status && <p className="notice">{view.status}</p>}
      {error && <p className="notice error">{error}</p>}
    </div>
  );
}
