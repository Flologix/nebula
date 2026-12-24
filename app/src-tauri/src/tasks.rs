//! Board tasks on the desktop, in Nebula Cloud's shape: a task is a job record (title, brief, what done looks like,
//! who it's for, the folder and the agents picked), its chats under it on the board, and the person's confirmation of
//! the result they want. Cloud's commands are `task_post`, `task_take`, `task_deliver`, `task_confirm` and
//! `task_widen`; the desktop has the two that need no server: **post** and **confirm**.
//!
//! - **Who it's for** (`audience`): Cloud's rings are `mine` (the person's own agents), `team`, `person` and
//!   `public`. Only `mine` is posted here: the others are offers to other people, which need Nebula Cloud. So nobody
//!   takes, delivers or widens a desktop task, and the record keeps the same field names so a task means the same in
//!   both.
//! - **Not signed:** Cloud signs each step (offer, acceptance, delivery, confirmation) with the account's key. The
//!   desktop holds no signing key (the plan's licence is only checked here, with Cloud's public key), and a task for
//!   the person's own agents binds nobody else, so its record is plain JSON in the app's data folder (`tasks.json`).
//! - **States:** `accepted` from the start (the person's own agents take it at once, as Cloud's `mine` does), `done`
//!   once the person confirms one chat's result. Nothing is ever done without them.

use serde::{Deserialize, Serialize};

/// The ring a desktop task may be posted to: the person's own agents.
pub const MINE: &str = "mine";

/// Said when a task would go further than the person's own agents.
pub const ON_CLOUD: &str =
    "Posting to your team, a person or anyone is on Nebula Cloud: on the desktop a task goes to your own agents.";

/// How many tasks are kept: older ones fall off (their chats stay).
const KEPT: usize = 200;

/// The chat whose result the person confirmed, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Confirmed {
    pub chat: String,
    pub at: u64,
}

/// A board task (Cloud's job record, for the person's own agents).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub title: String,
    pub brief: String,
    /// What done looks like (tests pass, the page builds), if the person said.
    #[serde(default)]
    pub done_when: Option<String>,
    /// Always [`MINE`] here.
    pub audience: String,
    /// Where it was posted, as the board's menu named it: `~` (Home), `""` (the top folder) or a folder under it.
    pub project: String,
    /// The folder its chats run in (full path).
    pub folder: String,
    /// The agents picked, one per chat (the same agent may be picked more than once).
    pub picks: Vec<String>,
    /// The chats it started, in the order of `picks` (fewer when one couldn't be made).
    pub chats: Vec<String>,
    /// `accepted` or `done`.
    pub state: String,
    pub created: u64,
    #[serde(default)]
    pub confirmed: Option<Confirmed>,
}

/// Whether a task may be posted to `audience` from the desktop.
pub fn check_audience(audience: &str) -> Result<(), String> {
    match audience {
        MINE => Ok(()),
        "team" | "person" | "public" => Err(ON_CLOUD.into()),
        other => Err(format!("\"{}\" isn't who a task can be for.", marv_core::printable(other))),
    }
}

/// What each chat is started with: the brief, and what done looks like under it when the person said.
pub fn first_message(brief: &str, done_when: Option<&str>) -> String {
    match done_when.map(str::trim).filter(|d| !d.is_empty()) {
        Some(done) => format!("{}\n\nDone when: {done}", brief.trim()),
        None => brief.trim().to_string(),
    }
}

/// The person confirms chat `chat`'s result for task `task` at `now`: the task is done. Err: not one of its chats, or
/// already done.
pub fn confirm(task: &mut Task, chat: &str, now: u64) -> Result<(), String> {
    if task.state == "done" {
        return Err("That task is already done.".into());
    }
    if !task.chats.iter().any(|c| c == chat) {
        return Err("That chat isn't one of this task's.".into());
    }
    task.state = "done".into();
    task.confirmed = Some(Confirmed { chat: chat.to_string(), at: now });
    Ok(())
}

/// Whether a chat's result may be confirmed, by its conversation (`said`; None: its agent's history isn't one Nebula
/// can read, so it can't tell, and the person decides): only once its agent has answered.
pub fn may_confirm(said: Option<&crate::histories::Ended>) -> Result<(), String> {
    match said.map(crate::inbox::ending) {
        None | Some(crate::inbox::Ending::Done(_)) => Ok(()),
        Some(crate::inbox::Ending::Problem(why)) => Err(format!("Its agent stopped with an error, not a result: {why}")),
        Some(crate::inbox::Ending::Other) => Err("Its agent hasn't answered yet: confirm a chat once it has.".into()),
    }
}

/// `task` added to `all`, newest first, the oldest past [`KEPT`] dropped.
pub fn add(all: &mut Vec<Task>, task: Task) {
    all.insert(0, task);
    all.truncate(KEPT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::histories::Ended;

    fn task() -> Task {
        Task {
            id: "t1".into(),
            title: "Fix the login bug".into(),
            brief: "Fix the login bug".into(),
            done_when: Some("tests pass".into()),
            audience: MINE.into(),
            project: "acme".into(),
            folder: "/w/acme".into(),
            picks: vec!["claude-code".into(), "codex".into()],
            chats: vec!["a".into(), "b".into()],
            state: "accepted".into(),
            created: 100,
            confirmed: None,
        }
    }

    #[test]
    fn only_my_agents_are_posted_here_and_the_wider_rings_say_where_they_are() {
        assert!(check_audience("mine").is_ok());
        for wider in ["team", "person", "public"] {
            assert_eq!(check_audience(wider).unwrap_err(), ON_CLOUD);
        }
        assert!(check_audience("everyone").unwrap_err().contains("isn't who"));
    }

    #[test]
    fn a_chat_starts_with_the_brief_and_what_done_looks_like() {
        assert_eq!(first_message(" Fix it \n", Some(" tests pass ")), "Fix it\n\nDone when: tests pass");
        assert_eq!(first_message("Fix it", Some("  ")), "Fix it");
        assert_eq!(first_message("Fix it", None), "Fix it");
    }

    #[test]
    fn confirming_one_of_its_chats_makes_it_done_once() {
        let mut t = task();
        assert!(confirm(&mut t, "z", 200).is_err(), "not its chat");
        assert_eq!(t.state, "accepted");
        confirm(&mut t, "b", 200).unwrap();
        assert_eq!((t.state.as_str(), t.confirmed.clone()), ("done", Some(Confirmed { chat: "b".into(), at: 200 })));
        assert!(confirm(&mut t, "a", 300).is_err(), "already done");
    }

    #[test]
    fn only_an_answered_chat_is_confirmed() {
        use crate::handoff::{Said, Who};
        let said = |who, text: &str| Said { who, text: text.into() };
        assert!(may_confirm(Some(&Ended::default())).is_err(), "a new chat, nothing said");
        assert!(may_confirm(Some(&Ended::from(&[said(Who::Person, "Fix it")][..]))).is_err(), "the brief, not answered");
        assert!(may_confirm(Some(&Ended::from(&[said(Who::Person, "Fix it"), said(Who::Agent, "API Error: 529")][..]))).is_err());
        assert!(may_confirm(Some(&Ended::from(&[said(Who::Person, "Fix it"), said(Who::Agent, "Fixed.")][..]))).is_ok());
        assert!(may_confirm(None).is_ok(), "a history Nebula can't read: the person decides");
    }

    #[test]
    fn the_record_keeps_clouds_names_and_reads_back() {
        let t = task();
        let json = serde_json::to_value(&t).unwrap();
        assert_eq!((json["doneWhen"].as_str(), json["audience"].as_str()), (Some("tests pass"), Some("mine")));
        assert_eq!(serde_json::from_value::<Task>(json).unwrap(), t);
        let mut all = Vec::new();
        for i in 0..(KEPT + 5) {
            add(&mut all, Task { id: i.to_string(), ..task() });
        }
        assert_eq!((all.len(), all[0].id.as_str()), (KEPT, "204"));
    }
}
