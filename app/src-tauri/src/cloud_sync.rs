//! Desktop ↔ Cloud sync, step 1: the person's desktop chats, listed and readable on Nebula Cloud under the project
//! cloned from the same GitHub repository. Only the chat list and the conversations go; files never do (work moves
//! through GitHub).
//!
//! - **Off until the person turns it on, per repository** (Settings › Account). A chat is sent only when its folder's
//!   `origin` is a GitHub repository the person switched on ([`synced`]): never a folder with no GitHub remote, a Home
//!   chat (the home folder isn't a project), a private chat ("other chats can't read it") or a triage chat.
//! - **A project is its repository**, not its folder: `github.com/owner/name`, lowercased, from any form of remote
//!   ([`github_repo`]). The repository's URL goes as git has it; Cloud files the chat by the same rule.
//! - **The account's own sign-in**: each call carries the desktop's Flologix account token (`plan.json`), from Rust.
//!   Cloud answers 401 (not signed in) or 403 (no Cloud access): the sender waits and says so in Settings.
//! - **What a conversation is** here: what the person and the agent said to each other, read from the agent's own
//!   history ([`crate::handoff::conversation`]: Marv, Claude Code, Codex, OpenCode), one page event each
//!   (`user_message`, `assistant`). Tool calls aren't carried. Cloud keeps how many it has; sending resumes there.
//! - **Limits** (Cloud's): 500 chats a device, an event at most 256 KB (a longer message is cut in the middle, and
//!   says so), a conversation at most 4 MB (then that chat is no longer sent).
//! - **Turning a repository off** sends the list without its chats: Cloud forgets them, with their conversations.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::handoff::{Said, Who};

pub const BASE_URL: &str = "https://cloud.flologixai.com";
/// How often the sender looks: a turn's end reaches Cloud within this.
pub const LOOK: std::time::Duration = std::time::Duration::from_secs(30);
/// How often the list is sent again while a synced chat is busy (its `busy` and `last`), when nothing else changed.
pub const BUSY_EVERY_MS: u64 = 60_000;
/// Cloud's limits.
pub const MAX_CHATS: usize = 500;
pub const MAX_EVENT_BYTES: usize = 256 * 1024;
pub const MAX_CHAT_BYTES: usize = 4 * 1024 * 1024;
/// One events call's size at most.
const BATCH_BYTES: usize = 1024 * 1024;

/// The sync's settings, kept with the app's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncSettings {
    /// This computer, as Cloud knows it: made once, never shown.
    pub device: String,
    /// Its name on Cloud ("Filip's laptop"): the host name until the person changes it.
    pub name: String,
    /// The repositories switched on (`github.com/owner/name`).
    #[serde(default)]
    pub repos: Vec<String>,
}

/// `url` (a git remote: https, `git@github.com:`, `ssh://`, with or without `.git` or a login) as the repository it
/// names, `github.com/owner/name` lowercased; None for anything that isn't a GitHub repository.
pub fn github_repo(url: &str) -> Option<String> {
    let url = url.trim();
    let (host, path) = match url.split_once("://") {
        Some((_, rest)) => {
            let (authority, path) = rest.split_once('/')?;
            let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
            (host.split(':').next()?, path)
        }
        // scp-like: [user@]host:owner/name
        None => {
            let (authority, path) = url.split_once(':')?;
            if authority.contains('/') {
                return None;
            }
            (authority.rsplit_once('@').map_or(authority, |(_, h)| h), path)
        }
    };
    let host = host.to_ascii_lowercase();
    if host != "github.com" && host != "www.github.com" {
        return None;
    }
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut parts = path.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    (parts.next().is_none() && ok(owner) && ok(name))
        .then(|| format!("github.com/{}/{}", owner.to_ascii_lowercase(), name.to_ascii_lowercase()))
}

/// Whether Cloud takes `id` as a chat's id: 8 to 64 of `[A-Za-z0-9-]`.
pub fn valid_id(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A desktop chat as Cloud lists it (its fields exactly: Cloud refuses others).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DesktopChat {
    pub id: String,
    pub repo: String,
    pub subpath: String,
    pub title: String,
    pub agent: Option<String>,
    pub created: u64,
    pub last: u64,
    pub busy: bool,
}

/// A chat as the sender sees it, before [`synced`] decides.
#[derive(Debug, Clone, Default)]
pub struct Candidate {
    pub id: String,
    pub title: String,
    /// The agent's id (`claude-code`, `codex`…); None for Marv.
    pub agent: Option<String>,
    pub created: u64,
    pub last: u64,
    pub busy: bool,
    /// "Private: other chats can't read it."
    pub private: bool,
    /// A Home chat (the home folder) or a triage chat: not a project's.
    pub not_a_project: bool,
    /// Its folder's `origin`, as git has it; None without one.
    pub remote: Option<String>,
    /// Its folder below the repository's top ("" at the top).
    pub subpath: String,
}

/// The chats that may go to Cloud: each in a GitHub repository in `on`, and none private, at home or a triage chat;
/// the most recently active first, at most [`MAX_CHATS`].
pub fn synced(candidates: &[Candidate], on: &[String]) -> Vec<DesktopChat> {
    let mut out: Vec<DesktopChat> = candidates
        .iter()
        .filter(|c| !c.private && !c.not_a_project && valid_id(&c.id))
        .filter_map(|c| {
            let remote = c.remote.as_deref()?;
            let repo = github_repo(remote)?;
            on.contains(&repo).then(|| DesktopChat {
                id: c.id.clone(),
                repo: remote.to_string(),
                subpath: c.subpath.clone(),
                title: marv_core::printable(&c.title).chars().take(200).collect(),
                agent: c.agent.clone(),
                created: c.created,
                last: c.last.max(c.created),
                busy: c.busy,
            })
        })
        .collect();
    out.sort_by(|a, b| b.last.cmp(&a.last).then_with(|| a.id.cmp(&b.id)));
    out.truncate(MAX_CHATS);
    out
}

/// The GitHub repositories among `candidates` (what Settings offers to switch on), each with how many chats it has.
pub fn repos_among(candidates: &[Candidate]) -> Vec<(String, usize)> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for c in candidates.iter().filter(|c| !c.private && !c.not_a_project) {
        if let Some(repo) = c.remote.as_deref().and_then(github_repo) {
            *counts.entry(repo).or_default() += 1;
        }
    }
    let mut out: Vec<(String, usize)> = counts.into_iter().collect();
    out.sort();
    out
}

/// A conversation as page events, one for each message: the person's a `user_message`, the agent's an `assistant`.
/// A message over [`MAX_EVENT_BYTES`] is cut in the middle, and says so.
pub fn events(said: &[Said]) -> Vec<Value> {
    said.iter()
        .map(|s| {
            let kind = if s.who == Who::Person { "user_message" } else { "assistant" };
            json!({"type": kind, "text": fit(&s.text, MAX_EVENT_BYTES - 1024)})
        })
        .collect()
}

/// `text` within `max` bytes: cut in the middle, saying how much.
fn fit(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let keep = max / 2 - 64;
    let mut start = keep;
    while !text.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = text.len() - keep;
    while !text.is_char_boundary(end) {
        end += 1;
    }
    let (head, tail) = (&text[..start], &text[end..]);
    format!("{head}\n[… {} bytes left out …]\n{tail}", text.len() - head.len() - tail.len())
}

/// The events from `from` to send in one call: at most [`BATCH_BYTES`] (always one, if any). None once the
/// conversation would pass [`MAX_CHAT_BYTES`] on Cloud.
pub fn batch(events: &[Value], from: usize) -> Option<std::ops::Range<usize>> {
    let size = |e: &Value| e.to_string().len();
    let sent: usize = events[..from.min(events.len())].iter().map(size).sum();
    let mut end = from;
    let mut bytes = 0;
    while end < events.len() {
        let next = size(&events[end]);
        if sent + bytes + next > MAX_CHAT_BYTES {
            return (end > from).then_some(from..end);
        }
        if end > from && bytes + next > BATCH_BYTES {
            break;
        }
        bytes += next;
        end += 1;
    }
    Some(from..end)
}

/// Why a call to Cloud didn't go through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncError {
    /// 401: the desktop isn't signed in to an account Cloud knows.
    SignedOut,
    /// 403: the account has no Cloud access.
    NoAccess,
    /// 400 on events: the conversation is at Cloud's limit.
    TooBig,
    /// No answer, or one that couldn't be read.
    Offline(String),
}

impl SyncError {
    /// For Settings.
    pub fn text(&self) -> String {
        match self {
            Self::SignedOut => "Nebula Cloud doesn't know this sign-in: sign in again under Settings › Account.".into(),
            Self::NoAccess => "This account has no Nebula Cloud access, so nothing is sent.".into(),
            Self::TooBig => "A conversation reached Nebula Cloud's 4 MB limit: it's no longer sent.".into(),
            Self::Offline(why) => format!("Nebula Cloud couldn't be reached ({why}): trying again."),
        }
    }
}

/// Cloud's desktop endpoints, with the account's token.
pub struct Client {
    http: reqwest::Client,
    base: String,
    token: String,
}

impl Client {
    pub fn new(base: &str, token: &str) -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(60))
            .connect_timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_default();
        Self { http, base: base.trim_end_matches('/').to_string(), token: token.to_string() }
    }

    async fn call(&self, request: reqwest::RequestBuilder) -> Result<Value, SyncError> {
        let response = request.bearer_auth(&self.token).send().await.map_err(|e| SyncError::Offline(short(&e)))?;
        match response.status().as_u16() {
            401 => return Err(SyncError::SignedOut),
            403 => return Err(SyncError::NoAccess),
            400 => return Err(SyncError::TooBig),
            s if !(200..300).contains(&s) => return Err(SyncError::Offline(format!("HTTP {s}"))),
            _ => {}
        }
        response.json().await.map_err(|e| SyncError::Offline(short(&e)))
    }

    /// Replaces this device's list on Cloud; how many it kept.
    pub async fn chats(&self, device: &str, name: &str, chats: &[DesktopChat]) -> Result<u64, SyncError> {
        let body = json!({"device": device, "name": name, "chats": chats});
        let answer = self.call(self.http.post(format!("{}/api/desktop/chats", self.base)).json(&body)).await?;
        Ok(answer.get("kept").and_then(Value::as_u64).unwrap_or(0))
    }

    /// How many events Cloud keeps for each of this device's chats.
    pub async fn state(&self, device: &str) -> Result<HashMap<String, u64>, SyncError> {
        let request = self.http.get(format!("{}/api/desktop/state", self.base)).query(&[("device", device)]);
        let answer = self.call(request).await?;
        Ok(answer
            .get("chats")
            .and_then(Value::as_object)
            .map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_u64()?))).collect())
            .unwrap_or_default())
    }

    /// Appends `events` at `offset`; how many Cloud keeps now (the next offset, whether these went in or not).
    pub async fn events(&self, device: &str, chat: &str, offset: u64, events: &[Value]) -> Result<u64, SyncError> {
        let body = json!({"device": device, "chat": chat, "offset": offset, "events": events});
        let answer = self.call(self.http.post(format!("{}/api/desktop/events", self.base)).json(&body)).await?;
        answer.get("lines").and_then(Value::as_u64).ok_or_else(|| SyncError::Offline("no count in the answer".into()))
    }
}

fn short(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "timed out".into()
    } else if e.is_connect() {
        "no connection".into()
    } else {
        "a broken answer".into()
    }
}

/// What Settings shows under "Nebula Cloud sync": how the last look went (None: nothing to say).
pub static STATUS: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// Wakes the sender at once (sync switched on, a repository changed).
pub static NUDGE: tokio::sync::Notify = tokio::sync::Notify::const_new();

fn say(status: Option<String>) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = status;
}

/// The folder's repository: its `origin` as git has it, and the folder below the repository's top ("" at the top).
/// None without a repository or an `origin`.
pub fn locate(folder: &std::path::Path) -> Option<(String, String)> {
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
    };
    let remote = git(&["remote", "get-url", "origin"])?;
    let prefix = git(&["rev-parse", "--show-prefix"]).unwrap_or_default();
    Some((remote, prefix.trim_end_matches('/').to_string()))
}

/// One of the desktop's chats, for the sender.
#[derive(Debug, Clone)]
pub struct Row {
    /// Its remote and subpath are filled in by [`locate`].
    pub candidate: Candidate,
    /// Its folder (a worktree chat's own folder, not its worktree: the repository is the same).
    pub folder: std::path::PathBuf,
}

/// The desktop, as the sender reads it.
pub trait Host: Send + Sync + 'static {
    fn settings(&self) -> Option<SyncSettings>;
    /// The account's token (`plan.json`); None signed out.
    fn token(&self) -> Option<String>;
    fn rows(&self) -> Vec<Row>;
    /// Chat `id`'s conversation from its agent's own history (blocking: files are read).
    fn conversation(&self, id: &str) -> Option<Vec<Said>>;
}

/// The sender's memory between looks.
#[derive(Default)]
pub struct Run {
    /// The list last sent (without `last`), and when: sent again when it changes.
    listed: Option<String>,
    listed_at: u64,
    /// Where each chat's sending resumes (Cloud's count), once asked.
    offsets: Option<HashMap<String, u64>>,
    /// The chats read since the app started, and those busy at the last look (read again once more after).
    read: std::collections::HashSet<String>,
    busy: std::collections::HashSet<String>,
    /// At Cloud's 4 MB: no longer sent.
    full: std::collections::HashSet<String>,
    /// Each folder's repository, looked up at most every 5 minutes.
    located: HashMap<std::path::PathBuf, (Option<(String, String)>, u64)>,
    /// Failed looks in a row (the wait doubles).
    failures: u32,
}

/// One look: the list when it changed (or while a chat is busy), then each conversation's new events. How long to
/// wait before the next.
pub async fn once<H: Host>(host: std::sync::Arc<H>, run: &mut Run, base: &str, now_ms: u64) -> std::time::Duration {
    let settings = host.settings().unwrap_or_default();
    let had_list = run.listed.as_deref().is_some_and(|l| l != "[]");
    if settings.repos.is_empty() && !had_list {
        say(None);
        return LOOK;
    }
    let Some(token) = host.token() else {
        say(Some("Sign in under Settings › Account to sync chats to Nebula Cloud.".into()));
        return LOOK;
    };
    let client = Client::new(base, &token);
    match send(host, run, &client, &settings, now_ms).await {
        Ok(()) => {
            run.failures = 0;
            say(None);
            LOOK
        }
        Err(e) => {
            say(Some(e.text()));
            run.failures = (run.failures + 1).min(5);
            match e {
                SyncError::SignedOut | SyncError::NoAccess => std::time::Duration::from_secs(600),
                _ => LOOK * 2u32.pow(run.failures).min(20),
            }
        }
    }
}

async fn send<H: Host>(
    host: std::sync::Arc<H>,
    run: &mut Run,
    client: &Client,
    settings: &SyncSettings,
    now_ms: u64,
) -> Result<(), SyncError> {
    // Each folder's repository (git runs: off the async threads).
    let mut rows = host.rows();
    let stale: Vec<std::path::PathBuf> = rows
        .iter()
        .filter(|r| !r.candidate.not_a_project)
        .map(|r| r.folder.clone())
        .filter(|f| run.located.get(f).is_none_or(|(_, at)| now_ms.saturating_sub(*at) > 5 * 60_000))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let found = tokio::task::spawn_blocking(move || stale.into_iter().map(|f| (locate(&f), f)).collect::<Vec<_>>())
        .await
        .unwrap_or_default();
    for (where_, folder) in found {
        run.located.insert(folder, (where_, now_ms));
    }
    for row in &mut rows {
        if let Some((Some((remote, subpath)), _)) = run.located.get(&row.folder) {
            row.candidate.remote = Some(remote.clone());
            row.candidate.subpath = subpath.clone();
        }
    }
    let candidates: Vec<Candidate> = rows.into_iter().map(|r| r.candidate).collect();
    let chats = synced(&candidates, &settings.repos);
    // The list: when it changed, every minute while a chat is busy, and every ten minutes anyway.
    let shape = serde_json::to_string(&chats.iter().map(|c| DesktopChat { last: 0, ..c.clone() }).collect::<Vec<_>>())
        .unwrap_or_default();
    let busy = chats.iter().any(|c| c.busy);
    let since = now_ms.saturating_sub(run.listed_at);
    if run.listed.as_deref() != Some(shape.as_str()) || (busy && since >= BUSY_EVERY_MS) || since >= 10 * 60_000 {
        client.chats(&settings.device, &settings.name, &chats).await?;
        run.listed = Some(shape);
        run.listed_at = now_ms;
    }
    if chats.is_empty() {
        return Ok(());
    }
    if run.offsets.is_none() {
        run.offsets = Some(client.state(&settings.device).await?);
    }
    for chat in &chats {
        let fresh = !run.read.contains(&chat.id) || chat.busy || run.busy.contains(&chat.id);
        if !fresh || run.full.contains(&chat.id) {
            continue;
        }
        let (reader, id) = (host.clone(), chat.id.clone());
        let Some(said) = tokio::task::spawn_blocking(move || reader.conversation(&id)).await.ok().flatten() else {
            run.read.insert(chat.id.clone());
            continue;
        };
        let events = events(&said);
        let offsets = run.offsets.get_or_insert_with(HashMap::new);
        let mut offset = offsets.get(&chat.id).copied().unwrap_or(0);
        // A few calls a look at most: a long conversation goes over several looks.
        for _ in 0..8 {
            let from = offset as usize;
            if from >= events.len() {
                break;
            }
            let Some(range) = batch(&events, from) else {
                run.full.insert(chat.id.clone());
                break;
            };
            match client.events(&settings.device, &chat.id, offset, &events[range]).await {
                Ok(kept) if kept == offset => break,
                Ok(kept) => offset = kept,
                Err(SyncError::TooBig) => {
                    run.full.insert(chat.id.clone());
                    break;
                }
                Err(e) => {
                    offsets.insert(chat.id.clone(), offset);
                    return Err(e);
                }
            }
        }
        run.offsets.get_or_insert_with(HashMap::new).insert(chat.id.clone(), offset);
        run.read.insert(chat.id.clone());
    }
    run.busy = chats.iter().filter(|c| c.busy).map(|c| c.id.clone()).collect();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_repository_is_its_github_name_from_any_remote_form() {
        for url in [
            "https://github.com/Flologix/Nebula.git",
            "https://github.com/flologix/nebula",
            "https://filip:tok@github.com/Flologix/nebula/",
            "git@github.com:Flologix/nebula.git",
            "ssh://git@github.com/Flologix/nebula.git",
            "ssh://git@github.com:22/Flologix/nebula",
            "git://github.com/Flologix/nebula.git",
        ] {
            assert_eq!(github_repo(url).as_deref(), Some("github.com/flologix/nebula"), "{url}");
        }
        for url in [
            "https://gitlab.com/flologix/nebula.git",
            "git@gitlab.com:flologix/nebula.git",
            "https://github.com/flologix",
            "https://github.com/flologix/nebula/tree/main",
            "/home/filip/repos/nebula.git",
            "../nebula",
            "https://evil.com/github.com/flologix/nebula",
            "https://github.com.evil.com/flologix/nebula",
        ] {
            assert_eq!(github_repo(url), None, "{url}");
        }
    }

    fn chat(id: &str, remote: Option<&str>) -> Candidate {
        Candidate {
            id: id.into(),
            title: format!("chat {id}"),
            created: 10,
            last: 20,
            remote: remote.map(String::from),
            ..Candidate::default()
        }
    }

    /// **Nothing goes to Cloud that the person didn't switch on**: only chats in a GitHub repository switched on, and
    /// never a private, Home or triage chat, or one with no GitHub remote. Remove a filter in `synced` and this fails.
    #[test]
    fn only_chats_in_a_repository_switched_on_are_sent() {
        let on = vec!["github.com/flologix/nebula".to_string()];
        let mut private = chat("private-chat-1", Some("git@github.com:Flologix/nebula.git"));
        private.private = true;
        let mut home = chat("home-chat-0001", Some("git@github.com:Flologix/nebula.git"));
        home.not_a_project = true;
        let chats = vec![
            chat("synced-chat-01", Some("git@github.com:Flologix/nebula.git")),
            chat("other-repo-001", Some("https://github.com/flologix/nebula-cloud")),
            chat("no-remote-0001", None),
            chat("gitlab-chat-01", Some("https://gitlab.com/flologix/nebula")),
            chat("bad id!", Some("git@github.com:Flologix/nebula.git")),
            private,
            home,
        ];
        let sent: Vec<String> = synced(&chats, &on).into_iter().map(|c| c.id).collect();
        assert_eq!(sent, ["synced-chat-01"]);
        assert!(synced(&chats, &[]).is_empty(), "off by default: nothing switched on sends nothing");
    }

    #[test]
    fn a_synced_chat_carries_its_remote_as_git_has_it_and_is_listed_newest_first() {
        let on = vec!["github.com/flologix/nebula".to_string()];
        let mut older = chat("older-chat-001", Some("git@github.com:Flologix/nebula.git"));
        older.last = 5;
        older.subpath = "app".into();
        let newer = chat("newer-chat-001", Some("https://github.com/Flologix/nebula"));
        let sent = synced(&[older, newer], &on);
        assert_eq!(sent[0].id, "newer-chat-001");
        assert_eq!(sent[1].repo, "git@github.com:Flologix/nebula.git");
        assert_eq!((sent[1].subpath.as_str(), sent[1].last), ("app", 10), "last is never before created");
    }

    #[test]
    fn settings_offer_each_github_repository_once_with_its_chats() {
        let chats = [
            chat("a-chat-000001", Some("git@github.com:Flologix/nebula.git")),
            chat("b-chat-000001", Some("https://github.com/flologix/nebula")),
            chat("c-chat-000001", None),
        ];
        assert_eq!(repos_among(&chats), [("github.com/flologix/nebula".to_string(), 2)]);
    }

    #[test]
    fn a_conversation_is_one_event_a_message_and_a_long_one_is_cut() {
        let long = "x".repeat(MAX_EVENT_BYTES * 2);
        let said = [Said { who: Who::Person, text: "hi".into() }, Said { who: Who::Agent, text: long }];
        let events = events(&said);
        assert_eq!(events[0], json!({"type": "user_message", "text": "hi"}));
        assert_eq!(events[1]["type"], "assistant");
        assert!(events[1].to_string().len() <= MAX_EVENT_BYTES);
        assert!(events[1]["text"].as_str().unwrap().contains("bytes left out"));
    }

    #[test]
    fn batches_stay_under_a_call_and_stop_at_the_conversation_limit() {
        let event = json!({"type": "assistant", "text": "y".repeat(200 * 1024)});
        let events = vec![event; 30];
        let first = batch(&events, 0).unwrap();
        assert_eq!(first, 0..5, "about 1 MB a call");
        // 4 MB on Cloud holds 20 of these: the batch that would pass it stops short, and after it nothing goes.
        assert_eq!(batch(&events, 15), Some(15..20));
        assert_eq!(batch(&events, 20), None);
        assert_eq!(batch(&events[..3], 3), Some(3..3), "nothing new: an empty range");
    }
}
