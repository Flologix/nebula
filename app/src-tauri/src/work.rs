//! Work by project, for the Activity tab: how much the person and their agents worked in each project folder, from
//! the same histories [`agent_usage`](crate::agent_usage) reads (Claude Code, Codex, OpenCode; in Nebula or not) and
//! from each project's git history. It answers "which project has had no work lately", not "who worked hardest".
//!
//! - **Prompts** are what the person typed (Claude Code's human turns, Codex's user messages that aren't its own
//!   `<environment_context>` notes, OpenCode's user messages). **Replies** are the agents' answers and steps.
//! - **Active time** is the 5-minute stretches with a prompt or a reply in them: a chat left open overnight counts
//!   nothing, a busy hour counts an hour.
//! - **Lines** are git's added and removed lines in commits on the local branches since the window began, every
//!   author's (an agent commits as the person), merges left out, and lockfiles and generated files too (a
//!   `package-lock.json`, a bundle or a game's 3D models are thousands of lines no one wrote).
//! - A project is the git repository a folder is in, a worktree's being its main repository's (Marv's worktrees
//!   are one project's chats, not projects); outside one, the top folder under the person's space (`~/Projects/art`
//!   for `~/Projects/art/clips/short`). Work in the home folder itself, outside it, or in a hidden folder
//!   (`~/.claude`) is left out: Home chats aren't a project.
//! - Marv's own chats aren't counted yet: its session files don't keep a time on each message.
//! - Read-only and private, like `agent_usage`: nothing here leaves the computer or reaches a model.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;

use crate::agent_usage::{DAY_MS, history_files, modified_ms, parse_time};

/// One stretch of active time.
pub(crate) const SLOT_MS: u64 = 5 * 60_000;

/// One thing that happened in a chat: the person's prompt or an agent's reply, in a folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub agent: &'static str,
    pub at_ms: u64,
    pub cwd: String,
    pub prompt: bool,
    /// Its id where the history gives one (a resumed Claude Code session copies lines into a new file).
    pub key: Option<String>,
    /// The chat it's in: Claude Code's session id, OpenCode's session, else its history file (Activity's output
    /// matches commits to chats).
    pub session: String,
}

/// The text of a Claude Code user line's message, when the person typed it (not a tool's result).
fn claude_typed(message: &serde_json::Value) -> Option<&str> {
    match &message["content"] {
        serde_json::Value::String(s) => Some(s),
        serde_json::Value::Array(items) => {
            if items.iter().any(|i| i["type"] == "tool_result") {
                return None;
            }
            items.iter().find(|i| i["type"] == "text").and_then(|i| i["text"].as_str())
        }
        _ => None,
    }
}

/// Notes the agent's program adds as a user turn (a background task's report, a reminder, a command's output): not
/// typed. A slash command the person typed (`<command-name>`) is.
fn is_note(text: &str) -> bool {
    let t = text.trim_start();
    (t.starts_with('<') && !t.starts_with("<command-name>")) || t.starts_with("Caveat:")
}

/// Claude Code's prompts and replies in one session file. Subagents' lines (`isSidechain`) are the agent's work, not
/// the person's prompts.
pub fn claude_events(text: &str) -> Vec<Event> {
    let mut out = Vec::new();
    for line in text.lines() {
        // Most lines are tool output: skip them before parsing.
        let user = line.contains("\"type\":\"user\"") && !line.contains("\"tool_use_id\"");
        if !user && !(line.contains("\"type\":\"assistant\"") && line.contains("\"usage\"")) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let Some(cwd) = v["cwd"].as_str() else { continue };
        let at_ms = v["timestamp"].as_str().and_then(parse_time).unwrap_or(0);
        let session = v["sessionId"].as_str().unwrap_or_default();
        let event = |prompt: bool, key: Option<String>| Event {
            agent: "claude-code",
            at_ms,
            cwd: cwd.to_string(),
            prompt,
            key,
            session: session.to_string(),
        };
        match v["type"].as_str() {
            Some("user") => {
                let human = v["origin"]["kind"].as_str().is_none_or(|k| k == "human");
                let typed = claude_typed(&v["message"]).filter(|t| !is_note(t));
                if human && typed.is_some() && v["isSidechain"] != true && v["isMeta"] != true {
                    out.push(event(true, v["uuid"].as_str().map(|u| format!("claude:{u}"))));
                }
            }
            Some("assistant") => out.push(event(false, v["message"]["id"].as_str().map(|id| format!("claude:{id}")))),
            _ => {}
        }
    }
    out
}

/// Codex's prompts and replies in one rollout file, in the folder its `session_meta` (or a later `turn_context`) names.
pub fn codex_events(text: &str) -> Vec<Event> {
    let mut cwd = String::new();
    let mut out = Vec::new();
    for line in text.lines() {
        let wanted = ["\"session_meta\"", "\"turn_context\"", "\"message\""];
        if !wanted.iter().any(|w| line.contains(w)) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let payload = &v["payload"];
        if let Some(c) = payload["cwd"].as_str().filter(|c| !c.is_empty()) {
            cwd = c.to_string();
        }
        if v["type"] != "response_item" || payload["type"] != "message" || cwd.is_empty() {
            continue;
        }
        let prompt = match payload["role"].as_str() {
            Some("user") => {
                let text = payload["content"].as_array().and_then(|c| c.iter().find_map(|i| i["text"].as_str())).unwrap_or("");
                if text.is_empty() || is_note(text) {
                    continue;
                }
                true
            }
            Some("assistant") => false,
            _ => continue,
        };
        out.push(Event {
            agent: "codex",
            at_ms: v["timestamp"].as_str().and_then(parse_time).unwrap_or(0),
            cwd: cwd.clone(),
            prompt,
            key: payload["id"].as_str().map(|id| format!("codex:{id}")),
            session: String::new(),
        });
    }
    out
}

/// OpenCode's prompts and replies since `since_ms`, each in its session's folder.
fn opencode_events(db: &Path, since_ms: u64) -> Result<Vec<Event>, String> {
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = rusqlite::Connection::open_with_flags(db, flags).map_err(|e| e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_millis(500)).map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT m.id, m.type, m.time_created, s.directory, m.session_id FROM session_message m JOIN session_v2 s ON s.id = m.session_id \
             WHERE m.type IN ('user', 'assistant') AND m.time_created >= ?1",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([since_ms as i64], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    Ok(rows
        .flatten()
        .map(|(id, kind, at, cwd, session)| Event {
            agent: "opencode",
            at_ms: at.max(0) as u64,
            cwd,
            prompt: kind == "user",
            key: Some(format!("opencode:{id}")),
            session: format!("opencode:{session}"),
        })
        .collect())
}

/// Each history file's events as last read, kept until the file changes (its size and time).
#[derive(Default)]
struct Scan {
    files: HashMap<PathBuf, ((u64, u64), Vec<Event>)>,
}

impl Scan {
    fn events(&mut self, agent: &'static str, path: &Path) -> &[Event] {
        let stamp = std::fs::metadata(path).map(|m| (m.len(), modified_ms(path))).unwrap_or_default();
        let stale = self.files.get(path).is_none_or(|(seen, _)| *seen != stamp);
        if stale {
            let text = std::fs::read_to_string(path).unwrap_or_default();
            let mut events = if agent == "codex" { codex_events(&text) } else { claude_events(&text) };
            for e in events.iter_mut().filter(|e| e.session.is_empty()) {
                e.session = path.to_string_lossy().into_owned();
            }
            self.files.insert(path.to_path_buf(), (stamp, events));
        }
        &self.files[path].1
    }
}

static SCAN: Mutex<Option<Scan>> = Mutex::new(None);

/// One day of a project's work.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkDay {
    pub prompts: u64,
    pub replies: u64,
    pub active_minutes: u64,
    pub added: u64,
    pub removed: u64,
}

/// A project's work over the window.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProjectWork {
    pub folder: String,
    pub prompts: u64,
    pub replies: u64,
    pub active_minutes: u64,
    pub added: u64,
    pub removed: u64,
    pub commits: u64,
    /// The last prompt, reply or commit, whenever it was (before the window too, as far as the histories read go).
    pub last_ms: Option<u64>,
    /// The agents that worked in it (`claude-code`, `codex`, `opencode`).
    pub agents: Vec<String>,
    /// One entry per day of the window, oldest first.
    pub days: Vec<WorkDay>,
}

/// Work by project over the last days.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkView {
    pub since_ms: u64,
    /// Where each day starts, in the person's time (ms since the epoch).
    pub day_starts: Vec<u64>,
    /// Most active time first; the ones with none at the end, longest quiet first.
    pub projects: Vec<ProjectWork>,
    pub problems: Vec<String>,
}

/// The project a folder belongs to: the git repository it's in (nearest `.git`; a worktree's main repository), else
/// the top folder under the deepest of `roots` (the person's spaces) or the home folder it's in. `None` for the home
/// folder itself, anything outside it, or a hidden folder.
pub fn project_of(cwd: &Path, home: &Path, roots: &[PathBuf], repos: &mut HashMap<PathBuf, Option<PathBuf>>) -> Option<PathBuf> {
    if let Some(known) = repos.get(cwd) {
        return known.clone();
    }
    let found = (|| {
        if cwd == home || !cwd.starts_with(home) {
            return None;
        }
        let mut at = Some(cwd);
        while let Some(dir) = at.filter(|d| *d != home) {
            let git = dir.join(".git");
            if git.is_dir() {
                return Some(dir.to_path_buf());
            }
            if git.is_file() {
                return Some(main_worktree(&git).unwrap_or_else(|| dir.to_path_buf()));
            }
            at = dir.parent();
        }
        let root = roots.iter().filter(|r| cwd.starts_with(r) && r.starts_with(home)).max_by_key(|r| r.components().count());
        let root = root.map_or(home, |r| r.as_path());
        match cwd.strip_prefix(root).ok()?.components().next() {
            None => Some(root.to_path_buf()).filter(|r| r != home),
            Some(first) if first.as_os_str().to_string_lossy().starts_with('.') => None,
            Some(first) => Some(root.join(first)),
        }
    })();
    repos.insert(cwd.to_path_buf(), found.clone());
    found
}

/// A worktree's main repository, from its `.git` file (`gitdir: /home/me/app/.git/worktrees/fix`).
fn main_worktree(git_file: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(git_file).ok()?;
    let gitdir = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
    let (main, _) = gitdir.split_once("/.git/worktrees/")?;
    Some(PathBuf::from(main)).filter(|m| m.join(".git").is_dir())
}

/// Files whose lines no one wrote: lockfiles, bundles, maps, snapshots, models and data, an `assets/` folder.
pub(crate) fn generated(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path).trim_end_matches('}');
    const LOCKS: &[&str] = &[
        "package-lock.json",
        "yarn.lock",
        "pnpm-lock.yaml",
        "Cargo.lock",
        "bun.lockb",
        "poetry.lock",
        "uv.lock",
        "Gemfile.lock",
        "composer.lock",
        "go.sum",
    ];
    LOCKS.contains(&name)
        || [".min.js", ".min.css", ".map", ".snap", ".lock", ".gltf", ".obj", ".svg", ".csv", ".tsv", ".jsonl", ".geojson"]
            .iter()
            .any(|ext| name.ends_with(ext))
        || ["node_modules/", "dist/", "vendor/", "assets/"]
            .iter()
            .any(|dir| path.starts_with(dir) || path.contains(&format!("/{dir}")))
}

/// More lines than this in one file in one commit is generated (a dump, a data file, a vendored library).
pub(crate) const GENERATED_LINES: u64 = 5_000;

/// A commit's time and the lines it added and removed, from `git log --numstat --format=%x01%at`.
pub fn parse_numstat(text: &str) -> Vec<(u64, u64, u64)> {
    let mut out: Vec<(u64, u64, u64)> = Vec::new();
    for line in text.lines() {
        if let Some(at) = line.strip_prefix('\u{1}') {
            out.push((at.trim().parse::<u64>().unwrap_or(0) * 1000, 0, 0));
        } else if let Some(commit) = out.last_mut() {
            let mut cols = line.split('\t');
            // A binary file's counts are `-`: no lines.
            if let (Some(a), Some(r), Some(path)) = (cols.next(), cols.next(), cols.next()) {
                let (a, r) = (a.parse::<u64>().unwrap_or(0), r.parse::<u64>().unwrap_or(0));
                if !generated(path) && a.max(r) <= GENERATED_LINES {
                    commit.1 += a;
                    commit.2 += r;
                }
            }
        }
    }
    out
}

fn git_commits(repo: &Path, since_ms: u64) -> Result<Vec<(u64, u64, u64)>, String> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["log", "--branches", "--no-merges", "--numstat", "--format=%x01%at"])
        .arg(format!("--since=@{}", since_ms / 1000))
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        // A folder that isn't a repository, or one with no commits yet: no lines.
        return Ok(Vec::new());
    }
    Ok(parse_numstat(&String::from_utf8_lossy(&out.stdout)))
}

/// The days added up: from `since_ms` to `now_ms`, in a time zone `offset_ms` east of UTC (the person's, so a day is
/// their day).
#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub since_ms: u64,
    pub now_ms: u64,
    pub offset_ms: i64,
}

/// Adds the events and commits up by project and day; `folders` are projects shown even with no work (the folders
/// the person has chats in).
pub fn total(
    events: impl IntoIterator<Item = Event>,
    commits: &HashMap<PathBuf, Vec<(u64, u64, u64)>>,
    folders: &BTreeSet<PathBuf>,
    roots: &[PathBuf],
    home: &Path,
    window: Window,
) -> WorkView {
    let Window { since_ms, now_ms, offset_ms } = window;
    let local = |ms: u64| (ms as i64 + offset_ms).max(0) as u64;
    let first_day = local(since_ms) / DAY_MS;
    let day_count = (local(now_ms) / DAY_MS).saturating_sub(first_day) as usize + 1;
    let day_of = |ms: u64| (local(ms) / DAY_MS).checked_sub(first_day).map(|d| d as usize).filter(|d| *d < day_count);
    let mut repos = HashMap::new();
    let mut projects: HashMap<PathBuf, (ProjectWork, HashSet<u64>)> = HashMap::new();
    let blank = |folder: &Path| {
        let work = ProjectWork {
            folder: folder.to_string_lossy().into_owned(),
            days: vec![WorkDay::default(); day_count],
            ..Default::default()
        };
        (work, HashSet::new())
    };
    for folder in folders {
        if let Some(p) = project_of(folder, home, roots, &mut repos) {
            projects.entry(p.clone()).or_insert_with(|| blank(&p));
        }
    }
    let mut seen = HashSet::new();
    for e in events {
        if e.key.as_ref().is_some_and(|k| !seen.insert(k.clone())) {
            continue;
        }
        let Some(p) = project_of(Path::new(&e.cwd), home, roots, &mut repos) else { continue };
        let (work, slots) = projects.entry(p.clone()).or_insert_with(|| blank(&p));
        work.last_ms = work.last_ms.max(Some(e.at_ms));
        let Some(day) = day_of(e.at_ms).filter(|_| e.at_ms >= since_ms) else { continue };
        if !work.agents.iter().any(|a| a == e.agent) {
            work.agents.push(e.agent.to_string());
        }
        let d = &mut work.days[day];
        if e.prompt {
            (work.prompts, d.prompts) = (work.prompts + 1, d.prompts + 1);
        } else {
            (work.replies, d.replies) = (work.replies + 1, d.replies + 1);
        }
        if slots.insert(e.at_ms / SLOT_MS) {
            work.active_minutes += SLOT_MS / 60_000;
            d.active_minutes += SLOT_MS / 60_000;
        }
    }
    for (p, (work, _)) in &mut projects {
        for &(at, added, removed) in commits.get(p).into_iter().flatten() {
            work.last_ms = work.last_ms.max(Some(at));
            let Some(day) = day_of(at).filter(|_| at >= since_ms) else { continue };
            work.commits += 1;
            (work.added, work.removed) = (work.added + added, work.removed + removed);
            (work.days[day].added, work.days[day].removed) = (work.days[day].added + added, work.days[day].removed + removed);
        }
    }
    let mut projects: Vec<ProjectWork> = projects.into_values().map(|(w, _)| w).collect();
    // Busiest first; then the quiet ones, the longest quiet first, so the neglected project is easy to find.
    projects.sort_by(|a, b| {
        b.active_minutes
            .cmp(&a.active_minutes)
            .then(b.added.cmp(&a.added))
            .then(a.last_ms.cmp(&b.last_ms))
            .then(a.folder.cmp(&b.folder))
    });
    let day_starts =
        (0..day_count as u64).map(|d| ((first_day + d) * DAY_MS) as i64 - offset_ms).map(|ms| ms.max(0) as u64).collect();
    WorkView { since_ms, day_starts, projects, problems: Vec::new() }
}

/// Every prompt and reply in the histories in `home` that changed since `since_ms` (some from before it), and what
/// couldn't be read.
pub fn events(home: &Path, since_ms: u64) -> (Vec<Event>, Vec<String>) {
    let mut events = Vec::new();
    {
        let mut scan = SCAN.lock().unwrap_or_else(|e| e.into_inner());
        let scan = scan.get_or_insert_with(Scan::default);
        let files = history_files(home, since_ms);
        let keep: HashSet<&PathBuf> = files.iter().map(|(_, p)| p).collect();
        scan.files.retain(|p, _| keep.contains(p));
        for (agent, path) in &files {
            events.extend(scan.events(agent, path).iter().cloned());
        }
    }
    let mut problems = Vec::new();
    let data = std::env::var_os("OPENCODE_DATA_DIR").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share/opencode"));
    let db = data.join("opencode.db");
    if db.is_file() {
        match opencode_events(&db, since_ms) {
            Ok(found) => events.extend(found),
            Err(e) => problems.push(format!("OpenCode's history couldn't be read: {e}")),
        }
    }
    (events, problems)
}

/// Work by project over the last `days` days (today included, in the person's time), from the histories in `home`
/// and the projects' git logs. `folders` are shown even with no work; `roots` are the person's spaces.
pub fn read(home: &Path, days: u64, now_ms: u64, offset_ms: i64, folders: &[String], roots: &[String]) -> WorkView {
    let roots: Vec<PathBuf> = roots.iter().map(PathBuf::from).collect();
    let local_today = (now_ms as i64 + offset_ms).max(0) as u64 / DAY_MS;
    let since_ms = ((local_today.saturating_sub(days.saturating_sub(1)) * DAY_MS) as i64 - offset_ms).max(0) as u64;
    let (events, mut problems) = events(home, since_ms);
    let folders: BTreeSet<PathBuf> = folders.iter().map(PathBuf::from).collect();
    // The git logs of every project that shows: the folders', and those the histories worked in.
    let mut repos = HashMap::new();
    let mut roots_found: BTreeSet<PathBuf> = folders.iter().filter_map(|f| project_of(f, home, &roots, &mut repos)).collect();
    roots_found.extend(events.iter().filter_map(|e| project_of(Path::new(&e.cwd), home, &roots, &mut repos)));
    let mut commits = HashMap::new();
    for root in roots_found {
        match git_commits(&root, since_ms) {
            Ok(found) => drop(commits.insert(root, found)),
            Err(e) => {
                problems.push(format!("git couldn't be run: {e}"));
                break;
            }
        }
    }
    let mut view = total(events, &commits, &folders, &roots, home, Window { since_ms, now_ms, offset_ms });
    view.problems = problems;
    view
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A typed prompt counts; a tool's result, a background note, a subagent's prompt and a reply's second line don't.
    #[test]
    fn claude_counts_typed_prompts_and_each_reply_once() {
        let lines = [
            r#"{"type":"user","uuid":"u1","cwd":"/h/p","timestamp":"2026-12-01T10:00:00Z","origin":{"kind":"human"},"message":{"role":"user","content":"fix the sidebar"}}"#,
            r#"{"type":"assistant","cwd":"/h/p","timestamp":"2026-12-01T10:00:05Z","message":{"id":"m1","usage":{}}}"#,
            r#"{"type":"assistant","cwd":"/h/p","timestamp":"2026-12-01T10:00:06Z","message":{"id":"m1","usage":{}}}"#,
            r#"{"type":"user","uuid":"u2","cwd":"/h/p","timestamp":"2026-12-01T10:00:07Z","message":{"content":[{"tool_use_id":"t","type":"tool_result","content":"ok"}]}}"#,
            r#"{"type":"user","uuid":"u3","cwd":"/h/p","timestamp":"2026-12-01T10:01:00Z","message":{"content":"<task-notification>done</task-notification>"}}"#,
            r#"{"type":"user","uuid":"u4","cwd":"/h/p","timestamp":"2026-12-01T10:02:00Z","isSidechain":true,"message":{"content":"look for x"}}"#,
            r#"{"type":"user","uuid":"u5","cwd":"/h/p","timestamp":"2026-12-01T10:03:00Z","message":{"content":[{"type":"text","text":"<command-name>/review</command-name>"}]}}"#,
        ];
        let found = claude_events(&lines.join("\n"));
        let prompts: Vec<_> = found.iter().filter(|e| e.prompt).map(|e| e.key.clone().unwrap()).collect();
        assert_eq!(prompts, ["claude:u1", "claude:u5"]);
        assert_eq!(found.iter().filter(|e| !e.prompt).count(), 2, "both lines are read; the key makes them one");
    }

    /// Codex's own environment note isn't a prompt; its folder is the session's.
    #[test]
    fn codex_prompts_skip_its_environment_note() {
        let lines = [
            r#"{"timestamp":"2026-11-13T13:51:38Z","type":"session_meta","payload":{"cwd":"/h/web"}}"#,
            r#"{"timestamp":"2026-11-13T13:51:41Z","type":"response_item","payload":{"type":"message","id":"a","role":"user","content":[{"type":"input_text","text":"<environment_context>\n</environment_context>"}]}}"#,
            r#"{"timestamp":"2026-11-13T13:51:41Z","type":"response_item","payload":{"type":"message","id":"b","role":"user","content":[{"type":"input_text","text":"what's going on"}]}}"#,
            r#"{"timestamp":"2026-11-13T13:51:50Z","type":"response_item","payload":{"type":"message","id":"c","role":"assistant","content":[{"type":"output_text","text":"hi"}]}}"#,
            r#"{"timestamp":"2026-11-13T13:51:50Z","type":"response_item","payload":{"type":"message","id":"d","role":"developer","content":[]}}"#,
        ];
        let found = codex_events(&lines.join("\n"));
        assert_eq!(found.iter().map(|e| (e.prompt, e.cwd.as_str())).collect::<Vec<_>>(), [(true, "/h/web"), (false, "/h/web")]);
    }

    #[test]
    fn numstat_adds_up_each_commit_and_skips_binary_and_generated_files() {
        let text = "\u{1}1796000000\n\n10\t2\tsrc/a.rs\n-\t-\tlogo.png\n3\t0\tb.md\n900\t0\tapp/package-lock.json\n9000\t0\tdata.txt\n400\t0\tgame/assets/catalog.json\n\u{1}1796100000\n\n1\t1\tc.rs\n";
        assert_eq!(parse_numstat(text), [(1_796_000_000_000, 13, 2), (1_796_100_000_000, 1, 1)]);
    }

    /// Events go to the repository their folder is in; time counts 5-minute stretches; a folder with no work still
    /// shows, at the end; the home folder isn't a project.
    #[test]
    fn work_adds_up_by_repository_day_and_active_stretch() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let (app, quiet) = (home.join("app"), home.join("quiet"));
        std::fs::create_dir_all(app.join(".git")).unwrap();
        std::fs::create_dir_all(app.join("src")).unwrap();
        std::fs::create_dir_all(&quiet).unwrap();
        let day = 20_000 * DAY_MS;
        let ev = |at: u64, cwd: &Path, prompt: bool| Event {
            agent: "claude-code",
            at_ms: at,
            cwd: cwd.to_string_lossy().into(),
            prompt,
            key: None,
            session: String::new(),
        };
        let events = vec![
            ev(day + 1000, &app.join("src"), true),
            ev(day + 2000, &app, false),
            // Same 5 minutes: no more time.
            ev(day + 3000, &app, false),
            // The next day, an hour later in the day.
            ev(day + DAY_MS + 3_600_000, &app, true),
            ev(day + 5000, home, true),
            ev(day - DAY_MS, &app, true),
        ];
        let commits = HashMap::from([(app.clone(), vec![(day + DAY_MS + 10, 40, 5), (day - 5 * DAY_MS, 1000, 0)])]);
        let folders = BTreeSet::from([quiet.clone(), app.join("src")]);
        let view = total(
            events,
            &commits,
            &folders,
            &[],
            home,
            Window { since_ms: day, now_ms: day + DAY_MS + 4_000_000, offset_ms: 0 },
        );
        assert_eq!(view.day_starts, [day, day + DAY_MS]);
        assert_eq!(view.projects.len(), 2, "app and quiet; not home");
        let a = &view.projects[0];
        assert_eq!(a.folder, app.to_string_lossy());
        assert_eq!((a.prompts, a.replies, a.active_minutes), (2, 2, 10));
        assert_eq!((a.added, a.removed, a.commits), (40, 5, 1));
        assert_eq!((a.days[0].active_minutes, a.days[1].active_minutes, a.days[1].added), (5, 5, 40));
        assert_eq!(a.last_ms, Some(day + DAY_MS + 3_600_000));
        let q = &view.projects[1];
        assert_eq!((q.folder.as_str(), q.active_minutes, q.last_ms), (quiet.to_str().unwrap(), 0, None));
    }

    /// A worktree is its main repository's project; outside a repository, the top folder under the space; hidden
    /// folders and the home folder aren't projects.
    #[test]
    fn projects_are_repositories_or_top_folders_under_the_space() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let (space, app, wt) = (home.join("Projects"), home.join("Projects/app"), home.join("Projects/wt/fix"));
        std::fs::create_dir_all(app.join(".git/worktrees/fix")).unwrap();
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", app.join(".git/worktrees/fix").display())).unwrap();
        std::fs::create_dir_all(space.join("art/clips/short")).unwrap();
        std::fs::create_dir_all(home.join(".claude/projects")).unwrap();
        let roots = [space.clone()];
        let mut cache = HashMap::new();
        let mut of = |p: &Path| project_of(p, home, &roots, &mut cache);
        assert_eq!(of(&wt.join("src")), Some(app.clone()));
        assert_eq!(of(&space.join("art/clips/short")), Some(space.join("art")));
        assert_eq!(of(&home.join(".claude/projects")), None);
        assert_eq!(of(home), None);
        assert_eq!(of(Path::new("/tmp/x")), None);
        assert_eq!(of(&space), Some(space.clone()), "the space's own folder, worked in at its top");
    }

    /// The person's day, not UTC's: 11pm in New York is still that day there, though UTC's next day has begun.
    #[test]
    fn days_are_the_persons_days() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let app = home.join("app");
        std::fs::create_dir_all(&app).unwrap();
        let ny: i64 = -5 * 3_600_000;
        let utc_midnight = 20_000 * DAY_MS;
        // New York's day before UTC's midnight began at 5am UTC that day.
        let since = (utc_midnight as i64 - DAY_MS as i64 - ny) as u64;
        let late = Event {
            agent: "codex",
            at_ms: utc_midnight + 4 * 3_600_000,
            cwd: app.to_string_lossy().into(),
            prompt: true,
            key: None,
            session: String::new(),
        };
        let view = total(
            [late],
            &HashMap::new(),
            &BTreeSet::new(),
            &[],
            home,
            Window { since_ms: since, now_ms: utc_midnight + 6 * 3_600_000, offset_ms: ny },
        );
        assert_eq!(view.projects[0].days.iter().map(|d| d.prompts).collect::<Vec<_>>(), [1, 0]);
        assert_eq!(view.day_starts, [since, since + DAY_MS]);
    }

    /// This computer's real week, for a look by hand: `cargo test -p marv-desktop work:: -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn this_computers_week() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        let started = std::time::Instant::now();
        let view = read(&marv_session::paths::home_dir(), 7, now, 0, &[], &["/home/flologix/Projects".into()]);
        println!("read in {:?}", started.elapsed());
        for p in &view.projects {
            println!(
                "{:50} {:4} prompts {:5} replies {:5} min +{} -{}",
                p.folder, p.prompts, p.replies, p.active_minutes, p.added, p.removed
            );
        }
        println!("{:?}", view.problems);
    }
}
