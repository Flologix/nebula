//! Output, for the Activity tab: what the agents' work came to, against the person's own past, not against a guess at
//! how long it would have taken by hand (that guess can't be made: it depends on who's doing it). Each number is this
//! window's beside the one before it, from the same histories [`work`](crate::work) and
//! [`agent_usage`](crate::agent_usage) read and each project's git log.
//!
//! - **An accepted change** is a commit on the main branch (`main`, else `master`, else what's checked out), not a
//!   merge, not a revert, and not reverted since, that's the person's: under their `user.email` (an agent commits as
//!   them), or made while one of their chats worked in the project (an agent with its own account). A fork's
//!   upstream commits are neither. However big: a one-line fix and a feature are one change each, which
//!   evens out over weeks.
//! - **Reworked** is a commit reverted since, or followed within a day by a fix (a subject with "fix", "fixup!",
//!   "rustfmt", "lint", "typo") to a file it changed: a guess, and said so on the page.
//! - **Your time** is the minutes with a prompt in them, and the wait before each: from the chat's last step to the
//!   prompt, up to 10 minutes (reading, thinking, typing; past 10 the person was away). Minutes, not 5-minute
//!   stretches: two chats waiting at once are one person's minutes, counted once.
//! - **Agent time** is the 5-minute stretches with an agent's reply in them, as `work` counts active time.
//! - **A commit's chat** is the chat in the same project with the most prompts and replies in the 2 hours before it
//!   (to 10 minutes after: the reply that reports it). Agents commit as the person, so the author can't tell; the
//!   time can. None: made by hand, or in a chat Nebula can't read.
//! - **Lead time** is a change's ask to its commit: from the chat's first prompt after its commit before (or its first
//!   prompt) to the commit, the median change. Not the chat's age: a chat kept open for days asks for many things.
//! - **The window before** is compared only when the histories reach back to it: Claude Code deletes its chats after
//!   30 days by default while git keeps everything, so a window before them would look all changes and no time. How
//!   far back they reach is the oldest history file's, not the oldest event read (only a day before the window before
//!   is read, so a quiet day there would look like the histories' start).
//! - **Cost** is the requests made in the project's folders, at list prices (as `agent_usage` prices them).
//! - **Done** is the chats the person marked done, by when: a result with or without a commit (research, mail, a
//!   plan), in any folder and with any agent, Marv's and Home chats too (Home a row of its own, key `""`).
//!
//! - **Kept days** ([`KeptDay`]): signed in, with "Keep Output in my account" on, each finished day's numbers (the
//!   day's total, each project's under its folder's name, each agent's) go to the person's account, so a window the
//!   histories no longer reach is counted from those days instead: a day the account has wins over the histories only
//!   where the histories don't cover it. No paths, prompts or code: numbers and folder names.
//!
//! Marv's own chats aren't counted yet (`work` says why). Read-only and private, like `work`: nothing here reaches a
//! model, and nothing leaves the computer unless the person keeps Output in their account.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::agent_usage::{self, DAY_MS, Request};
use crate::work::{self, Event, GENERATED_LINES, SLOT_MS, generated, project_of};

/// The longest wait before a prompt counted as the person's time: past it, they were away.
const WAIT_MS: u64 = 10 * 60_000;
/// How far back from a commit its chat's steps are looked for, and forward (the reply that reports it).
const BEFORE_COMMIT_MS: u64 = 2 * 3_600_000;
const AFTER_COMMIT_MS: u64 = 10 * 60_000;
/// How long after a commit a fix to its files counts as reworking it.
const REWORK_MS: u64 = DAY_MS;

/// One commit on the main branch, from `git log --numstat --format=%x01%H%x1f%at%x1f%ae%x1f%s%x1f%b%x1e`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Commit {
    pub sha: String,
    pub at_ms: u64,
    /// Its author is the person (`user.email`).
    pub mine: bool,
    pub subject: String,
    /// The commit it reverts (`This reverts commit <sha>.`, as `git revert` writes it).
    pub reverts: Option<String>,
    pub files: Vec<String>,
    /// Lines added and removed, generated files left out (as `work` counts them).
    pub lines: u64,
}

pub fn parse_log(text: &str, email: &str) -> Vec<Commit> {
    let mut out = Vec::new();
    for record in text.split('\u{1}').skip(1) {
        let (head, stat) = record.split_once('\u{1e}').unwrap_or((record, ""));
        let mut fields = head.splitn(5, '\u{1f}');
        let (Some(sha), Some(at), author, subject, body) =
            (fields.next(), fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let reverts = body
            .and_then(|b| b.split_once("This reverts commit "))
            .map(|(_, rest)| rest.chars().take_while(char::is_ascii_hexdigit).collect::<String>());
        let mut commit = Commit {
            sha: sha.trim().to_string(),
            at_ms: at.trim().parse::<u64>().unwrap_or(0) * 1000,
            mine: !email.is_empty() && author.is_some_and(|a| a.trim().eq_ignore_ascii_case(email)),
            subject: subject.unwrap_or_default().trim().to_string(),
            reverts: reverts.filter(|r| r.len() >= 7),
            ..Default::default()
        };
        for line in stat.lines() {
            let mut cols = line.split('\t');
            if let (Some(a), Some(r), Some(path)) = (cols.next(), cols.next(), cols.next()) {
                // A binary file's counts are `-`: no lines, but still a file it changed.
                let (a, r) = (a.parse::<u64>().unwrap_or(0), r.parse::<u64>().unwrap_or(0));
                if !generated(path) && a.max(r) <= GENERATED_LINES {
                    commit.lines += a + r;
                }
                commit.files.push(path.to_string());
            }
        }
        out.push(commit);
    }
    out
}

/// A subject that says it fixes something just done.
fn is_fix(subject: &str) -> bool {
    let s = subject.to_lowercase();
    s.starts_with("fixup!")
        || s.starts_with("squash!")
        || s.split(|c: char| !c.is_alphanumeric()).any(|w| ["fix", "fixes", "fixed", "rustfmt", "lint", "typo"].contains(&w))
}

/// The main branch's commits since `since_ms`, each marked the person's or not; none for a folder that isn't a
/// repository (or has no commits).
fn git_log(repo: &Path, since_ms: u64) -> Result<Vec<Commit>, String> {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
    };
    let branch = ["main", "master"]
        .into_iter()
        .find(|b| git(&["rev-parse", "--verify", "-q", &format!("refs/heads/{b}")]).is_ok_and(|o| o.status.success()))
        .unwrap_or("HEAD");
    let email = git(&["config", "user.email"]).map_err(|e| e.to_string())?;
    let email = String::from_utf8_lossy(&email.stdout).trim().to_string();
    let since = format!("--since=@{}", since_ms / 1000);
    let out = git(&["log", branch, "--no-merges", "--numstat", "--format=%x01%H%x1f%at%x1f%ae%x1f%s%x1f%b%x1e", &since])
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Ok(Vec::new());
    }
    Ok(parse_log(&String::from_utf8_lossy(&out.stdout), &email))
}

/// One window's numbers, for everything or one project or agent.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Numbers {
    /// Commits that stayed: not reverts, not reverted.
    pub changes: u64,
    /// Every commit but reverts.
    pub commits: u64,
    pub reworked: u64,
    pub your_minutes: u64,
    pub agent_minutes: u64,
    pub usd_micros: u64,
    /// Some requests had no known price (the cost counts only the others).
    pub partly_priced: bool,
    /// The median change's ask to its commit; `None`: no commit matched to a chat.
    pub lead_ms: Option<u64>,
    /// Chats with a prompt in the window, and those of them no commit was matched to.
    pub chats: u64,
    pub chats_without_commit: u64,
    /// Chats the person marked done.
    pub done: u64,
}

impl Numbers {
    /// Disjoint stretches' numbers as one: counts add up; the lead time is the median of the stretches' medians,
    /// weighted by their changes (each stretch's own leads aren't kept).
    pub fn combine(parts: &[Numbers]) -> Numbers {
        let mut n = Numbers::default();
        let mut leads: Vec<(u64, u64)> = Vec::new();
        for p in parts {
            n.changes += p.changes;
            n.commits += p.commits;
            n.reworked += p.reworked;
            n.your_minutes += p.your_minutes;
            n.agent_minutes += p.agent_minutes;
            n.usd_micros += p.usd_micros;
            n.partly_priced |= p.partly_priced;
            n.chats += p.chats;
            n.chats_without_commit += p.chats_without_commit;
            n.done += p.done;
            if let Some(lead) = p.lead_ms {
                leads.push((lead, p.changes.max(1)));
            }
        }
        leads.sort_unstable();
        let half = leads.iter().map(|(_, w)| w).sum::<u64>().div_ceil(2);
        let mut seen = 0;
        n.lead_ms = leads
            .iter()
            .find(|(_, w)| {
                seen += w;
                seen >= half
            })
            .map(|(lead, _)| *lead);
        n
    }
}

/// A day's numbers as the person's account keeps them: their own date, and `""` (the day's total),
/// `project:<folder name>` or `agent:<agent>` ([`BY_HAND`] for commits matched to no chat).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeptDay {
    pub day: String,
    pub key: String,
    pub numbers: Numbers,
}

/// The kept agent key for commits matched to no chat (an agent row's `""`).
pub const BY_HAND: &str = "by hand";

/// A project's name as the account keeps it: its folder's name, "Home" for Home's row.
pub fn project_name(path: &Path) -> String {
    path.file_name().map_or_else(|| "Home".to_string(), |n| n.to_string_lossy().into_owned())
}

/// `YYYY-MM-DD` for a day count since 1970-01-01 (Howard Hinnant's `civil_from_days`).
pub fn civil_date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The day count since 1970-01-01 of `YYYY-MM-DD` (Howard Hinnant's `days_from_civil`); None if it isn't one.
pub fn civil_days(date: &str) -> Option<i64> {
    let mut parts = date.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// A chat the person marked done: its folder, its agent and when.
#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    pub folder: String,
    pub agent: &'static str,
    pub at_ms: u64,
}

/// A project's or an agent's numbers. An agent's `key` is `""` for the commits matched to no chat.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OutputRow {
    pub key: String,
    /// A project's agents; an agent's projects.
    pub with: Vec<String>,
    pub now: Numbers,
    pub before: Numbers,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OutputView {
    pub since_ms: u64,
    pub previous_since_ms: u64,
    pub now: Numbers,
    pub before: Numbers,
    /// The window in steps (a day each up to 14 days, else a week), oldest first, from `since_ms`.
    pub step_days: u64,
    pub trend: Vec<Numbers>,
    /// About how far back the agents' histories go: the oldest prompt or reply read, or the oldest history file's last
    /// change if that's earlier (files older than the window aren't read); `None`: none.
    pub history_from_ms: Option<u64>,
    /// The most changes first.
    pub projects: Vec<OutputRow>,
    pub agents: Vec<OutputRow>,
    pub problems: Vec<String>,
    /// The finished days from [`Span::keep_from_ms`] on, for the account to keep (the caller sends them).
    #[serde(skip)]
    pub to_keep: Vec<KeptDay>,
}

/// A chat's prompts and its commits, in one project.
struct Chat {
    project: usize,
    agent: &'static str,
    /// Both by time.
    prompts: Vec<u64>,
    commits: Vec<u64>,
}

/// A commit, matched to its chat.
struct Matched {
    project: usize,
    agent: &'static str,
    at_ms: u64,
    revert: bool,
    reverted: bool,
    reworked: bool,
}

/// Everything read, sorted by project, agent and time once; each window's numbers are counted from it.
struct Data {
    projects: Vec<PathBuf>,
    history_from_ms: Option<u64>,
    /// (project, agent, minute): a minute of the person's time.
    minutes: Vec<(usize, &'static str, u64)>,
    /// (project, agent, 5-minute stretch): an agent at work.
    slots: Vec<(usize, &'static str, u64)>,
    chats: Vec<Chat>,
    commits: Vec<Matched>,
    /// (project, agent, at, cost; `None` unpriced).
    costs: Vec<(usize, &'static str, u64, Option<u64>)>,
    /// (project, agent, when): a chat marked done.
    done: Vec<(usize, &'static str, u64)>,
}

impl Data {
    fn new(
        events: Vec<Event>,
        requests: Vec<Request>,
        done: &[Done],
        logs: &HashMap<PathBuf, Vec<Commit>>,
        roots: &[PathBuf],
        home: &Path,
    ) -> Data {
        let mut repos = HashMap::new();
        let mut projects: Vec<PathBuf> = Vec::new();
        let mut index = |p: PathBuf| match projects.iter().position(|q| *q == p) {
            Some(i) => i,
            None => {
                projects.push(p);
                projects.len() - 1
            }
        };
        let mut seen = HashSet::new();
        let mut events: Vec<(usize, Event)> = events
            .into_iter()
            .filter(|e| e.key.as_ref().is_none_or(|k| seen.insert(k.clone())))
            .filter_map(|e| Some((index(project_of(Path::new(&e.cwd), home, roots, &mut repos)?), e)))
            .collect();
        events.sort_by_key(|(_, e)| e.at_ms);
        let history_from_ms = events.first().map(|(_, e)| e.at_ms);

        let (mut minutes, mut slots) = (HashSet::new(), HashSet::new());
        let mut chat_of: HashMap<(usize, &str), usize> = HashMap::new();
        let mut chats: Vec<Chat> = Vec::new();
        let mut last_step: HashMap<usize, u64> = HashMap::new();
        // Each project's steps by time, with their chat: a commit's chat is looked for among them.
        let mut steps: HashMap<usize, Vec<(u64, usize)>> = HashMap::new();
        for (p, e) in &events {
            let c = *chat_of.entry((*p, e.session.as_str())).or_insert_with(|| {
                chats.push(Chat { project: *p, agent: e.agent, prompts: Vec::new(), commits: Vec::new() });
                chats.len() - 1
            });
            if e.prompt {
                let wait = last_step.get(&c).map_or(0, |at| e.at_ms.saturating_sub(*at).min(WAIT_MS));
                for m in (e.at_ms - wait) / 60_000..=e.at_ms / 60_000 {
                    minutes.insert((*p, e.agent, m));
                }
                chats[c].prompts.push(e.at_ms);
            } else {
                slots.insert((*p, e.agent, e.at_ms / SLOT_MS));
            }
            last_step.insert(c, e.at_ms);
            steps.entry(*p).or_default().push((e.at_ms, c));
        }
        let (minutes, slots) = (minutes.into_iter().collect(), slots.into_iter().collect());

        let mut commits = Vec::new();
        // Sorted, so a project's place doesn't depend on the map's order.
        let mut roots_with_logs: Vec<&PathBuf> = logs.keys().collect();
        roots_with_logs.sort();
        for root in roots_with_logs {
            let log = &logs[root];
            // A project with commits and no agent history (by hand, a Terminal or Marv chat) is one too.
            let p = match projects.iter().position(|q| q == root) {
                Some(p) => p,
                None => {
                    projects.push(root.clone());
                    projects.len() - 1
                }
            };
            let reverted: HashSet<&str> = log.iter().filter_map(|c| c.reverts.as_deref()).collect();
            let mut sorted: Vec<&Commit> = log.iter().collect();
            sorted.sort_by_key(|c| c.at_ms);
            // The latest earlier commit to a file a fix changes, within a day: the one it reworks.
            let mut reworked = HashSet::new();
            for (i, fix) in sorted.iter().enumerate().filter(|(_, c)| c.reverts.is_none() && is_fix(&c.subject)) {
                let earlier = sorted[..i].iter().rev().take_while(|c| fix.at_ms.saturating_sub(c.at_ms) <= REWORK_MS);
                if let Some(c) = earlier.filter(|c| c.reverts.is_none()).find(|c| c.files.iter().any(|f| fix.files.contains(f))) {
                    reworked.insert(c.sha.as_str());
                }
            }
            for c in &sorted {
                // The chat with the most steps around it, the later on a tie.
                let mut counts: HashMap<usize, (u64, u64)> = HashMap::new();
                let near = steps.get(&p).map_or(&[][..], |s| {
                    let from = s.partition_point(|(at, _)| *at < c.at_ms.saturating_sub(BEFORE_COMMIT_MS));
                    let to = s.partition_point(|(at, _)| *at <= c.at_ms + AFTER_COMMIT_MS);
                    &s[from..to]
                });
                for &(at, chat) in near {
                    let n = counts.entry(chat).or_default();
                    *n = (n.0 + 1, at);
                }
                let chat = counts.into_iter().max_by_key(|(_, n)| *n).map(|(c, _)| c);
                if !c.mine && chat.is_none() {
                    // Someone else's: a fork's upstream, a teammate's.
                    continue;
                }
                if let Some(chat) = chat {
                    chats[chat].commits.push(c.at_ms);
                }
                let is_reverted = reverted.iter().any(|r| c.sha.starts_with(r));
                commits.push(Matched {
                    project: p,
                    agent: chat.map_or("", |i| chats[i].agent),
                    at_ms: c.at_ms,
                    revert: c.reverts.is_some(),
                    reverted: is_reverted,
                    reworked: is_reverted || reworked.contains(c.sha.as_str()),
                });
            }
        }

        let mut seen = HashSet::new();
        let costs = requests
            .into_iter()
            .filter(|r| r.key.as_ref().is_none_or(|k| seen.insert(k.clone())))
            .filter_map(|r| {
                let root = project_of(Path::new(r.cwd.as_deref()?), home, roots, &mut repos)?;
                let p = projects.iter().position(|q| *q == root)?;
                Some((p, r.agent, r.at_ms, agent_usage::cost_micros(&r)))
            })
            .collect();
        // A Home chat (or one outside every project) is Home's, the empty path.
        let done = done
            .iter()
            .map(|d| {
                let root = project_of(Path::new(&d.folder), home, roots, &mut repos).unwrap_or_default();
                let p = match projects.iter().position(|q| *q == root) {
                    Some(p) => p,
                    None => {
                        projects.push(root);
                        projects.len() - 1
                    }
                };
                (p, d.agent, d.at_ms)
            })
            .collect();
        Data { projects, history_from_ms, minutes, slots, chats, commits, costs, done }
    }

    /// The numbers in `[from, to)` for what `keep(project, agent)` lets through.
    fn numbers(&self, from: u64, to: u64, keep: impl Fn(usize, &str) -> bool) -> Numbers {
        let within = |ms: u64| ms >= from && ms < to;
        let mut n = Numbers::default();
        let minutes: HashSet<u64> =
            self.minutes.iter().filter(|(p, a, m)| keep(*p, a) && within(m * 60_000)).map(|(_, _, m)| *m).collect();
        n.your_minutes = minutes.len() as u64;
        let slots: HashSet<u64> =
            self.slots.iter().filter(|(p, a, s)| keep(*p, a) && within(s * SLOT_MS)).map(|(_, _, s)| *s).collect();
        n.agent_minutes = slots.len() as u64 * SLOT_MS / 60_000;
        for c in self.commits.iter().filter(|c| keep(c.project, c.agent) && within(c.at_ms) && !c.revert) {
            n.commits += 1;
            n.changes += u64::from(!c.reverted);
            n.reworked += u64::from(c.reworked);
        }
        let mut leads = Vec::new();
        for chat in self.chats.iter().filter(|c| keep(c.project, c.agent)) {
            if chat.prompts.iter().any(|at| within(*at)) {
                n.chats += 1;
                n.chats_without_commit += u64::from(!chat.commits.iter().any(|at| within(*at)));
            }
            // Each commit's ask: the first prompt since the chat's commit before it.
            let mut before = 0;
            for &at in &chat.commits {
                let ask = chat.prompts.iter().copied().find(|p| *p > before && *p <= at);
                if let (true, Some(ask)) = (within(at), ask) {
                    leads.push(at - ask);
                }
                before = at;
            }
        }
        leads.sort_unstable();
        n.lead_ms = leads.get(leads.len() / 2).copied();
        n.done = self.done.iter().filter(|(p, a, at)| keep(*p, a) && within(*at)).count() as u64;
        for (_, _, _, cost) in self.costs.iter().filter(|(p, a, at, _)| keep(*p, a) && within(*at)) {
            match cost {
                Some(c) => n.usd_micros += c,
                None => n.partly_priced = true,
            }
        }
        n
    }
}

/// The window: `days` days from `since_ms` (a midnight of the person's) to `now_ms`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Span<'a> {
    pub since_ms: u64,
    pub now_ms: u64,
    pub days: u64,
    /// The person's time zone, ms east of UTC: their dates for the kept days.
    pub offset_ms: i64,
    /// The oldest history file's last change: the histories reach back at least that far, whatever was read.
    pub oldest_file_ms: Option<u64>,
    /// Count the finished days from this midnight on for the account to keep ([`OutputView::to_keep`]).
    pub keep_from_ms: Option<u64>,
    /// The days the account keeps, for what the histories don't reach.
    pub kept: &'a [KeptDay],
}

/// The output of the window, beside as many days before it.
pub fn total(
    events: Vec<Event>,
    requests: Vec<Request>,
    done: &[Done],
    logs: &HashMap<PathBuf, Vec<Commit>>,
    roots: &[PathBuf],
    home: &Path,
    span: Span,
) -> OutputView {
    let Span { since_ms, now_ms, days, offset_ms, oldest_file_ms, keep_from_ms, kept } = span;
    let data = Data::new(events, requests, done, logs, roots, home);
    let previous_since_ms = since_ms.saturating_sub(days * DAY_MS);
    let to = now_ms + 1;
    let step_days = if days <= 14 { 1 } else { 7 };
    // How far back the histories go, and the first midnight from which a whole day is in them.
    let covered_from = match (data.history_from_ms, oldest_file_ms) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    let midnight = |date: &str| civil_days(date).map(|d| (d * DAY_MS as i64 - offset_ms).max(0) as u64);
    let whole_from = covered_from.map_or(u64::MAX, |c| since_ms - since_ms.saturating_sub(c).div_ceil(DAY_MS) * DAY_MS);
    // The kept days the histories don't cover, by their midnight.
    let kept: Vec<(u64, &KeptDay)> =
        kept.iter().filter_map(|k| Some((midnight(&k.day)?, k))).filter(|(at, _)| *at < whole_from).collect();
    let kept_days: HashSet<u64> = kept.iter().filter(|(_, k)| k.key.is_empty()).map(|(at, _)| *at).collect();
    let names: Vec<String> = data.projects.iter().map(|p| project_name(p)).collect();
    // `[from, to)`'s numbers for `keep` (the histories) and `key` (the kept days): each day the account has and the
    // histories don't cover from the kept day, the rest from the histories, in runs.
    let window = |from: u64, to: u64, keep: &dyn Fn(usize, &str) -> bool, key: &str| -> Numbers {
        let mut parts = Vec::new();
        let mut run = from;
        let mut day = from;
        while day < to {
            let next = (day + DAY_MS).min(to);
            if kept_days.contains(&day) {
                if run < day {
                    parts.push(data.numbers(run, day, keep));
                }
                parts.extend(kept.iter().filter(|(at, k)| *at == day && k.key == key).map(|(_, k)| k.numbers.clone()));
                run = next;
            }
            day = next;
        }
        if run < to {
            parts.push(data.numbers(run, to, keep));
        }
        Numbers::combine(&parts)
    };
    let trend = (0..days.div_ceil(step_days))
        .map(|i| since_ms + i * step_days * DAY_MS)
        .map(|from| window(from, (from + step_days * DAY_MS).min(to), &|_, _| true, ""))
        .collect();
    let has_work = |n: &Numbers| n.commits > 0 || n.your_minutes > 0 || n.chats > 0 || n.done > 0;
    let mut projects: Vec<OutputRow> = (0..data.projects.len())
        .map(|p| {
            let key = format!("project:{}", names[p]);
            let now = window(since_ms, to, &|q, _| q == p, &key);
            let before = window(previous_since_ms, since_ms, &|q, _| q == p, &key);
            // The agents at work in it in the window, not those only read for the window before.
            let in_window = |at: u64| at >= since_ms && at < to;
            let with: BTreeSet<&str> = data
                .chats
                .iter()
                .filter(|c| c.prompts.iter().chain(&c.commits).any(|at| in_window(*at)))
                .map(|c| (c.project, c.agent))
                .chain(data.done.iter().filter(|(_, _, at)| in_window(*at)).map(|(q, a, _)| (*q, *a)))
                .filter(|(q, _)| *q == p)
                .map(|(_, a)| a)
                .collect();
            let key = data.projects[p].to_string_lossy().into_owned();
            OutputRow { key, with: with.into_iter().map(str::to_string).collect(), now, before }
        })
        .collect();
    let agent_names: BTreeSet<&str> = data
        .chats
        .iter()
        .map(|c| c.agent)
        .chain(data.done.iter().map(|(_, a, _)| *a))
        .chain(data.commits.iter().filter(|c| c.agent.is_empty()).map(|_| ""))
        .collect();
    let mut agents: Vec<OutputRow> = agent_names
        .iter()
        .map(|&a| {
            let key = format!("agent:{}", if a.is_empty() { BY_HAND } else { a });
            let now = window(since_ms, to, &|_, b| b == a, &key);
            let before = window(previous_since_ms, since_ms, &|_, b| b == a, &key);
            let with: BTreeSet<String> = data
                .commits
                .iter()
                .filter(|c| c.agent == a && c.at_ms >= since_ms)
                .map(|c| data.projects[c.project].to_string_lossy().into_owned())
                .collect();
            OutputRow { key: a.to_string(), with: with.into_iter().collect(), now, before }
        })
        .collect();
    // Projects and agents only the kept days know (worked on before the histories' start): their rows, by name.
    let kept_only = |prefix: &str, known: &dyn Fn(&str) -> bool| -> BTreeSet<String> {
        kept.iter().filter_map(|(_, k)| k.key.strip_prefix(prefix)).filter(|n| !known(n)).map(str::to_string).collect()
    };
    for name in kept_only("project:", &|n| names.iter().any(|m| m == n)) {
        let key = format!("project:{name}");
        let (now, before) = (window(since_ms, to, &|_, _| false, &key), window(previous_since_ms, since_ms, &|_, _| false, &key));
        projects.push(OutputRow { key: name, with: Vec::new(), now, before });
    }
    for name in kept_only("agent:", &|n| agent_names.iter().any(|a| *a == n || (a.is_empty() && n == BY_HAND))) {
        let key = format!("agent:{name}");
        let (now, before) = (window(since_ms, to, &|_, _| false, &key), window(previous_since_ms, since_ms, &|_, _| false, &key));
        agents.push(OutputRow { key: name, with: Vec::new(), now, before });
    }
    for rows in [&mut projects, &mut agents] {
        rows.retain(|r| has_work(&r.now));
        rows.sort_by(|a, b| b.now.changes.cmp(&a.now.changes).then(b.now.your_minutes.cmp(&a.now.your_minutes)));
    }
    // The finished days for the account: each whole day in the histories from `keep_from_ms`, its total, each
    // project's (one row per name) and each agent's, where there was work.
    let today = to - 1 - (to - 1 - since_ms) % DAY_MS;
    let mut to_keep = Vec::new();
    if let Some(keep_from) = keep_from_ms {
        let mut day = keep_from.max(whole_from).max(previous_since_ms);
        while day < today {
            let date = civil_date(((day as i64 + offset_ms) / DAY_MS as i64).max(0));
            let mut push = |key: String, n: Numbers| {
                if has_work(&n) || key.is_empty() {
                    to_keep.push(KeptDay { day: date.clone(), key, numbers: n });
                }
            };
            push(String::new(), data.numbers(day, day + DAY_MS, |_, _| true));
            for name in names.iter().collect::<BTreeSet<_>>() {
                push(format!("project:{name}"), data.numbers(day, day + DAY_MS, |q, _| names[q] == *name));
            }
            for &a in &agent_names {
                push(format!("agent:{}", if a.is_empty() { BY_HAND } else { a }), data.numbers(day, day + DAY_MS, |_, b| b == a));
            }
            day += DAY_MS;
        }
    }
    // The comparison may go back as far as the histories or the kept days do.
    let history_from_ms = match (covered_from, kept.iter().map(|(at, _)| *at).min()) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    OutputView {
        since_ms,
        previous_since_ms,
        now: window(since_ms, to, &|_, _| true, ""),
        before: window(previous_since_ms, since_ms, &|_, _| true, ""),
        step_days,
        trend,
        history_from_ms,
        projects,
        agents,
        problems: Vec::new(),
        to_keep,
    }
}

/// The output of the last `days` days (today included, in the person's time), beside the days before, from the
/// histories in `home` and the projects' git logs. `folders` (the person's chats') are read even with no history.
/// `done` are the chats the person marked done.
pub fn read(home: &Path, window: Window, folders: &[String], roots: &[String], done: &[Done], keeping: Keeping) -> OutputView {
    let Window { days, now_ms, offset_ms } = window;
    let roots: Vec<PathBuf> = roots.iter().map(PathBuf::from).collect();
    let since_ms = window_start(now_ms, offset_ms, days);
    // The window before too, and a day more: a chat's first prompt, a commit a fix reworks.
    let read_from = since_ms.saturating_sub((days + 1) * DAY_MS);
    let (events, mut problems) = work::events(home, read_from);
    let (requests, more) = agent_usage::requests(home, read_from);
    problems.extend(more);
    let mut repos = HashMap::new();
    let mut found: BTreeSet<PathBuf> =
        folders.iter().filter_map(|f| project_of(Path::new(f), home, &roots, &mut repos)).collect();
    found.extend(events.iter().filter_map(|e| project_of(Path::new(&e.cwd), home, &roots, &mut repos)));
    let mut logs = HashMap::new();
    for root in found {
        match git_log(&root, read_from) {
            Ok(log) => drop(logs.insert(root, log)),
            Err(e) => {
                problems.push(format!("git couldn't be run: {e}"));
                break;
            }
        }
    }
    let events = events.into_iter().filter(|e| e.at_ms >= read_from).collect();
    // The events read start only a day before the window before, whatever the histories hold: how far back they go is
    // the oldest history file's (a file's last change is after its first line, so this errs late, never early).
    let oldest_file_ms =
        agent_usage::history_files(home, 0).iter().map(|(_, p)| agent_usage::modified_ms(p)).filter(|ms| *ms > 0).min();
    let span = Span { since_ms, now_ms, days, offset_ms, oldest_file_ms, keep_from_ms: keeping.from_ms, kept: keeping.kept };
    let mut view = total(events, requests, done, &logs, &roots, home, span);
    view.problems = problems;
    view
}

/// The last `days` days to `now_ms`, in the person's time zone (ms east of UTC).
#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub days: u64,
    pub now_ms: u64,
    pub offset_ms: i64,
}

/// The account's side of a read: the kept days it has for the windows, and from when to count days for it to keep.
#[derive(Default, Clone, Copy)]
pub struct Keeping<'a> {
    pub kept: &'a [KeptDay],
    pub from_ms: Option<u64>,
}

/// The midnight (the person's) that starts the last `days` days, today included.
pub fn window_start(now_ms: u64, offset_ms: i64, days: u64) -> u64 {
    let local_today = (now_ms as i64 + offset_ms).max(0) as u64 / DAY_MS;
    ((local_today.saturating_sub(days.saturating_sub(1)) * DAY_MS) as i64 - offset_ms).max(0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_gives_each_commits_files_lines_and_what_it_reverts() {
        let text = "\u{1}aaa1111\u{1f}1796000000\u{1f}Me@x.dev\u{1f}Sidebar: pin\u{1f}\u{1e}\n10\t2\tsrc/a.rs\n-\t-\tlogo.png\n900\t0\tCargo.lock\n\
                    \u{1}bbb2222\u{1f}1796000100\u{1f}bot@x.dev\u{1f}Revert \"Sidebar: pin\"\u{1f}This reverts commit aaa1111ffff.\n\nWhy.\n\u{1e}\n2\t10\tsrc/a.rs\n";
        let log = parse_log(text, "me@x.dev");
        assert_eq!(log.len(), 2);
        assert_eq!((log[0].sha.as_str(), log[0].at_ms, log[0].lines), ("aaa1111", 1_796_000_000_000, 12));
        assert_eq!(log[0].files, ["src/a.rs", "logo.png", "Cargo.lock"]);
        assert_eq!((log[0].reverts.as_deref(), log[1].reverts.as_deref()), (None, Some("aaa1111ffff")));
        assert_eq!((log[0].mine, log[1].mine), (true, false));
    }

    #[test]
    fn a_fix_is_said_in_its_subject() {
        assert!(is_fix("handoff: rustfmt the summary's gist"));
        assert!(is_fix("fixup! Sidebar: pin"));
        assert!(is_fix("CI: fix the Desktop check"));
        assert!(!is_fix("Sidebar: pin, archive and ctrl+K"));
        assert!(!is_fix("Prefix the names"), "a word, not part of one");
    }

    fn ev(at: u64, cwd: &Path, prompt: bool, session: &str, agent: &'static str) -> Event {
        Event { agent, at_ms: at, cwd: cwd.to_string_lossy().into(), prompt, key: None, session: session.into() }
    }

    fn commit(sha: &str, at: u64, subject: &str, files: &[&str]) -> Commit {
        Commit {
            sha: sha.into(),
            at_ms: at,
            mine: true,
            subject: subject.into(),
            files: files.iter().map(|f| f.to_string()).collect(),
            ..Default::default()
        }
    }

    /// A chat that asks, waits on its agent and commits: the person's minutes are the prompts and the waits before
    /// them (up to 10 minutes), the commit is the chat's, and a fix to its files the next hour reworks it.
    #[test]
    fn a_chats_commits_are_its_changes_and_its_wait_is_your_time() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let app = home.join("app");
        std::fs::create_dir_all(app.join(".git")).unwrap();
        let min = 60_000;
        let t = 20_000 * DAY_MS + 3_600_000;
        let events = vec![
            ev(t, &app, true, "s1", "claude-code"),
            ev(t + 20 * min, &app, false, "s1", "claude-code"),
            // Read for 3 minutes, then asked again: 3 minutes and this one.
            ev(t + 23 * min, &app, true, "s1", "claude-code"),
            ev(t + 40 * min, &app, false, "s1", "claude-code"),
            // An hour away: only the wait's last 10 minutes count.
            ev(t + 100 * min, &app, true, "s1", "claude-code"),
            ev(t + 110 * min, &app, false, "s1", "claude-code"),
            // Another chat, earlier the same day, with no commit.
            ev(t - 50 * min, &app, true, "s2", "codex"),
            ev(t - 49 * min, &app, false, "s2", "codex"),
        ];
        let logs = HashMap::from([(
            app.clone(),
            vec![
                commit("c1", t + 39 * min, "Sidebar: pin", &["src/a.rs"]),
                commit("c2", t + 109 * min, "Sidebar: fix the pin's order", &["src/a.rs"]),
                commit("c3", t + 109 * min, "Revert \"x\"", &["src/b.rs"]),
            ],
        )]);
        let mut logs = logs;
        logs.get_mut(&app).unwrap()[2].reverts = Some("c2".into());
        let request = Request {
            agent: "claude-code",
            model: "claude-opus-5-5".into(),
            at_ms: t + min,
            output: 1_000_000,
            cwd: Some(app.join("src").to_string_lossy().into()),
            ..Default::default()
        };
        let view = total(
            events,
            vec![request],
            &[],
            &logs,
            &[],
            home,
            Span { since_ms: 20_000 * DAY_MS, now_ms: t + 4 * 3_600_000, days: 1, ..Span::default() },
        );
        let n = &view.now;
        // 1 + (3 + 1) + (10 + 1) minutes of s1, and s2's 1.
        assert_eq!(n.your_minutes, 17);
        assert_eq!((n.commits, n.changes, n.reworked), (2, 1, 2), "c1 reworked by c2's fix, c2 reverted by c3");
        assert_eq!((n.chats, n.chats_without_commit), (2, 1));
        // c1 asked at t, c2 at t + 100 (the first prompt since c1); c3 came with c2, no prompt between.
        assert_eq!(n.lead_ms, Some(39 * min), "the median of 9 and 39 minutes, the upper of two");
        assert_eq!(view.history_from_ms, Some(t - 50 * min));
        assert!(n.usd_micros > 0 && !n.partly_priced);
        assert_eq!(
            view.agents.iter().map(|a| (a.key.as_str(), a.now.changes)).collect::<Vec<_>>(),
            [("claude-code", 1), ("codex", 0)]
        );
        assert_eq!(view.projects.len(), 1);
        assert_eq!(view.before, Numbers::default());
    }

    /// A commit with no chat near it is by hand: counted for the project, under agent "".
    #[test]
    fn a_commit_far_from_any_chat_is_by_hand() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let app = home.join("app");
        std::fs::create_dir_all(app.join(".git")).unwrap();
        let t = 20_000 * DAY_MS + 3_600_000;
        let events = vec![ev(t, &app, true, "s1", "codex")];
        let logs = HashMap::from([(app.clone(), vec![commit("c1", t + 5 * 3_600_000, "Docs", &["README.md"])])]);
        let view = total(
            events,
            Vec::new(),
            &[],
            &logs,
            &[],
            home,
            Span { since_ms: 20_000 * DAY_MS, now_ms: t + 6 * 3_600_000, days: 7, ..Span::default() },
        );
        assert_eq!(view.now.changes, 1);
        let by_hand = view.agents.iter().find(|a| a.key.is_empty()).unwrap();
        assert_eq!(by_hand.now.changes, 1);
        assert_eq!(view.now.lead_ms, None);
        assert_eq!((view.step_days, view.trend.len()), (1, 7));
    }

    /// Someone else's commit (a fork's upstream) counts only when one of the person's chats was at work around it.
    #[test]
    fn someone_elses_commit_counts_only_beside_a_chat() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let app = home.join("app");
        std::fs::create_dir_all(app.join(".git")).unwrap();
        let t = 20_000 * DAY_MS + 3_600_000;
        let events = vec![ev(t, &app, true, "s1", "codex"), ev(t + 60_000, &app, false, "s1", "codex")];
        let theirs = |sha: &str, at: u64| Commit { mine: false, ..commit(sha, at, "Upstream", &["x.c"]) };
        let logs = HashMap::from([(app.clone(), vec![theirs("agent", t + 30_000), theirs("upstream", t + 5 * 3_600_000)])]);
        let view = total(
            events,
            Vec::new(),
            &[],
            &logs,
            &[],
            home,
            Span { since_ms: 20_000 * DAY_MS, now_ms: t + 6 * 3_600_000, days: 1, ..Span::default() },
        );
        assert_eq!(view.now.changes, 1, "the agent's own account's commit, in its chat; not upstream's");
    }

    /// A chat marked done counts in its project, or Home's row (key "") for a Home chat, and under its agent.
    #[test]
    fn done_chats_count_by_project_home_and_agent() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let app = home.join("app");
        std::fs::create_dir_all(app.join(".git")).unwrap();
        let t = 20_000 * DAY_MS + 3_600_000;
        let done = [
            Done { folder: app.to_string_lossy().into(), agent: "marv", at_ms: t },
            Done { folder: home.to_string_lossy().into(), agent: "claude-code", at_ms: t + 1 },
            // Before the window: not counted.
            Done { folder: home.to_string_lossy().into(), agent: "claude-code", at_ms: t - 2 * DAY_MS },
        ];
        let span = Span { since_ms: 20_000 * DAY_MS, now_ms: t + 60_000, days: 1, ..Span::default() };
        let view = total(Vec::new(), Vec::new(), &done, &HashMap::new(), &[], home, span);
        assert_eq!(view.now.done, 2);
        let rows: Vec<_> = view.projects.iter().map(|p| (p.key.clone(), p.now.done)).collect();
        assert!(rows.contains(&(app.to_string_lossy().into_owned(), 1)) && rows.contains(&(String::new(), 1)), "{rows:?}");
        assert_eq!(
            view.agents.iter().map(|a| (a.key.as_str(), a.now.done)).collect::<Vec<_>>(),
            [("claude-code", 1), ("marv", 1)]
        );
    }

    /// A project with commits and no agent history at all (by hand, or a Terminal chat) still counts, by hand.
    #[test]
    fn a_project_with_no_history_still_counts_its_commits() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let handmade = home.join("handmade");
        std::fs::create_dir_all(handmade.join(".git")).unwrap();
        let t = 20_000 * DAY_MS + 3_600_000;
        let logs = HashMap::from([(
            handmade.clone(),
            vec![commit("c1", t, "Notes", &["a.md"]), commit("c2", t + 1000, "More", &["b.md"])],
        )]);
        let span = Span { since_ms: 20_000 * DAY_MS, now_ms: t + 60_000, days: 1, ..Span::default() };
        let view = total(Vec::new(), Vec::new(), &[], &logs, &[], home, span);
        assert_eq!(view.now.changes, 2);
        assert_eq!(
            view.projects.iter().map(|p| (p.key.clone(), p.now.changes)).collect::<Vec<_>>(),
            [(handmade.to_string_lossy().into_owned(), 2)]
        );
        assert_eq!(view.agents.iter().map(|a| (a.key.as_str(), a.now.changes)).collect::<Vec<_>>(), [("", 2)]);
    }

    /// Two chats waiting at once are one person's minutes.
    #[test]
    fn two_chats_at_once_are_one_persons_minutes() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let (a, b) = (home.join("a"), home.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let t = 20_000 * DAY_MS;
        let events = vec![ev(t, &a, true, "s1", "codex"), ev(t + 1000, &b, true, "s2", "claude-code")];
        let view = total(
            events,
            Vec::new(),
            &[],
            &HashMap::new(),
            &[],
            home,
            Span { since_ms: t, now_ms: t + 60_000, days: 1, ..Span::default() },
        );
        assert_eq!(view.now.your_minutes, 1);
        assert_eq!(view.projects.iter().map(|p| p.now.your_minutes).sum::<u64>(), 2, "each project's own minute");
    }

    #[test]
    fn stretches_combine_and_dates_round_trip() {
        let n = |changes, lead| Numbers { changes, commits: changes, your_minutes: 10, lead_ms: lead, ..Numbers::default() };
        let c = Numbers::combine(&[n(1, Some(100)), n(3, Some(500)), n(0, None)]);
        assert_eq!((c.changes, c.your_minutes), (4, 30));
        assert_eq!(c.lead_ms, Some(500), "weighted by changes: three of the four changes took 500");
        assert_eq!(Numbers::combine(&[]), Numbers::default());
        for (days, date) in [(0, "1970-01-01"), (20_000, "2024-10-04"), (20_797, "2026-12-10"), (19_782, "2024-02-29")] {
            assert_eq!((civil_date(days), civil_days(date)), (date.to_string(), Some(days)));
        }
        assert_eq!(civil_days("2026-13-01"), None);
        assert_eq!(project_name(Path::new("/home/me/Projects/nebula")), "nebula");
        assert_eq!(project_name(Path::new("")), "Home");
    }

    /// A window the histories no longer reach is counted from the account's kept days; the finished days the histories
    /// cover are listed for the account to keep, each project once by its folder's name, with an agent's and the total.
    #[test]
    fn kept_days_fill_what_the_histories_dont_reach() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let app = home.join("app");
        std::fs::create_dir_all(app.join(".git")).unwrap();
        let since = 20_007 * DAY_MS;
        // The histories start on the window's first day (a prompt and an agent's reply 5 minutes later), and a commit.
        let t = since + 3_600_000;
        let events = vec![ev(t, &app, true, "s1", "codex"), ev(t + 300_000, &app, false, "s1", "codex")];
        let logs = HashMap::from([(app.clone(), vec![commit("c1", t + 600_000, "Add it", &["a.rs"])])]);
        let kept_day = |day: &str, key: &str, changes| KeptDay {
            day: day.into(),
            key: key.into(),
            numbers: Numbers { changes, commits: changes, your_minutes: 20, ..Numbers::default() },
        };
        // The week before: two days kept, one of them in a project only the account knows now.
        let kept = [
            kept_day(&civil_date(20_001), "", 2),
            kept_day(&civil_date(20_001), "project:app", 2),
            kept_day(&civil_date(20_002), "", 3),
            kept_day(&civil_date(20_002), "project:old", 3),
            kept_day(&civil_date(20_002), "agent:codex", 3),
            // Inside what the histories cover: the histories win.
            kept_day(&civil_date(20_007), "", 99),
        ];
        let span = Span {
            since_ms: since,
            now_ms: since + 2 * DAY_MS + 60_000,
            days: 7,
            keep_from_ms: Some(0),
            kept: &kept,
            ..Span::default()
        };
        let view = total(events, Vec::new(), &[], &logs, &[], home, span);
        assert_eq!((view.before.changes, view.before.your_minutes), (5, 40), "the kept days, the week before");
        assert_eq!(view.now.changes, 1, "the histories' own day, not the 99 kept for it");
        assert_eq!(view.history_from_ms, Some(20_001 * DAY_MS), "the comparison reaches as far back as the kept days");
        let before = |rows: &[OutputRow], key: &str| rows.iter().find(|r| r.key == key).map(|r| r.before.changes);
        assert_eq!(before(&view.projects, &app.to_string_lossy()), Some(2));
        assert_eq!(before(&view.agents, "codex"), Some(3));
        assert!(view.projects.iter().all(|r| r.key != "old"), "a project with nothing this week isn't listed");

        // The finished days in the histories: the window's first two (today isn't finished), each with its total.
        let days: Vec<(&str, &str, u64)> =
            view.to_keep.iter().map(|k| (k.day.as_str(), k.key.as_str(), k.numbers.changes)).collect();
        let (d0, d1) = (civil_date(20_007), civil_date(20_008));
        assert_eq!(
            days,
            [(d0.as_str(), "", 1), (d0.as_str(), "project:app", 1), (d0.as_str(), "agent:codex", 1), (d1.as_str(), "", 0)]
        );
    }

    /// This computer's real month, for a look by hand: `cargo test -p marv-desktop output:: -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn this_computers_month() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        let home = marv_session::paths::home_dir();
        let started = std::time::Instant::now();
        let (events, _) = work::events(&home, now - 61 * DAY_MS);
        let (requests, _) = agent_usage::requests(&home, now - 61 * DAY_MS);
        println!("{} events and {} requests read in {:?}", events.len(), requests.len(), started.elapsed());
        let started = std::time::Instant::now();
        let view = read(
            &home,
            Window { days: 30, now_ms: now, offset_ms: 0 },
            &[],
            &["/home/flologix/Projects".into()],
            &[],
            Keeping::default(),
        );
        println!("read in {:?}\nnow {:?}\nbefore {:?}", started.elapsed(), view.now, view.before);
        // `OUTPUT_JSON=<file>` keeps it, to show the panel with real numbers.
        if let Some(file) = std::env::var_os("OUTPUT_JSON") {
            std::fs::write(file, serde_json::to_string(&view).unwrap()).unwrap();
        }
        for p in view.projects.iter().chain(&view.agents) {
            println!("{:50} {:?}", p.key, p.now);
        }
        println!("{:?}", view.problems);
    }
}
