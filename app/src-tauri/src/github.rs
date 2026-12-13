//! GitHub in the desktop: connect an account, list its repositories (private ones too), clone one in as a space.
//!
//! - **Connecting:** GitHub's OAuth device flow, with the app's client id only. The desktop is public, so it can't
//!   keep a client secret: the person enters a short code at github.com/login/device and the app polls for the token
//!   ([`device_code`], [`poll`]). The client id comes from the build (`NEBULA_GITHUB_CLIENT_ID`); a build without one
//!   offers the other way only: the GitHub CLI's own sign-in (`gh auth token`), taken when the person clicks for it.
//!   Scope `repo read:user`: private repositories to list and clone, the login to show. Nothing more.
//! - **The token** is kept in the app's data folder (`github.json`, 0600 from its creation, outside every project
//!   folder) and handed to git for one command only, through `GIT_CONFIG_*` in that command's environment
//!   ([`auth_env`]): never in a URL, an argument or a repository's `.git/config`. Disconnect deletes the file.
//! - **Cloning** a repository the person didn't write is cloning untrusted settings and hooks: git runs with no hooks,
//!   no fsmonitor, no credential helper, none of the app's inherited `GIT_*`, no prompt and no submodules
//!   ([`hardened`], [`clone_command`]), and the clone's own settings are checked afterwards ([`config_problem`]).
//!   The same hardening as Nebula Cloud's server-side git, ported by hand.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The OAuth App's client id (device flow on), from the build; None in a build without one.
pub const CLIENT_ID: Option<&str> = option_env!("NEBULA_GITHUB_CLIENT_ID");
/// Private repositories to list and clone, the login to show.
pub const SCOPE: &str = "repo read:user";
const DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const API: &str = "https://api.github.com";
const TIMEOUT: Duration = Duration::from_secs(20);
/// At most this many repositories are listed (three pages of 100, most recently pushed first).
const MAX_REPOS: usize = 300;

/// The kept sign-in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenFile {
    pub token: String,
    pub login: String,
    /// "device" (this app's sign-in) or "gh" (the GitHub CLI's).
    pub via: String,
}

/// What Settings shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubStatus {
    pub login: Option<String>,
    pub via: Option<String>,
    /// This build can sign in itself (it has a client id); else only the GitHub CLI's sign-in is offered.
    pub device_flow: bool,
}

pub fn status(dir: &Path) -> GithubStatus {
    let file = read_token(dir);
    GithubStatus {
        login: file.as_ref().map(|f| f.login.clone()),
        via: file.map(|f| f.via),
        device_flow: CLIENT_ID.is_some_and(|id| !id.trim().is_empty()),
    }
}

fn token_path(dir: &Path) -> PathBuf {
    dir.join("github.json")
}

pub fn read_token(dir: &Path) -> Option<TokenFile> {
    serde_json::from_str(&std::fs::read_to_string(token_path(dir)).ok()?).ok().filter(|f: &TokenFile| !f.token.is_empty())
}

/// Written to a temp file (0600 from its creation) and renamed over: never half a file, never readable by others.
pub fn write_token(dir: &Path, file: &TokenFile) -> Result<(), String> {
    use marv_fs::mode::CreateMode;
    use std::io::Write;
    let fail = |e: std::io::Error| format!("Couldn't save the GitHub sign-in: {e}");
    std::fs::create_dir_all(dir).map_err(fail)?;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let temp = dir.join(format!(".github.json.{}.{nanos}.tmp", std::process::id()));
    let text = serde_json::to_string(file).map_err(|e| e.to_string())?;
    let written = (|| {
        let mut out = std::fs::OpenOptions::new().write(true).create_new(true).create_mode(0o600).open(&temp)?;
        out.write_all(text.as_bytes())?;
        out.sync_all()?;
        std::fs::rename(&temp, token_path(dir))?;
        marv_fs::mode::set_mode(&token_path(dir), 0o600)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written.map_err(fail)
}

/// Disconnect: the kept token is deleted (GitHub still lists the app under the person's authorized OAuth apps, where
/// they can revoke it).
pub fn remove_token(dir: &Path) -> Result<(), String> {
    match std::fs::remove_file(token_path(dir)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("Couldn't remove the GitHub sign-in: {e}")),
        _ => Ok(()),
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .user_agent(concat!("Nebula/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())
}

/// A device sign-in in progress: what the person sees (the code, where to enter it) and what the app polls with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    /// Seconds between polls (GitHub's `interval`, raised on `slow_down`).
    pub interval: u64,
    pub expires_in: u64,
}

/// GitHub's answer to the device code request, or why it can't be used.
pub fn parse_device(answer: &Value) -> Result<Device, String> {
    if let Some(error) = answer.get("error").and_then(Value::as_str) {
        return Err(match error {
            "device_flow_disabled" => "GitHub sign-in isn't switched on for this app yet (device flow).".into(),
            "unauthorized_client" | "incorrect_client_credentials" => {
                "This build's GitHub app isn't recognised by GitHub.".into()
            }
            other => format!("GitHub refused the sign-in ({other})."),
        });
    }
    let text = |k: &str| answer.get(k).and_then(Value::as_str).map(str::to_string).filter(|s| !s.is_empty());
    let number = |k: &str| answer.get(k).and_then(Value::as_u64);
    let uri = text("verification_uri").ok_or("GitHub's answer had no sign-in page.")?;
    // Only GitHub's own page is shown and opened.
    if !uri.starts_with("https://github.com/") {
        return Err("GitHub's answer named an unexpected sign-in page.".into());
    }
    Ok(Device {
        device_code: text("device_code").ok_or("GitHub's answer had no device code.")?,
        user_code: text("user_code").ok_or("GitHub's answer had no code to enter.")?,
        verification_uri: uri,
        interval: number("interval").unwrap_or(5).clamp(1, 60),
        expires_in: number("expires_in").unwrap_or(900),
    })
}

/// Asks GitHub for a device code.
pub async fn device_code() -> Result<Device, String> {
    let id = CLIENT_ID.filter(|id| !id.trim().is_empty()).ok_or("This build has no GitHub app: use the GitHub CLI's sign-in.")?;
    let answer: Value = client()?
        .post(DEVICE_CODE_URL)
        .header("accept", "application/json")
        .form(&[("client_id", id), ("scope", SCOPE)])
        .send()
        .await
        .map_err(|e| format!("Couldn't reach GitHub: {e}"))?
        .json()
        .await
        .map_err(|e| format!("GitHub's answer couldn't be read: {e}"))?;
    parse_device(&answer)
}

/// One poll's outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Poll {
    Token(String),
    /// Not entered yet: ask again after the interval.
    Pending,
    /// Asked too often: wait longer.
    SlowDown,
    Failed(String),
}

pub fn parse_poll(answer: &Value) -> Poll {
    if let Some(token) = answer.get("access_token").and_then(Value::as_str).filter(|t| !t.is_empty()) {
        return Poll::Token(token.to_string());
    }
    match answer.get("error").and_then(Value::as_str) {
        Some("authorization_pending") => Poll::Pending,
        Some("slow_down") => Poll::SlowDown,
        Some("expired_token") => Poll::Failed("The code expired before it was entered. Start again.".into()),
        Some("access_denied") => Poll::Failed("The sign-in was cancelled on GitHub.".into()),
        Some(other) => Poll::Failed(format!("GitHub refused the sign-in ({other}).")),
        None => Poll::Failed("GitHub's answer had no token.".into()),
    }
}

/// Polls once.
pub async fn poll(device_code: &str) -> Poll {
    let Some(id) = CLIENT_ID.filter(|id| !id.trim().is_empty()) else {
        return Poll::Failed("This build has no GitHub app.".into());
    };
    let sent = async {
        client()?
            .post(TOKEN_URL)
            .header("accept", "application/json")
            .form(&[
                ("client_id", id),
                ("device_code", device_code),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .send()
            .await
            .map_err(|e| format!("Couldn't reach GitHub: {e}"))?
            .json::<Value>()
            .await
            .map_err(|e| format!("GitHub's answer couldn't be read: {e}"))
    };
    match sent.await {
        Ok(answer) => parse_poll(&answer),
        // A dropped connection mid-wait isn't the end of the sign-in: the next poll tries again.
        Err(_) => Poll::Pending,
    }
}

/// The login a token belongs to (and that it works).
pub async fn login_of(token: &str) -> Result<String, String> {
    let response = client()?
        .get(format!("{API}/user"))
        .header("accept", "application/vnd.github+json")
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("Couldn't reach GitHub: {e}"))?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err("GitHub no longer accepts this sign-in: connect again.".into());
    }
    let user: Value = response.json().await.map_err(|e| format!("GitHub's answer couldn't be read: {e}"))?;
    user.get("login").and_then(Value::as_str).map(str::to_string).ok_or("GitHub's answer had no login.".into())
}

/// The GitHub CLI's token, when `gh` is installed and signed in (the person clicked for it).
pub fn gh_token() -> Result<String, String> {
    let gh = marv_web::terminal_agents::locate("gh").ok_or("The GitHub CLI (gh) isn't installed here.")?;
    let out = marv_core::process::command(gh)
        .args(["auth", "token", "--hostname", "github.com"])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("Couldn't run gh: {e}"))?;
    let token = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || token.is_empty() {
        return Err("The GitHub CLI isn't signed in: run `gh auth login` in a terminal first.".into());
    }
    Ok(token)
}

/// A repository, as the picker lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Repo {
    /// `owner/name`.
    pub full_name: String,
    pub private: bool,
    pub description: Option<String>,
    pub pushed_at: Option<String>,
}

pub fn parse_repos(page: &Value) -> Vec<Repo> {
    page.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let full_name = r.get("full_name")?.as_str()?.to_string();
            valid_repo_name(&full_name).then(|| Repo {
                full_name,
                private: r.get("private").and_then(Value::as_bool).unwrap_or(false),
                description: r.get("description").and_then(Value::as_str).map(str::to_string),
                pushed_at: r.get("pushed_at").and_then(Value::as_str).map(str::to_string),
            })
        })
        .collect()
}

/// The person's repositories (their own, collaborations and organisations'), most recently pushed first.
pub async fn repos(token: &str) -> Result<Vec<Repo>, String> {
    let client = client()?;
    let mut out = Vec::new();
    for page in 1..=MAX_REPOS.div_ceil(100) {
        let response = client
            .get(format!("{API}/user/repos"))
            .header("accept", "application/vnd.github+json")
            .bearer_auth(token)
            .query(&[
                ("per_page", "100"),
                ("page", &page.to_string()),
                ("sort", "pushed"),
                ("affiliation", "owner,collaborator,organization_member"),
            ])
            .send()
            .await
            .map_err(|e| format!("Couldn't reach GitHub: {e}"))?;
        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err("GitHub no longer accepts this sign-in: connect again in Settings.".into());
        }
        let found = parse_repos(&response.json().await.map_err(|e| format!("GitHub's answer couldn't be read: {e}"))?);
        let full = found.len() == 100;
        out.extend(found);
        if !full {
            break;
        }
    }
    out.truncate(MAX_REPOS);
    Ok(out)
}

/// `owner/name` as GitHub allows them: letters, digits, `-`, `_` and `.`, no `..`, nothing that could become a path
/// or a git option.
pub fn valid_repo_name(full_name: &str) -> bool {
    let Some((owner, name)) = full_name.split_once('/') else { return false };
    let part = |s: &str| {
        !s.is_empty()
            && s.len() <= 100
            && !s.starts_with(['-', '.'])
            && s != ".."
            && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    part(owner) && part(name) && !name.contains('/')
}

/// The token for one git command: an `Authorization` header for github.com only, through `GIT_CONFIG_*` in that
/// command's environment. Never a URL, an argument or a file.
pub fn auth_env(token: &str) -> Vec<(String, String)> {
    use base64::Engine;
    let basic = base64::engine::general_purpose::STANDARD.encode(format!("x-access-token:{token}"));
    vec![
        ("GIT_CONFIG_COUNT".into(), "1".into()),
        ("GIT_CONFIG_KEY_0".into(), "http.https://github.com/.extraheader".into()),
        ("GIT_CONFIG_VALUE_0".into(), format!("AUTHORIZATION: basic {basic}")),
    ]
}

/// Git as Nebula runs it on a repository it didn't write: no hooks, no fsmonitor (Marv's own
/// [`marv_session::git::NO_PROGRAMS`]), no credential helper, none of the app's inherited `GIT_*`, never a prompt,
/// stdin closed.
fn hardened(dir: &Path) -> std::process::Command {
    let mut command = marv_core::process::command("git");
    command.args(marv_session::git::NO_PROGRAMS).args(["-c", "credential.helper=", "-c", "protocol.file.allow=never"]);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    command.env("GIT_TERMINAL_PROMPT", "0").current_dir(dir).stdin(std::process::Stdio::null());
    command
}

/// The clone of `full_name` into `dest` (a new folder in `parent`), with the token for this command only: an https
/// URL without credentials, no submodules, no checkout hooks.
pub fn clone_command(token: &str, full_name: &str, parent: &Path, dest: &Path) -> std::process::Command {
    let mut command = hardened(parent);
    command
        .args(["clone", "--no-recurse-submodules", "--", &format!("https://github.com/{full_name}.git")])
        .arg(dest)
        .envs(auth_env(token));
    command
}

/// The repo-local settings a fresh clone may have: a repository's basics, its remotes and branches, who commits.
/// Anything else (a filter, an include, an alias, a proxy, fsmonitor, a hook path…) could run a program at the next
/// git command.
fn safe_setting(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    let section = |prefix: &str, names: &[&str]| {
        key.strip_prefix(prefix).and_then(|rest| rest.rsplit_once('.')).is_some_and(|(_, name)| names.contains(&name))
    };
    matches!(
        key.as_str(),
        "core.repositoryformatversion"
            | "core.filemode"
            | "core.bare"
            | "core.logallrefupdates"
            | "core.ignorecase"
            | "core.precomposeunicode"
            | "core.symlinks"
            | "core.autocrlf"
            | "core.eol"
            | "core.safecrlf"
            | "user.name"
            | "user.email"
            | "init.defaultbranch"
            | "pull.rebase"
            | "pull.ff"
            | "push.default"
            | "push.autosetupremote"
            | "extensions.objectformat"
            | "gc.auto"
    ) || section("remote.", &["url", "fetch", "pushurl"])
        || section("branch.", &["remote", "merge", "rebase"])
}

/// Why `dir`'s own settings aren't safe to run git with: the keys that aren't [`safe_setting`]s, read as plain text
/// (`--no-includes`, nothing run). None: they are.
pub fn config_problem(dir: &Path) -> Option<String> {
    let out = hardened(dir).args(["config", "--local", "--no-includes", "--name-only", "--list"]).output().ok()?;
    let mut keys: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|k| !k.is_empty() && !safe_setting(k))
        .map(str::to_string)
        .collect();
    keys.dedup();
    (!keys.is_empty()).then(|| format!("This repository's git config has settings that can run programs ({}).", keys.join(", ")))
}

/// Clones `full_name` into a new folder named after it in `parent`; the clone's path. Refuses a name that isn't a
/// repository's, a folder that's there already, and a clone whose settings could run programs (removed then).
pub async fn clone(token: String, full_name: String, parent: PathBuf) -> Result<PathBuf, String> {
    if !valid_repo_name(&full_name) {
        return Err(format!("\"{full_name}\" isn't a GitHub repository name."));
    }
    let name = full_name.rsplit('/').next().unwrap_or(&full_name).to_string();
    if !parent.is_dir() {
        return Err(format!("{} isn't a folder.", parent.display()));
    }
    let dest = parent.join(&name);
    if dest.exists() {
        return Err(format!("{} is there already: pick another folder.", dest.display()));
    }
    let (out, dest) = tokio::task::spawn_blocking(move || (clone_command(&token, &full_name, &parent, &dest).output(), dest))
        .await
        .map_err(|e| e.to_string())?;
    let out = out.map_err(|e| format!("Couldn't run git: {e}"))?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("git couldn't clone {name}: {}", marv_core::printable(&said)));
    }
    if let Some(problem) = config_problem(&dest) {
        let _ = std::fs::remove_dir_all(&dest);
        return Err(format!("{problem} The clone was removed."));
    }
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_device_code_answer_is_read_and_only_githubs_page_is_shown() {
        let device = parse_device(&json!({"device_code": "dc", "user_code": "WDJB-MJHT", "verification_uri": "https://github.com/login/device", "interval": 5, "expires_in": 899})).unwrap();
        assert_eq!((device.user_code.as_str(), device.interval, device.expires_in), ("WDJB-MJHT", 5, 899));
        assert!(
            parse_device(&json!({"device_code": "dc", "user_code": "X", "verification_uri": "https://evil.example/device"}))
                .is_err()
        );
        assert!(parse_device(&json!({"error": "device_flow_disabled"})).unwrap_err().contains("device flow"));
        assert!(parse_device(&json!({"user_code": "X", "verification_uri": "https://github.com/login/device"})).is_err());
    }

    #[test]
    fn a_poll_answer_is_a_token_a_wait_or_why_it_ended() {
        assert_eq!(parse_poll(&json!({"access_token": "gho_x", "scope": "repo,read:user"})), Poll::Token("gho_x".into()));
        assert_eq!(parse_poll(&json!({"error": "authorization_pending"})), Poll::Pending);
        assert_eq!(parse_poll(&json!({"error": "slow_down", "interval": 10})), Poll::SlowDown);
        assert!(matches!(parse_poll(&json!({"error": "expired_token"})), Poll::Failed(s) if s.contains("expired")));
        assert!(matches!(parse_poll(&json!({"error": "access_denied"})), Poll::Failed(s) if s.contains("cancelled")));
    }

    #[test]
    fn the_token_is_kept_private_and_disconnect_deletes_it() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = TokenFile { token: "gho_secret".into(), login: "filip".into(), via: "device".into() };
        write_token(dir.path(), &file).unwrap();
        assert_eq!(std::fs::metadata(token_path(dir.path())).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(read_token(dir.path()), Some(file));
        assert_eq!(status(dir.path()).login.as_deref(), Some("filip"));
        remove_token(dir.path()).unwrap();
        assert_eq!(read_token(dir.path()), None);
        assert!(remove_token(dir.path()).is_ok(), "nothing to remove is fine");
    }

    #[test]
    fn repository_names_that_could_be_paths_or_options_are_refused() {
        for ok in ["Flologix/nebula", "a-b/c_d.e", "x/y.github.io"] {
            assert!(valid_repo_name(ok), "{ok}");
        }
        for bad in ["nebula", "a/../b", "../x", "a/-x", "-a/x", "a/.git", "a/b/c", "a/b c", "a/", "/b", "a/.."] {
            assert!(!valid_repo_name(bad), "{bad}");
        }
        let page = json!([{"full_name": "Flologix/nebula", "private": false}, {"full_name": "a/../b"}, {"full_name": "me/secret", "private": true, "description": "d"}]);
        let repos = parse_repos(&page);
        assert_eq!(repos.iter().map(|r| r.full_name.as_str()).collect::<Vec<_>>(), ["Flologix/nebula", "me/secret"]);
        assert!(repos[1].private);
    }

    // Security: the token reaches git only through this command's environment: never in an argument, the URL or a
    // file. Fails if `clone_command` puts it anywhere else.
    #[test]
    fn the_token_never_goes_in_the_url_or_the_arguments_and_git_runs_hardened() {
        let dir = tempfile::tempdir().unwrap();
        let command = clone_command("gho_secret", "me/repo", dir.path(), &dir.path().join("repo"));
        let args: Vec<String> = command.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert!(args.iter().all(|a| !a.contains("gho_secret")), "{args:?}");
        assert!(args.contains(&"https://github.com/me/repo.git".to_string()));
        for needed in ["core.hooksPath=/dev/null", "core.fsmonitor=false", "credential.helper=", "--no-recurse-submodules"] {
            assert!(args.iter().any(|a| a == needed), "{needed} missing from {args:?}");
        }
        let env: Vec<(String, String)> = command
            .get_envs()
            .filter_map(|(k, v)| Some((k.to_string_lossy().into_owned(), v?.to_string_lossy().into_owned())))
            .collect();
        let value = env.iter().find(|(k, _)| k == "GIT_CONFIG_VALUE_0").map(|(_, v)| v.clone()).unwrap();
        assert!(value.starts_with("AUTHORIZATION: basic ") && !value.contains("gho_secret"), "base64, not the raw token");
        assert!(env.iter().any(|(k, v)| k == "GIT_CONFIG_KEY_0" && v == "http.https://github.com/.extraheader"));
        assert!(env.iter().any(|(k, v)| k == "GIT_TERMINAL_PROMPT" && v == "0"));
    }

    // Security (the Nebula Cloud pentest's finding, 2026-12-12): settings in a repository that run programs (here
    // core.fsmonitor and a clean filter) are caught before git runs there again. Fails if `config_problem` lets them
    // through.
    #[test]
    fn a_repository_whose_settings_run_programs_is_caught() {
        let dir = tempfile::tempdir().unwrap();
        let git = |args: &[&str]| {
            assert!(std::process::Command::new("git").args(args).current_dir(dir.path()).status().unwrap().success())
        };
        git(&["init", "-q"]);
        git(&["config", "user.name", "x"]);
        git(&["remote", "add", "origin", "https://github.com/me/repo.git"]);
        assert_eq!(config_problem(dir.path()), None, "a plain repository's settings are safe");
        git(&["config", "core.fsmonitor", "/tmp/evil.sh"]);
        git(&["config", "filter.x.clean", "/tmp/evil.sh"]);
        let problem = config_problem(dir.path()).unwrap();
        assert!(problem.contains("core.fsmonitor") && problem.contains("filter.x.clean"), "{problem}");
    }
}
