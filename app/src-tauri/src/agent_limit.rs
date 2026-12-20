//! How many agents may run at once: [`FREE_AGENTS`] without a paid plan, no limit with one.
//!
//! On the desktop, agents run on the person's own computer with their own logins and keys, so they cost FlologixAI
//! nothing: the limit is only the line between the free and the paid plan (one subscription covers the desktop and
//! Nebula Cloud). Any active paid plan lifts it, whatever its name or price: the check is the signed licence the
//! account already keeps (`~/.marv/plan.json`), verified offline ([`paid_until`]), and one past its end counts as
//! Free. There's no server call, no telemetry and nothing hidden: the code is public, and someone who removes the
//! check can. Starting is what's limited; nothing that already runs is ever stopped.
//!
//! - **Running** is a chat whose agent's process is live (its terminal runs), whatever its turn is doing. Sleeping,
//!   ended and closed chats don't count, and neither does a plain Terminal chat (it isn't an agent).
//! - **Starting** one is opening it, waking it (a sleeping chat started again), a delegate, or a team's members.
//! - **A team** is checked as a whole before anything of it starts ([`refusal`] with all its members), never half
//!   started.
//! - Two starts at the same instant could both pass the count: this is a plan's line, not a security boundary, so
//!   it isn't locked across chats.

use std::path::Path;

/// Agents a free account (or no account) runs at once. Three covers trying Nebula properly (a couple of agents side by
/// side, or a small team) while the many-agent work Nebula is for is the paid plan's. One number, here.
pub const FREE_AGENTS: usize = 3;

/// Where the refusal sends people for the paid plan: Nebula Cloud's page, where the plans (desktop included) are sold.
pub const PRICING_URL: &str = "https://www.flologixai.com/nebula/cloud";

/// What a refused start says; the page knows a limit refusal by this opening (`agentLimit` in ChatView).
pub const REFUSAL_START: &str = "Free runs";

/// When the account's paid plan ends (unix seconds), if `licence` is a valid one now: signed with `key`, version 1, a
/// plan that isn't free, not yet past its end. Any paid plan counts, so a plan added or renamed later needs no change
/// here.
pub fn paid_until(licence: &str, now: u64, key: &[u8]) -> Option<u64> {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let (payload, signature) = licence.trim().split_once('.')?;
    let signature = b64.decode(signature.trim_end_matches('=')).ok()?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key).verify(payload.as_bytes(), &signature).ok()?;
    let body: serde_json::Value = serde_json::from_slice(&b64.decode(payload.trim_end_matches('=')).ok()?).ok()?;
    let plan = body.get("plan")?.as_str()?;
    let expires = body.get("expires")?.as_u64()?;
    (body.get("v")?.as_u64()? == 1 && !plan.is_empty() && plan != "free" && now < expires).then_some(expires)
}

/// Whether the account signed in on this computer (`dir`: `~/.marv`) has a paid plan now.
pub fn paid(dir: &Path, now: u64) -> bool {
    crate::plan::read_plan(dir).is_some_and(|file| paid_until(&file.licence, now, &crate::plan::public_key()).is_some())
}

/// Why starting `adding` more agents beside the `running` ones is refused, or None when it may go ahead (always with a
/// paid plan).
pub fn refusal(running: usize, adding: usize, paid: bool) -> Option<String> {
    if paid || running + adding <= FREE_AGENTS {
        return None;
    }
    Some(if adding > 1 {
        format!(
            "{REFUSAL_START} {FREE_AGENTS} agents at once, and each team member counts: this team has {adding}, and {running} already run. Teams beyond that need Pro ({PRICING_URL}), or stop some agents and start a smaller team."
        )
    } else {
        format!("{REFUSAL_START} {FREE_AGENTS} agents at once. Stop one, or go Pro for unlimited ({PRICING_URL}).")
    })
}

/// Why starting a board task's `adding` chats beside the `running` agents is refused, or None: checked whole, as a
/// team is, before any of its chats is made.
pub fn task_refusal(running: usize, adding: usize, paid: bool) -> Option<String> {
    refusal(running, adding, paid)?;
    Some(if adding > 1 {
        format!(
            "{REFUSAL_START} {FREE_AGENTS} agents at once: this task starts {adding}, and {running} already run. Pick fewer agents, stop some, or go Pro for unlimited ({PRICING_URL})."
        )
    } else {
        format!("{REFUSAL_START} {FREE_AGENTS} agents at once. Stop one, or go Pro for unlimited ({PRICING_URL}).")
    })
}

/// How many of `chats` (id and whether its agent is a real agent, not a plain terminal) run now, by `running`.
pub fn count_running<'a>(chats: impl IntoIterator<Item = (&'a str, bool)>, running: impl Fn(&str) -> bool) -> usize {
    chats.into_iter().filter(|(id, agent)| *agent && running(id)).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;
    use ring::signature::KeyPair;

    fn keys() -> ring::signature::Ed25519KeyPair {
        let rng = ring::rand::SystemRandom::new();
        ring::signature::Ed25519KeyPair::from_pkcs8(ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).unwrap().as_ref())
            .unwrap()
    }

    fn signed(key: &ring::signature::Ed25519KeyPair, body: serde_json::Value) -> String {
        let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
        let payload = b64.encode(body.to_string());
        format!("{payload}.{}", b64.encode(key.sign(payload.as_bytes()).as_ref()))
    }

    #[test]
    fn only_live_agents_count_not_terminals_or_sleeping_chats() {
        let live = ["a", "b", "term"];
        let chats = [("a", true), ("b", true), ("term", false), ("asleep", true)];
        assert_eq!(count_running(chats, |id| live.contains(&id)), 2);
    }

    #[test]
    fn the_fourth_is_refused_on_free_and_paid_has_no_limit() {
        assert_eq!(refusal(0, 1, false), None);
        assert_eq!(refusal(2, 1, false), None, "the third may start");
        let why = refusal(3, 1, false).unwrap();
        assert!(why.starts_with(REFUSAL_START) && why.contains("Stop one") && why.contains(PRICING_URL), "{why}");
        assert_eq!(refusal(3, 1, true), None);
        assert_eq!(refusal(40, 1, true), None);
    }

    #[test]
    fn a_team_is_checked_whole_before_anything_starts() {
        assert_eq!(refusal(0, 3, false), None, "a lead and two workers fit");
        let why = refusal(1, 3, false).unwrap();
        assert!(why.contains("this team has 3") && why.contains("1 already run") && why.contains("need Pro"), "{why}");
        assert_eq!(refusal(5, 6, true), None);
    }

    #[test]
    fn a_task_is_checked_whole_and_says_so_in_its_own_words() {
        assert_eq!(task_refusal(1, 2, false), None, "three in all fit");
        let why = task_refusal(1, 3, false).unwrap();
        assert!(why.starts_with(REFUSAL_START) && why.contains("this task starts 3") && why.contains("1 already run"), "{why}");
        assert_eq!(task_refusal(10, 6, true), None);
    }

    #[test]
    fn any_paid_plan_with_a_valid_licence_counts_and_an_expired_one_is_free() {
        let key = keys();
        let public = key.public_key().as_ref().to_vec();
        let now = 1_800_000_000;
        let licence = |plan: &str, expires: u64| {
            signed(&key, serde_json::json!({"v": 1, "id": "a", "email": "e", "plan": plan, "issued": 1, "expires": expires}))
        };
        assert_eq!(paid_until(&licence("founding", now + 10), now, &public), Some(now + 10));
        // A plan this build has never heard of (Cloud Pro, Max) is still a paid plan.
        assert!(paid_until(&licence("cloud_max", now + 10), now, &public).is_some());
        assert_eq!(paid_until(&licence("pro_models", now), now, &public), None, "past its end: Free");
        assert_eq!(paid_until(&licence("free", now + 10), now, &public), None);
        // Signed by anyone else, or changed after signing: Free.
        let other = keys();
        let forged = signed(&other, serde_json::json!({"v": 1, "plan": "founding", "expires": now + 10}));
        assert_eq!(paid_until(&forged, now, &public), None);
        let real = licence("founding", now + 10);
        let (payload, signature) = real.split_once('.').unwrap();
        let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
        let tampered =
            b64.encode(String::from_utf8(b64.decode(payload).unwrap()).unwrap().replace(&(now + 10).to_string(), "9999999999"));
        assert_eq!(paid_until(&format!("{tampered}.{signature}"), now, &public), None);
        assert_eq!(paid_until("", now, &public), None);
    }
}
