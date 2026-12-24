//! The decision inbox and the board, on the desktop (as Nebula Cloud has them, 2026-12-19): what
//! needs the person across all their chats, in one place, each shaped to be decided in seconds. The person's
//! attention, not the number of agents, is what limits working with many at once; so instead of visiting chats, what
//! each one needs comes to them.
//!
//! Three kinds, most urgent first:
//! - **approval**: a chat waiting on the person. A card its door asked (answered from the inbox, as the chat's page
//!   would), or a question on its agent's terminal (Claude Code's permission prompt, a login): that one is answered in
//!   the terminal, so the inbox shows what the screen asks and opens the chat;
//! - **problem**: a chat whose last reply is its agent's error;
//! - **done**: a chat whose agent answered since the person last looked, with the first line of its reply.
//!
//! **Where it's read from** (unlike Cloud, which keeps every chat's events): each agent's own history, as switching
//! agents reads it ([`crate::handoff::conversation`]: Marv's session, Claude Code's session file, Codex's rollout,
//! OpenCode's database). A history keeps what was said, not when, so a mark is the conversation's length when the
//! person looked ([`Marks`]): a chat that says more is new again. An agent whose history Nebula can't read has no
//! done or problem rows, only its waiting ones.
//!
//! **Group threads:** a message sent to several chats at once (Cc, or a task to several agents) is kept as one thread:
//! the chats and what was said. The inbox shows it as one row, with each chat's answer under it.
//!
//! **No queue** (Cloud keeps one): a message goes into each chat's terminal now, and starting an agent past
//! Free's limit is refused as a team's start is ([`crate::agent_limit`]): a task is checked whole before any chat
//! starts, never half started.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::handoff::Who;
use crate::histories::Ended;

/// How far back a group thread is offered: older ones aren't news.
pub const RECENT_SECS: u64 = 3 * 86_400;

/// Chats one task starts at most (Cloud's limit too).
pub const MAX_TASK_CHATS: usize = 6;

/// How many group threads are kept: older ones fall off.
const GROUPS_KEPT: usize = 50;

/// How a chat's conversation ends: its agent answered (with the first line of the reply), its agent's last word is an
/// error (with the error), or neither (the person spoke last, or nothing was said).
#[derive(Debug, PartialEq, Eq)]
pub enum Ending {
    Done(String),
    Problem(String),
    Other,
}

/// The first line of `text` worth showing, at most 200 characters.
pub fn first_line(text: &str) -> String {
    text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().chars().take(200).collect()
}

/// An agent's reply that is its harness's error, not an answer (Claude Code writes a failed request into its history
/// as a reply: "API Error: 529 Overloaded").
fn is_error(line: &str) -> bool {
    line.starts_with("API Error") || line.starts_with("Error:")
}

/// How the conversation `said` ends (its last message's first line is enough). The person speaking last isn't a problem: the agent may not have started yet, or
/// they stopped it themselves (Cloud's "interrupted" is neither too).
pub fn ending(said: &Ended) -> Ending {
    match &said.last {
        Some(m) if m.who == Who::Agent => {
            let line = first_line(&m.text);
            if is_error(&line) { Ending::Problem(line) } else { Ending::Done(line) }
        }
        _ => Ending::Other,
    }
}

/// A marked thing's version: a conversation's length (a history keeps no times), a group's messages and answers, a
/// terminal question's text.
pub fn signature(text: &str) -> u64 {
    // FNV-1a: stable across runs and builds, as a kept mark must be (std's hasher promises neither).
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// What a waiting terminal asks, from its screen: its last few lines with text, for the card (the question and its
/// choices). Never typed back: the person answers it in the terminal.
pub fn screen_question(screen: &str) -> String {
    let lines: Vec<&str> = screen.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    let tail = lines[lines.len().saturating_sub(8)..].join("\n");
    marv_core::printable(&tail.chars().take(600).collect::<String>())
}

/// One message the person sent to a group thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupMessage {
    pub text: String,
    pub at: u64,
}

/// A message sent to several chats at once, kept as one thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub chats: Vec<String>,
    pub messages: Vec<GroupMessage>,
    /// When it was last added to (seconds).
    pub at: u64,
    #[serde(default)]
    pub archived: bool,
    /// Each chat's conversation length when the latest message went in: what it said after is its answer.
    #[serde(default)]
    pub base: BTreeMap<String, u64>,
}

/// How one chat of a group thread stands, and what it answered: waiting on the person, working, its answer since the
/// thread's latest message (`done` or `problem`), not answered yet (`sent`, its agent running or its history not
/// readable) or `stopped` before answering. `said`: its conversation, `base`: its length when the message went in.
pub fn answer_state(waiting: bool, busy: bool, running: bool, said: Option<&Ended>, base: u64) -> (&'static str, String) {
    if waiting {
        return ("waiting", String::new());
    }
    if busy {
        return ("working", String::new());
    }
    let Some(said) = said else { return ("sent", String::new()) };
    if said.count <= base {
        return (if running { "sent" } else { "stopped" }, String::new());
    }
    match ending(said) {
        Ending::Done(line) => ("done", line),
        Ending::Problem(line) => ("problem", line),
        Ending::Other => (if running { "sent" } else { "stopped" }, String::new()),
    }
}

/// What the person did in the inbox (`inbox.json`): what they took off it ("reviewed", archived, or Done on the
/// board) and what they opened but left there ("read", shown plainer than what's new), each by the version they saw
/// ([`signature`], or a conversation's length); and their group threads, newest first.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marks {
    /// By chat id.
    #[serde(default)]
    pub reviewed: BTreeMap<String, u64>,
    /// By chat id, `chat#card` for a waiting card, `chat#asks` for a terminal's question, `group:<id>` for a thread.
    #[serde(default)]
    pub read: BTreeMap<String, u64>,
    #[serde(default)]
    pub groups: Vec<Group>,
}

impl Marks {
    /// Whether the person took `chat` off the inbox at this version of it.
    pub fn is_reviewed(&self, chat: &str, version: u64) -> bool {
        self.reviewed.get(chat) == Some(&version)
    }

    /// Whether the person opened `key` at this version of it.
    pub fn is_read(&self, key: &str, version: u64) -> bool {
        self.read.get(key) == Some(&version)
    }

    /// The person sent `text` to `chats` at `now` (each chat's conversation `base` long before it): added to thread
    /// `group` when it's one of theirs (back on the inbox if it was archived), or a new thread. Returns the thread's id.
    pub fn add_to_group(
        &mut self,
        group: Option<&str>,
        chats: &[String],
        text: &str,
        now: u64,
        base: BTreeMap<String, u64>,
    ) -> String {
        let said = GroupMessage { text: text.to_string(), at: now };
        if let Some(g) = group.and_then(|id| self.groups.iter_mut().find(|g| g.id == id)) {
            g.messages.push(said);
            g.at = now;
            g.archived = false;
            g.base = base;
            let id = g.id.clone();
            self.groups.sort_by_key(|g| std::cmp::Reverse(g.at));
            return id;
        }
        let id = uuid::Uuid::new_v4().to_string();
        self.groups
            .insert(0, Group { id: id.clone(), chats: chats.to_vec(), messages: vec![said], at: now, archived: false, base });
        self.groups.truncate(GROUPS_KEPT);
        id
    }

    /// The person archived thread `id`: off the inbox until they add to it. Its chats.
    pub fn archive_group(&mut self, id: &str) -> Result<Vec<String>, String> {
        let g = self.groups.iter_mut().find(|g| g.id == id).ok_or("No such thread.")?;
        g.archived = true;
        Ok(g.chats.clone())
    }
}

/// A task from the board: each chat's title, from the brief's first line, for `agents` (the same agent may be picked
/// more than once: four Claude Code chats trying it four ways; a second one is told apart by its number). Err: why the
/// task can't start, before any chat is made.
pub fn task_titles(brief: &str, agents: &[String]) -> Result<Vec<String>, String> {
    let brief = brief.trim();
    if brief.is_empty() {
        return Err("Write what the task is first.".into());
    }
    if agents.is_empty() || agents.len() > MAX_TASK_CHATS {
        return Err(format!("Start between 1 and {MAX_TASK_CHATS} chats."));
    }
    let title: String = brief.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().chars().take(60).collect();
    Ok(agents
        .iter()
        .enumerate()
        .map(|(i, agent)| {
            let nth = agents[..=i].iter().filter(|a| *a == agent).count();
            if nth > 1 { format!("{title} ({nth})") } else { title.clone() }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handoff::Said;

    fn said(who: Who, text: &str) -> Said {
        Said { who, text: text.to_string() }
    }

    #[test]
    fn an_answer_is_done_with_its_first_line_and_an_error_reply_is_a_problem() {
        let done = [said(Who::Person, "fix it"), said(Who::Agent, "\nFixed the login bug.\nDetails below.")];
        assert_eq!(ending(&Ended::from(&done[..])), Ending::Done("Fixed the login bug.".into()));
        let failed = [said(Who::Person, "go"), said(Who::Agent, "API Error: 529 Overloaded\nmore")];
        assert_eq!(ending(&Ended::from(&failed[..])), Ending::Problem("API Error: 529 Overloaded".into()));
    }

    #[test]
    fn the_person_speaking_last_or_nothing_said_is_neither() {
        assert_eq!(ending(&Ended::from(&[said(Who::Agent, "hi"), said(Who::Person, "now this")][..])), Ending::Other);
        assert_eq!(ending(&Ended::default()), Ending::Other);
    }

    #[test]
    fn a_mark_holds_for_the_version_seen_and_a_chat_that_says_more_is_new_again() {
        let mut marks = Marks::default();
        marks.reviewed.insert("c1".into(), 4);
        marks.read.insert("c2".into(), 2);
        assert!(marks.is_reviewed("c1", 4));
        assert!(!marks.is_reviewed("c1", 6), "it answered again since");
        assert!(marks.is_read("c2", 2) && !marks.is_read("c2", 3));
        assert!(!marks.is_reviewed("c2", 2), "reading leaves it in the inbox");
        // Kept as JSON, and an older file without some fields still reads.
        let back: Marks = serde_json::from_str(&serde_json::to_string(&marks).unwrap()).unwrap();
        assert_eq!(back, marks);
        let old: Marks = serde_json::from_str(r#"{"reviewed":{"a":1}}"#).unwrap();
        assert!(old.is_reviewed("a", 1) && old.groups.is_empty());
    }

    #[test]
    fn a_signature_is_stable_and_tells_texts_apart() {
        assert_eq!(signature("Allow rm?"), signature("Allow rm?"));
        assert_ne!(signature("Allow rm?"), signature("Allow ls?"));
        // A kept mark must read the same in the next build: the value is fixed, not just consistent in one run.
        assert_eq!(signature(""), 0xcbf2_9ce4_8422_2325);
    }

    #[test]
    fn a_message_to_several_chats_is_one_thread_that_replies_add_to() {
        let mut marks = Marks::default();
        let chats = vec!["a".to_string(), "b".to_string()];
        let id = marks.add_to_group(None, &chats, "add a changelog line", 100, BTreeMap::new());
        assert_eq!(marks.archive_group(&id).unwrap(), chats);
        assert!(marks.groups[0].archived);
        // A reply to all: the same thread, back on the inbox.
        let base = BTreeMap::from([("a".to_string(), 2), ("b".to_string(), 4)]);
        assert_eq!(marks.add_to_group(Some(&id), &chats, "and a test", 200, base.clone()), id);
        let g = &marks.groups[0];
        assert_eq!((g.archived, g.at, g.messages.len(), &g.base), (false, 200, 2, &base));
        // Another thread's id isn't taken over by a made-up one.
        let other = marks.add_to_group(Some("nope"), &chats, "new", 300, BTreeMap::new());
        assert_ne!(other, id);
        assert_eq!(marks.groups.len(), 2);
        assert!(marks.archive_group("gone").is_err());
    }

    #[test]
    fn a_threads_answer_is_what_a_chat_said_after_the_message_went_in() {
        let before = [said(Who::Person, "first"), said(Who::Agent, "Old answer.")];
        let asked = [said(Who::Person, "first"), said(Who::Agent, "Old answer."), said(Who::Person, "add a test")];
        let answered = [&asked[..], &[said(Who::Agent, "Added it.")]].concat();
        // Its old answer isn't the thread's: nothing said since the message went in.
        assert_eq!(answer_state(false, false, true, Some(&Ended::from(&before[..])), 2), ("sent", String::new()));
        assert_eq!(answer_state(false, false, false, Some(&Ended::from(&before[..])), 2), ("stopped", String::new()));
        assert_eq!(answer_state(false, false, true, Some(&Ended::from(&asked[..])), 2), ("sent", String::new()));
        assert_eq!(answer_state(false, false, true, Some(&Ended::from(&answered[..])), 2), ("done", "Added it.".to_string()));
        assert_eq!(answer_state(true, true, true, Some(&Ended::from(&answered[..])), 2).0, "waiting");
        assert_eq!(answer_state(false, true, true, Some(&Ended::from(&answered[..])), 2).0, "working");
        assert_eq!(answer_state(false, false, true, None, 0).0, "sent", "a history Nebula can't read");
    }

    #[test]
    fn a_task_needs_a_brief_and_one_to_six_chats_and_numbers_the_same_agents_chats() {
        let agents = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(task_titles("  \n ", &agents(&["marv"])).is_err());
        assert!(task_titles("fix", &[]).is_err());
        assert!(task_titles("fix", &agents(&["marv"; 7])).is_err());
        let titles =
            task_titles("\n Fix the login bug \nso it works", &agents(&["claude-code", "codex", "claude-code"])).unwrap();
        assert_eq!(titles, ["Fix the login bug", "Fix the login bug", "Fix the login bug (2)"]);
        let long = "x".repeat(100);
        assert_eq!(task_titles(&long, &agents(&["marv"])).unwrap()[0].chars().count(), 60);
    }

    #[test]
    fn a_terminals_question_is_its_last_lines_with_text_and_nothing_unprintable() {
        let screen =
            "old\n\n".repeat(10) + "Bash command\n  rm -rf build\nDo you want to proceed?\n\x1b[31m❯ 1. Yes\x1b[0m\n  2. No\n\n";
        let asked = screen_question(&screen);
        assert!(asked.ends_with("2. No") && asked.contains("Do you want to proceed?"), "{asked}");
        assert!(!asked.contains('\x1b'));
        assert_eq!(asked.lines().count(), 8);
    }
}
