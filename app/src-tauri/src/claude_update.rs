//! Claude Code kept on its latest release, since its new models come with new versions of it (Opus 5.6 needs 2.1.355).
//!
//! Claude Code updates itself, but not in Nebula's sandbox (Home chats, delegates, Full access): its own folder is
//! read-only there, so someone who works in Nebula alone stayed on the version they first installed. So Nebula looks,
//! outside the sandbox, a little after its start and every [`EVERY`]:
//!
//! - **Installed by Anthropic's installer** (`~/.local/share/claude`): it runs Claude Code's own `claude update`, which
//!   keeps each version in a file of its own, so chats already open aren't touched.
//! - **Installed by a package manager** (Homebrew, winget, npm, the system's): that one updates it, so the new chat's
//!   picker says a newer one is out, and the command for it ([`notice`]).
//! - **Off** with Nebula's own update check, and for someone who turned Claude Code's updates off (`DISABLE_AUTOUPDATER`
//!   or `DISABLE_UPDATES`, in the environment or Claude Code's settings). Their `stable` channel is kept to.
//!
//! npm's registry is asked which version is the latest; nothing about the person or this computer is sent.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use semver::Version;
use serde::Serialize;

const TAGS: &str = "https://registry.npmjs.org/-/package/@anthropic-ai/claude-code/dist-tags";
/// Between looks, by the wall clock: a sleeping laptop's timers stand still.
const EVERY: Duration = Duration::from_secs(6 * 3600);

/// A newer Claude Code than the one here, for its own package manager to install.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Notice {
    pub installed: String,
    pub latest: String,
    /// The command that updates it.
    pub command: String,
}

static NOTICE: Mutex<Option<Notice>> = Mutex::new(None);

pub fn notice() -> Option<Notice> {
    NOTICE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Who updates an installed Claude Code.
#[derive(Debug, PartialEq)]
enum By {
    Itself,
    Command(String),
}

/// Who updates the program at `path`, which leads to `real`. None: can't tell (a wrapper script of the person's).
/// `system`: the system package manager's command, for a program in `/usr`.
fn by(path: &Path, real: &Path, system: Option<&str>) -> Option<By> {
    let text = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let (path, real) = (text(path), text(real));
    if real.contains("/share/claude/versions/") || path.ends_with("/.local/bin/claude.exe") {
        return Some(By::Itself);
    }
    if real.contains("/node_modules/") || path.ends_with("/npm/claude.cmd") {
        return Some(By::Command("npm install -g @anthropic-ai/claude-code@latest".into()));
    }
    for folder in ["/Caskroom/", "/Cellar/"] {
        if let Some(name) = real.split_once(folder).and_then(|(_, rest)| rest.split('/').next()) {
            return Some(By::Command(format!("brew upgrade {name}")));
        }
    }
    if real.contains("/WinGet/") || path.contains("/WinGet/") {
        return Some(By::Command("winget upgrade Anthropic.ClaudeCode".into()));
    }
    system.filter(|_| real.starts_with("/usr/") && !real.starts_with("/usr/local/")).map(|c| By::Command(c.into()))
}

/// The first `claude` on this computer that says who updates it: the one chats run, or, where that's a wrapper, the
/// next one it leads to.
fn installed_by() -> Option<By> {
    let name = if cfg!(windows) { "claude.exe" } else { "claude" };
    let on_path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).map(|d| d.join(name)).collect::<Vec<_>>());
    let all: Vec<PathBuf> = marv_web::claude_code::find_claude().into_iter().chain(on_path.unwrap_or_default()).collect();
    let system = [
        ("pacman", "sudo pacman -Syu"),
        ("apt-get", "sudo apt update && sudo apt install --only-upgrade claude-code"),
        ("dnf", "sudo dnf upgrade claude-code"),
    ]
    .into_iter()
    .find(|(program, _)| cfg!(target_os = "linux") && marv_session::paths::on_path(program).is_some())
    .map(|(_, command)| command);
    all.iter().filter(|p| p.is_file()).find_map(|p| by(p, &std::fs::canonicalize(p).ok()?, system))
}

/// What Claude Code's own settings say of its updates: whether they're off, and its channel's name on npm.
fn wishes(env: impl Fn(&str) -> Option<String>, settings: &serde_json::Value) -> (bool, &'static str) {
    let on = |v: &str| !matches!(v.trim().to_ascii_lowercase().as_str(), "" | "0" | "false" | "no" | "off");
    let off = ["DISABLE_AUTOUPDATER", "DISABLE_UPDATES"].iter().any(|k| {
        env(k).is_some_and(|v| on(&v)) || {
            let v = &settings["env"][*k];
            v.as_str().map_or(v.as_bool() == Some(true) || v.as_i64().is_some_and(|n| n != 0), on)
        }
    });
    (off, if settings["autoUpdatesChannel"] == "stable" { "stable" } else { "latest" })
}

async fn installed() -> Option<Version> {
    let said = marv_web::claude_code::version(&marv_web::claude_code::find_claude()?).await?;
    Version::parse(said.split_whitespace().next()?).ok()
}

async fn newest(channel: &str) -> Option<Version> {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().ok()?;
    let tags: serde_json::Value = http.get(TAGS).send().await.ok()?.error_for_status().ok()?.json().await.ok()?;
    Version::parse(tags[channel].as_str()?).ok()
}

/// Looks for as long as Nebula runs, when `enabled` says so.
pub async fn run(enabled: impl Fn() -> bool) {
    let mut next = SystemTime::now() + Duration::from_secs(20);
    loop {
        tokio::time::sleep(Duration::from_secs(20)).await;
        if SystemTime::now() < next {
            continue;
        }
        let found = if enabled() { look().await } else { None };
        *NOTICE.lock().unwrap_or_else(|e| e.into_inner()) = found;
        next = SystemTime::now() + EVERY;
    }
}

/// One look: updates it, or says what would.
async fn look() -> Option<Notice> {
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()).map(PathBuf::from);
    let dir = dir.unwrap_or_else(|| marv_session::paths::home_dir().join(".claude"));
    let settings =
        std::fs::read(dir.join("settings.json")).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    let (off, channel) = wishes(|k| std::env::var(k).ok(), &settings);
    if off {
        return None;
    }
    let (now, latest) = (installed().await?, newest(channel).await?);
    if latest <= now {
        return None;
    }
    let command = match tokio::task::spawn_blocking(installed_by).await.ok()?? {
        By::Command(command) => command,
        By::Itself => {
            let update = tokio::process::Command::from(marv_core::process::command(marv_web::claude_code::find_claude()?))
                .arg("update")
                .stdin(std::process::Stdio::null())
                .kill_on_drop(true)
                .output();
            let done = tokio::time::timeout(Duration::from_secs(15 * 60), update).await;
            let after = installed().await?;
            if after > now {
                crate::applog::info("claude", &format!("Claude Code updated from {now} to {after}"));
                return None;
            }
            let why = match done {
                Ok(Ok(out)) => String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or_default().to_string(),
                Ok(Err(e)) => e.to_string(),
                Err(_) => "it took over 15 minutes".into(),
            };
            crate::applog::warn(
                "claude",
                &format!("Claude Code stayed on {now} ({latest} is out): {}", marv_core::printable(&why)),
            );
            "claude update".into()
        }
    };
    Some(Notice { installed: now.to_string(), latest: latest.to_string(), command })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn each_install_is_updated_by_what_installed_it() {
        let by = |path: &str, real: &str| by(Path::new(path), Path::new(real), Some("sudo pacman -Syu"));
        let command = |c: &str| Some(By::Command(c.into()));
        assert_eq!(by("/home/a/.local/bin/claude", "/home/a/.local/share/claude/versions/2.1.355"), Some(By::Itself));
        assert_eq!(by("C:\\Users\\a\\.local\\bin\\claude.exe", "C:\\Users\\a\\.local\\bin\\claude.exe"), Some(By::Itself));
        assert_eq!(
            by("/opt/homebrew/bin/claude", "/opt/homebrew/Caskroom/claude-code@latest/2.1.355/claude"),
            command("brew upgrade claude-code@latest")
        );
        assert_eq!(
            by("/usr/local/bin/claude", "/usr/local/lib/node_modules/@anthropic-ai/claude-code/cli.js"),
            command("npm install -g @anthropic-ai/claude-code@latest")
        );
        assert_eq!(by("/usr/bin/claude", "/usr/bin/claude"), command("sudo pacman -Syu"));
        // A wrapper of the person's own says nothing: the next `claude` on the PATH is asked.
        assert_eq!(by("/home/a/bin/claude", "/home/a/bin/claude"), None);
        assert_eq!(by("/usr/local/bin/claude", "/usr/local/bin/claude"), None);
    }

    #[test]
    fn someone_who_turned_updates_off_is_left_alone() {
        let none = |_: &str| None;
        assert_eq!(wishes(none, &json!({})), (false, "latest"));
        assert_eq!(wishes(none, &json!({"autoUpdatesChannel": "stable"})), (false, "stable"));
        assert!(wishes(none, &json!({"env": {"DISABLE_AUTOUPDATER": "1"}})).0);
        assert!(!wishes(none, &json!({"env": {"DISABLE_AUTOUPDATER": "0"}})).0);
        assert!(wishes(|k| (k == "DISABLE_UPDATES").then(|| "1".into()), &json!({})).0);
    }
}
