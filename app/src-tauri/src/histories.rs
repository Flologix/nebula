//! What the inbox needs of a chat's history (how many messages, and how the last one starts), without reading the whole
//! file each time. A history grows for as long as its chat does (178 MB seen, 477 MB over one person's recent chats),
//! and Home waited seconds while every one was read again (2026-12-24).
//!
//! - **Only what was added is read:** Claude Code's and Codex's histories are lines, only ever added to. How far each was
//!   read is kept ([`Seen`]), across restarts too (`inbox-histories.json`), and the next look goes on from there. The
//!   count stays exact: the person's inbox marks are that count ([`crate::inbox::Marks`]), so they keep working.
//! - **A file that isn't the one read before** (shorter, or other bytes where reading stopped) is read from its start.
//! - **A long first read never holds Home up:** it's done on a thread of its own ([`Histories::later`]), and the inbox
//!   says it's still loading meanwhile.
//! - Marv's saved session is one JSON document, written whole: read again when its size or time changes.
//!
//! What a line says is [`crate::handoff`]'s to tell, the same for both.

use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use serde::{Deserialize, Serialize};

use crate::handoff::{self, Said, Who};
use crate::inbox;

/// How an agent keeps a history in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Marv,
    Claude,
    Codex,
}

/// A chat's history file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub kind: Kind,
    pub path: PathBuf,
}

/// How a conversation stands: its length, and who spoke last with the first line of it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Ended {
    pub count: u64,
    pub last: Option<Said>,
}

impl From<&[Said]> for Ended {
    fn from(said: &[Said]) -> Self {
        let last = said.last().map(|m| Said { who: m.who, text: inbox::first_line(&m.text) });
        Ended { count: said.len() as u64, last }
    }
}

/// How far a history was read, and what it said up to there.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Seen {
    /// Bytes read: whole lines only (all of it, for a Marv session).
    read: u64,
    /// [`inbox::signature`] of the last [`CHECKED`] bytes before `read`: the same file, only longer.
    check: u64,
    /// Its size and time then: unchanged, there's nothing to open.
    size: u64,
    modified: u128,
    count: u64,
    /// The last message: the person's or the agent's, and its first line.
    person: bool,
    line: Option<String>,
    /// The reply the last line belongs to: Claude Code writes one reply over several.
    reply: Option<String>,
}

const CHECKED: u64 = 256;

impl Seen {
    fn ended(&self) -> Ended {
        let who = if self.person { Who::Person } else { Who::Agent };
        Ended { count: self.count, last: self.line.clone().map(|text| Said { who, text }) }
    }

    fn said(&mut self, m: &Said) {
        self.count += 1;
        self.person = m.who == Who::Person;
        self.line = Some(inbox::first_line(&m.text));
    }

    /// The next line of a history, counted as [`handoff::claude_conversation`] and [`handoff::codex_conversation`] do.
    fn line(&mut self, kind: Kind, line: &str) {
        match kind {
            Kind::Claude => {
                let Some((m, reply)) = handoff::claude_line(line) else { return };
                let same = m.who == Who::Agent && !self.person && self.count > 0 && reply.is_some() && reply == self.reply;
                if !same {
                    self.said(&m);
                }
                self.reply = reply;
            }
            Kind::Codex => {
                if let Some(m) = handoff::codex_line(line) {
                    self.said(&m);
                }
            }
            Kind::Marv => {}
        }
    }
}

fn stamp(path: &Path) -> Option<(u64, u128)> {
    let meta = std::fs::metadata(path).ok()?;
    let at = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    Some((meta.len(), at))
}

/// The signature of the bytes just before `at`.
fn check(file: &mut std::fs::File, at: u64) -> std::io::Result<u64> {
    let mut bytes = vec![0; at.min(CHECKED) as usize];
    file.seek(SeekFrom::Start(at - bytes.len() as u64))?;
    file.read_exact(&mut bytes)?;
    Ok(bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)))
}

/// `source` read on from where `before` stopped (or from its start).
fn read_on(source: &Source, before: Option<Seen>) -> std::io::Result<Seen> {
    let (size, modified) = stamp(&source.path).ok_or(std::io::ErrorKind::NotFound)?;
    if source.kind == Kind::Marv {
        let ended = Ended::from(&handoff::marv_conversation(&std::fs::read_to_string(&source.path)?)[..]);
        let person = ended.last.as_ref().is_some_and(|m| m.who == Who::Person);
        let line = ended.last.map(|m| m.text);
        return Ok(Seen { read: size, size, modified, count: ended.count, person, line, ..Seen::default() });
    }
    let mut file = std::fs::File::open(&source.path)?;
    let mut seen = match before {
        Some(b) if b.read <= size && check(&mut file, b.read)? == b.check => b,
        _ => Seen::default(),
    };
    file.seek(SeekFrom::Start(seen.read))?;
    let mut lines = BufReader::with_capacity(1 << 18, file);
    let mut line = Vec::new();
    loop {
        line.clear();
        // One being written now has no end yet: read next time, whole.
        if lines.read_until(b'\n', &mut line)? == 0 || line.last() != Some(&b'\n') {
            break;
        }
        seen.read += line.len() as u64;
        seen.line(source.kind, &String::from_utf8_lossy(&line));
    }
    seen.check = check(&mut lines.into_inner(), seen.read)?;
    (seen.size, seen.modified) = (size, modified);
    Ok(seen)
}

/// `source`'s last `n` messages, read back from its end; None when it can't be read.
pub fn recent(source: &Source, n: usize) -> Option<Vec<Said>> {
    let parse = |text: &str| match source.kind {
        Kind::Marv => handoff::marv_conversation(text),
        Kind::Claude => handoff::claude_conversation(text),
        Kind::Codex => handoff::codex_conversation(text),
    };
    let last = |mut all: Vec<Said>| all.split_off(all.len().saturating_sub(n));
    if source.kind == Kind::Marv {
        return Some(last(parse(&std::fs::read_to_string(&source.path).ok()?)));
    }
    let mut file = std::fs::File::open(&source.path).ok()?;
    let size = file.metadata().ok()?.len();
    let mut span: u64 = 1 << 20;
    loop {
        let from = size.saturating_sub(span);
        file.seek(SeekFrom::Start(from)).ok()?;
        let mut bytes = Vec::new();
        file.by_ref().take(size - from).read_to_end(&mut bytes).ok()?;
        // Its first line is cut, unless this is the whole file.
        let start = if from == 0 { 0 } else { bytes.iter().position(|b| *b == b'\n').map_or(bytes.len(), |i| i + 1) };
        let all = parse(&String::from_utf8_lossy(&bytes[start..]));
        // One more than asked: the first may be the end of a longer reply.
        if from == 0 || all.len() > n {
            return Some(last(all));
        }
        span *= 4;
    }
}

/// What's known of a history now.
#[derive(Debug, PartialEq, Eq)]
pub enum Known {
    Is(Ended),
    /// Being read on a thread of its own: ask again shortly.
    Reading,
    /// It can't be read.
    No,
}

/// How much is read while the inbox waits: a turn or two, never a long history's first time.
const AT_ONCE: u64 = 4 << 20;

/// How much may be read before it's saved again: what's lost is only read again.
const SAVE_EVERY: u64 = 1 << 20;

#[derive(Default)]
struct State {
    seen: BTreeMap<PathBuf, Seen>,
    unsaved: u64,
    /// Waiting for, or on, the reading thread.
    reading: HashSet<PathBuf>,
}

pub struct Histories {
    file: PathBuf,
    state: Mutex<State>,
    queue: OnceLock<std::sync::mpsc::Sender<Source>>,
}

impl Histories {
    /// What was read before, from `file`.
    pub fn load(file: PathBuf) -> Arc<Self> {
        let seen = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Arc::new(Histories { file, state: Mutex::new(State { seen, ..State::default() }), queue: OnceLock::new() })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// How `source`'s conversation stands, read up to now however long that takes; None when it can't be read.
    pub fn ended(&self, source: &Source) -> Option<Ended> {
        let now = stamp(&source.path)?;
        let before = self.state().seen.get(&source.path).cloned();
        if let Some(b) = &before
            && (b.size, b.modified) == now
        {
            return Some(b.ended());
        }
        let from = before.as_ref().map_or(0, |b| b.read);
        let seen = read_on(source, before).ok()?;
        let ended = seen.ended();
        let mut state = self.state();
        state.unsaved += seen.read.abs_diff(from);
        state.seen.insert(source.path.clone(), seen);
        if state.unsaved >= SAVE_EVERY {
            state.unsaved = 0;
            state.seen.retain(|p, _| p.exists());
            // Best effort: without it, they're read again after a restart.
            let _ = crate::store::write_private(&self.file, &state.seen);
        }
        Some(ended)
    }

    /// How `source`'s conversation stands, if that's quick to say; a long read goes to a thread of its own. `hurry`: the
    /// caller has waited long enough, so anything not read yet does.
    pub fn soon(self: &Arc<Self>, source: &Source, hurry: bool) -> Known {
        let Some((size, modified)) = stamp(&source.path) else { return Known::No };
        let left = {
            let state = self.state();
            if state.reading.contains(&source.path) {
                return Known::Reading;
            }
            match state.seen.get(&source.path) {
                Some(b) if (b.size, b.modified) == (size, modified) => return Known::Is(b.ended()),
                Some(b) if source.kind != Kind::Marv && b.read <= size => size - b.read,
                _ => size,
            }
        };
        if left <= AT_ONCE && !hurry {
            return self.ended(source).map_or(Known::No, Known::Is);
        }
        // One it can't even open would be "still loading" for ever.
        if std::fs::File::open(&source.path).is_err() {
            return Known::No;
        }
        self.later(source.clone());
        Known::Reading
    }

    /// Reads `source` on the one thread that does: several long histories at once would only slow each other down.
    fn later(self: &Arc<Self>, source: Source) {
        if !self.state().reading.insert(source.path.clone()) {
            return;
        }
        let queue = self.queue.get_or_init(|| {
            let (queue, asked) = std::sync::mpsc::channel::<Source>();
            let me = Arc::downgrade(self);
            std::thread::spawn(move || {
                for source in asked {
                    let Some(me) = me.upgrade() else { return };
                    me.ended(&source);
                    me.state().reading.remove(&source.path);
                }
            });
            queue
        });
        let _ = queue.send(source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;

    fn line(kind: &str, id: Option<&str>, text: &str) -> String {
        format!("{}\n", json!({"type": kind, "message": {"id": id, "content": [{"type": "text", "text": text}]}}))
    }

    fn add(path: &Path, text: &str) {
        std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap().write_all(text.as_bytes()).unwrap();
    }

    fn claude(path: &Path) -> Source {
        Source { kind: Kind::Claude, path: path.into() }
    }

    fn whole(path: &Path) -> Ended {
        Ended::from(&handoff::claude_conversation(&std::fs::read_to_string(path).unwrap())[..])
    }

    /// Read piece by piece, with a restart in between, it says what reading it whole does: the marks are that count.
    #[test]
    fn a_history_read_as_it_grows_counts_as_one_read_whole() {
        let dir = tempfile::tempdir().unwrap();
        let (path, kept) = (dir.path().join("h.jsonl"), dir.path().join("kept.json"));
        let source = claude(&path);
        let mut histories = Histories::load(kept.clone());
        let big = json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": "x".repeat(2 << 20)}]}});
        for piece in [
            line("user", None, "Fix the login"),
            line("assistant", Some("r1"), "Looking.\nAt it"),
            // The same reply goes on in another line, then a tool's result.
            line("assistant", Some("r1"), "Found it"),
            format!("{big}\n"),
            line("assistant", Some("r2"), "Fixed é"),
            line("user", None, "<system-reminder>not said by the person"),
            line("user", None, "Thanks"),
            line("assistant", None, "One"),
            line("assistant", None, "Two"),
        ] {
            add(&path, &piece);
            assert_eq!(histories.ended(&source).unwrap(), whole(&path), "{}", &piece[..piece.len().min(90)]);
            // Restarted: from what was kept, the rest read again.
            histories = Histories::load(kept.clone());
        }
        let ended = histories.ended(&source).unwrap();
        assert_eq!((ended.count, ended.last.unwrap().text.as_str()), (6, "Two"));
        assert!(!histories.state().seen.is_empty() && kept.exists());
    }

    /// Only what was added is read: what was read before could be anything now, and isn't looked at.
    #[test]
    fn only_what_was_added_is_read_and_another_file_from_its_start() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.jsonl");
        let source = claude(&path);
        let histories = Histories::load(dir.path().join("kept.json"));
        add(&path, &line("user", None, &"a".repeat(1_000)));
        add(&path, &line("assistant", Some("r"), &"b".repeat(1_000)));
        assert_eq!(histories.ended(&source).unwrap().count, 2);
        // The first message is spoiled in place: were it read again, the count would be one less.
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[..20].fill(b'!');
        std::fs::write(&path, &bytes).unwrap();
        add(&path, &line("user", None, "more"));
        assert_eq!((whole(&path).count, histories.ended(&source).unwrap().count), (2, 3));
        // A line half written isn't counted until it's whole.
        let next = line("assistant", Some("s"), "Done");
        add(&path, &next[..20]);
        assert_eq!(histories.ended(&source).unwrap().count, 3);
        add(&path, &next[20..]);
        assert_eq!(histories.ended(&source).unwrap().count, 4);
        // Another conversation in its place, longer than what was read or shorter: from its start.
        for n in [3, 1] {
            std::fs::write(&path, line("user", None, &"other".repeat(400)).repeat(n)).unwrap();
            assert_eq!(histories.ended(&source).unwrap().count, n as u64);
        }
        std::fs::remove_file(&path).unwrap();
        assert_eq!((histories.ended(&source), histories.soon(&source, false)), (None, Known::No));
    }

    /// The reading pane's messages come from the end of the file, the same as the whole conversation's last ones.
    #[test]
    fn the_last_messages_are_read_from_the_end() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.jsonl");
        for i in 0..600 {
            add(&path, &line("user", None, &format!("ask {i} {}", "é".repeat(1_500))));
            add(&path, &line("assistant", Some(&format!("r{i}")), "part one"));
            add(&path, &line("assistant", Some(&format!("r{i}")), "part two"));
        }
        let all = handoff::claude_conversation(&std::fs::read_to_string(&path).unwrap());
        assert_eq!(all.len(), 1_200);
        for n in [1, 8, 500, 5_000] {
            assert_eq!(recent(&claude(&path), n).unwrap(), all[all.len().saturating_sub(n)..], "{n}");
        }
    }

    /// The person's own numbers (2026-12-24): a 200 MB history doesn't hold the inbox up, and is known at once after.
    #[test]
    fn a_long_history_is_read_apart_and_then_known_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.jsonl");
        let tool = format!(
            "{}\n",
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": "x".repeat(1 << 20)}]}})
        );
        for _ in 0..200 {
            add(&path, &tool);
        }
        add(&path, &line("assistant", Some("r"), "Done"));
        let kept = dir.path().join("kept.json");
        let histories = Histories::load(kept.clone());
        let source = claude(&path);
        let at = std::time::Instant::now();
        assert_eq!(histories.soon(&source, false), Known::Reading);
        assert!(at.elapsed().as_millis() < 300, "{:?}", at.elapsed());
        let known = Known::Is(Ended { count: 1, last: Some(Said { who: Who::Agent, text: "Done".into() }) });
        while histories.soon(&source, false) != known {
            assert!(at.elapsed().as_secs() < 120, "never read");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        println!("first read: {:?}", at.elapsed());
        // After a restart too, and with a turn added.
        let histories = Histories::load(kept);
        add(&path, &line("user", None, "Thanks"));
        let at = std::time::Instant::now();
        assert!(matches!(histories.soon(&source, false), Known::Is(Ended { count: 2, .. })));
        assert!(at.elapsed().as_millis() < 300, "{:?}", at.elapsed());
        println!("after a restart: {:?}", at.elapsed());
    }

    /// By hand: this computer's Claude Code histories, counted as reading each whole does, and how long it takes.
    /// `cargo test -p marv-desktop --release this_computers_histories -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn this_computers_histories() {
        let dir = tempfile::tempdir().unwrap();
        let kept = dir.path().join("kept.json");
        let histories = Histories::load(kept.clone());
        let root = marv_session::paths::home_dir().join(".claude/projects");
        let files: Vec<Source> = std::fs::read_dir(root)
            .unwrap()
            .flatten()
            .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
            .map(|f| claude(&f.path()))
            .filter(|s| s.path.extension().is_some_and(|x| x == "jsonl"))
            .collect();
        let bytes: u64 = files.iter().filter_map(|s| stamp(&s.path)).map(|(size, _)| size).sum();
        let read = |h: &Histories| -> (Vec<Option<Ended>>, std::time::Duration) {
            let at = std::time::Instant::now();
            (files.iter().map(|s| h.ended(s)).collect(), at.elapsed())
        };
        let (first, took) = read(&histories);
        println!("{} histories, {} MB: first {took:?}", files.len(), bytes >> 20);
        println!("again {:?}, after a restart {:?}", read(&histories).1, read(&Histories::load(kept)).1);
        let mut same = 0;
        for (source, ended) in files.iter().zip(first) {
            let (size, _) = stamp(&source.path).unwrap();
            // One being written meanwhile says more by now.
            if histories.state().seen.get(&source.path).is_some_and(|s| s.size == size && s.read == size) {
                assert_eq!(ended, Some(whole(&source.path)), "{}", source.path.display());
                same += 1;
            }
        }
        println!("{same} counted the same as whole");
    }
}
