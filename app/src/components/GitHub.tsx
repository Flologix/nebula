import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useState } from "react";
import { type AppInfo, type GithubCode, type GithubRepo, type GithubStatus, desktop } from "../lib/backend";

/**
 * Settings › Account › GitHub (`github.rs`): connect an account with GitHub's device flow (a code entered at
 * github.com/login/device), or the GitHub CLI's own sign-in; then its login and Disconnect. Separate from the Nebula
 * account: it's only for listing and cloning the person's repositories.
 */
export function GitHubCard() {
  const [status, setStatus] = useState<GithubStatus | null>(null);
  const [code, setCode] = useState<GithubCode | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    desktop.githubStatus().then(setStatus, () => {});
  }, []);

  async function connect() {
    setError(null);
    setBusy(true);
    try {
      const shown = await desktop.githubConnectStart();
      setCode(shown);
      void desktop.openUrl(shown.verificationUri);
      setStatus(await desktop.githubConnectWait());
    } catch (e) {
      setError(String(e));
    } finally {
      setCode(null);
      setBusy(false);
    }
  }

  async function fromGhCli() {
    setError(null);
    setBusy(true);
    try {
      setStatus(await desktop.githubUseGh());
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  if (!status) return null;
  return (
    <div className="settings-list github-card">
      <div className="settings-item">
        <span className="grow">
          <b>GitHub</b>{" "}
          <span className="muted">
            {status.login
              ? `connected as ${status.login}${status.via === "gh" ? " (the GitHub CLI's sign-in)" : ""}: clone your repositories from the spaces menu`
              : "connect to clone your repositories (private ones too) as spaces"}
          </span>
        </span>
        {status.login ? (
          <button className="btn" onClick={() => void desktop.githubDisconnect().then(setStatus, (e) => setError(String(e)))}>
            Disconnect
          </button>
        ) : code ? (
          <button className="btn" onClick={() => void desktop.githubConnectCancel()}>
            Cancel
          </button>
        ) : (
          <span className="github-actions">
            {status.deviceFlow && (
              <button className="btn primary" disabled={busy} onClick={() => void connect()}>
                Connect GitHub
              </button>
            )}
            <button className="btn" disabled={busy} onClick={() => void fromGhCli()} title="Uses the sign-in of the GitHub CLI (gh) on this computer">
              Use GitHub CLI sign-in
            </button>
          </span>
        )}
      </div>
      {code && (
        <div className="settings-item github-code">
          <span className="grow">
            Enter this code at{" "}
            <button className="link" onClick={() => void desktop.openUrl(code.verificationUri)}>
              {code.verificationUri.replace("https://", "")}
            </button>
            , then come back here:
          </span>
          <code className="github-user-code">{code.userCode}</code>
          <button className="btn" onClick={() => void desktop.clipboardWrite(code.userCode)}>
            Copy
          </button>
        </div>
      )}
      {error && <p className="notice error">{error}</p>}
      <p className="faint small">
        Nebula asks for access to your repositories and your login only. The sign-in stays on this computer, outside your projects, and Disconnect
        deletes it.
      </p>
    </div>
  );
}

/** Clone a GitHub repository as a new space: search the person's repositories, pick one and a folder for it. */
export function CloneDialog({ onInfo, onClose }: { onInfo: (info: AppInfo) => void; onClose: () => void }) {
  const [repos, setRepos] = useState<GithubRepo[] | null>(null);
  const [query, setQuery] = useState("");
  const [cloning, setCloning] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    desktop.githubRepos().then(setRepos, (e) => (setRepos([]), setError(String(e))));
  }, []);
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (repos ?? []).filter((r) => !q || r.fullName.toLowerCase().includes(q) || (r.description ?? "").toLowerCase().includes(q)).slice(0, 100);
  }, [repos, query]);

  async function clone(repo: GithubRepo) {
    setError(null);
    const parent = await open({ directory: true, title: `Where to put ${repo.fullName.split("/")[1]}` });
    if (typeof parent !== "string") return;
    setCloning(repo.fullName);
    try {
      onInfo(await desktop.githubClone(repo.fullName, parent));
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setCloning(null);
    }
  }

  return (
    <div className="modal" role="dialog" aria-label="Clone from GitHub" onMouseDown={(e) => e.target === e.currentTarget && !cloning && onClose()}>
      <div className="modal-card">
        <div className="modal-head">
          <h2>Clone from GitHub</h2>
          <button className="btn" disabled={!!cloning} onClick={onClose}>
            Close
          </button>
        </div>
        <input autoFocus placeholder="Search your repositories…" value={query} onChange={(e) => setQuery(e.target.value)} aria-label="Search repositories" />
        {repos === null && <p className="faint small">Loading your repositories…</p>}
        {repos?.length === 0 && !error && <p className="faint small">No repositories found on this account.</p>}
        <div className="github-repos">
          {shown.map((r) => (
            <button key={r.fullName} className="github-repo" disabled={!!cloning} onClick={() => void clone(r)}>
              <span className="grow">
                <b>{r.fullName}</b> {r.private && <span className="pill">private</span>}
                {r.description && <span className="muted small github-repo-about">{r.description}</span>}
              </span>
              <span className="faint small">{cloning === r.fullName ? "Cloning…" : "Clone"}</span>
            </button>
          ))}
        </div>
        {error && <p className="notice error">{error}</p>}
        <p className="faint small">It&apos;s cloned into a new folder in the place you pick, and opens as a space. Nothing in it runs while it&apos;s cloned.</p>
      </div>
    </div>
  );
}
