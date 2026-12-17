//! The person's mesh rules as Nebula makes them: a folder's chats message each other (the Mesh panel's "allow", a
//! team's rule, and a team member's worktree with its teammates'), shared by the desktop and the Hub. Each is made only
//! from the person's request: never from a model's call, a mesh message or a project's file (`docs/SECURITY.md`).

use std::path::Path;

use marv_kernel::{EventLog, PolicyId, PolicyStore};

/// How long a rule lasts, as the Mesh panel offers it.
pub const HOUR_MS: u64 = 60 * 60 * 1000;
/// The backstop for "until Marv quits", should the app not get to revoke it (a crash).
pub const APP_RULE_BACKSTOP_MS: u64 = 24 * HOUR_MS;

/// When something that lasts `lasts` ends: "revoked" (never by itself), "hour", or "quit" (until the app quits, with
/// [`APP_RULE_BACKSTOP_MS`] as the backstop). `what` names it in the refusal ("rule", "grant").
pub fn expires_at(lasts: &str, now_ms: u64, what: &str) -> Result<Option<u64>, String> {
    match lasts {
        "revoked" => Ok(None),
        "hour" => Ok(Some(now_ms + HOUR_MS)),
        "quit" => Ok(Some(now_ms + APP_RULE_BACKSTOP_MS)),
        other => Err(format!("\"{other}\" isn't how long a {what} lasts")),
    }
}

/// The person's rule that chats under `from` and chats under `to` message each other, both ways (the same folder for
/// a folder rule), and with `read` a second in the read mode: both or neither. Labelled `labels` (send, read). Each
/// made rule is logged; the caller syncs the live chats' rules.
#[allow(clippy::too_many_arguments)]
pub async fn make_between(
    store: &PolicyStore,
    log: Option<&dyn EventLog>,
    home: &Path,
    from: &Path,
    to: &Path,
    expires_at_ms: Option<u64>,
    read: bool,
    labels: (String, String),
    now_ms: u64,
) -> Result<Vec<PolicyId>, String> {
    let scope = marv_kernel::FolderScope::new(from, home).map_err(|e| e.to_string())?;
    let to_scope = marv_kernel::FolderScope::new(to, home).map_err(|e| e.to_string())?;
    let rule = marv_kernel::NewRule {
        from: marv_kernel::Subject::Folder(scope),
        to: marv_kernel::Subject::Folder(to_scope),
        mode: marv_kernel::Mode::Send,
        mutual: true,
        expires_at_ms,
        by: marv_kernel::RuleBy::Desktop,
        created_at_ms: now_ms,
        label: labels.0,
    };
    let reads = read.then(|| marv_kernel::NewRule { mode: marv_kernel::Mode::Read, label: labels.1, ..rule.clone() });
    let mut made = Vec::new();
    for rule in std::iter::once(rule).chain(reads) {
        match store.add(rule).await {
            Ok(added) => made.push(added),
            Err(e) => {
                // Both or neither: the send rule made a moment ago goes again (never logged, never used).
                for (id, _) in made {
                    let _ = store.revoke(id).await;
                }
                return Err(e.to_string());
            }
        }
    }
    let mut ids = Vec::new();
    for (id, snapshot) in made {
        if let Some(log) = log {
            marv_session::kernel_events::log_created(log, id, &snapshot);
        }
        ids.push(id);
    }
    Ok(ids)
}

/// Revokes rule `id`, logged; the caller syncs the live chats.
pub async fn revoke(store: &PolicyStore, log: Option<&dyn EventLog>, id: PolicyId) -> Result<(), String> {
    store.revoke(id).await.map_err(|e| e.to_string())?;
    if let Some(log) = log {
        marv_session::kernel_events::log_revoked(log, id);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_lasts_until_revoked_an_hour_or_the_app_quits() {
        assert_eq!(expires_at("revoked", 5, "rule"), Ok(None));
        assert_eq!(expires_at("hour", 5, "rule"), Ok(Some(5 + HOUR_MS)));
        assert_eq!(expires_at("quit", 5, "rule"), Ok(Some(5 + APP_RULE_BACKSTOP_MS)));
        assert_eq!(expires_at("week", 5, "grant"), Err("\"week\" isn't how long a grant lasts".into()));
    }

    #[tokio::test]
    async fn a_folder_rule_and_its_read_rule_are_made_together_and_revoked() {
        let dir = tempfile::tempdir().unwrap();
        let (config, home) = (dir.path().join("config"), dir.path().join("home"));
        let folder = home.join("project");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(&config).unwrap();
        let store = PolicyStore::new(&config, &home).unwrap();
        let labels = ("Team web".to_string(), "Team web reads".to_string());
        let ids = make_between(&store, None, &home, &folder, &folder, None, true, labels, 1).await.unwrap();
        assert_eq!(ids.len(), 2);
        let rules = store.load().unwrap().rules;
        assert_eq!(rules.iter().map(|r| r.mode).collect::<Vec<_>>(), [marv_kernel::Mode::Send, marv_kernel::Mode::Read]);
        assert!(rules.iter().all(|r| r.mutual && r.by == marv_kernel::RuleBy::Desktop));
        for id in ids {
            revoke(&store, None, id).await.unwrap();
        }
        assert!(store.load().unwrap().rules.is_empty());
    }

    #[tokio::test]
    async fn a_folder_that_is_the_home_folder_gets_no_rule() {
        let dir = tempfile::tempdir().unwrap();
        let (config, home) = (dir.path().join("config"), dir.path().join("home"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&config).unwrap();
        let store = PolicyStore::new(&config, &home).unwrap();
        let labels = (String::new(), String::new());
        assert!(make_between(&store, None, &home, &home, &home, None, false, labels, 1).await.is_err());
        assert!(store.load().unwrap().rules.is_empty());
    }
}
