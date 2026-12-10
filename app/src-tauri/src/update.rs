//! The update notice: Nebula says when a newer release is out, with a link to the download page. Nothing is
//! downloaded or installed here; the person updates as they installed.
//!
//! - **The check:** at most once a day, GitHub's `releases/latest` page of the releases repository is asked for its
//!   redirect (not followed), which names the latest release's tag (`os-v1.0.1`). Prereleases are never "latest", so
//!   a release candidate isn't offered. No identifier, no usage data: GitHub sees the request and the IP, like anyone
//!   opening the releases page.
//! - **The check-in:** with each check that asks (at most once a day), the site is told this install is in use:
//!   [`PING_URL`] with a random id made once ([`install_id`], `install-id` in the data folder), the version and the
//!   system. Nothing else, and nothing is waited for: a site that's down changes nothing. It counts the installs in use
//!   and their versions (downloads alone said neither). Only once the person said yes (setup's box, Settings ›
//!   About: `usage_ping`), and off with the check.
//! - **Off:** Settings › About, `MARV_NO_UPDATE_CHECK` (any value) or `CI` in the environment, and debug builds (their
//!   version is the workspace's, not a release's).
//! - The last answer is kept in the app's data folder (`update-check.json`), so a launch within the day asks nothing.

use std::path::{Path, PathBuf};
use std::time::Duration;

use semver::Version;
use serde::{Deserialize, Serialize};

/// The latest release's page; its redirect names the tag.
pub const LATEST_URL: &str = "https://github.com/Flologix/marv-os-releases/releases/latest";
/// Where the bar's Download button goes: the site picks the right file for the person's system.
pub const DOWNLOAD_URL: &str = "https://www.flologixai.com/nebula";
/// The daily check-in (the site's `worker/nebula-usage.ts`).
pub const PING_URL: &str = "https://www.flologixai.com/api/nebula/ping";
/// A day between checks.
const FRESH_SECS: u64 = 24 * 60 * 60;
const TIMEOUT: Duration = Duration::from_secs(10);

/// A newer release, for the page's bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub version: String,
    /// Its release notes.
    pub notes_url: String,
    pub download_url: String,
}

/// Whether the check may run: not with `MARV_NO_UPDATE_CHECK` or `CI` set, nor in a debug build.
pub fn enabled(setting_on: bool, env: impl Fn(&str) -> Option<String>, debug: bool) -> bool {
    setting_on && !debug && env("MARV_NO_UPDATE_CHECK").is_none() && env("CI").is_none()
}

/// The version a release tag names (`os-v1.0.1`, or the URL ending in it). `None` for anything else.
pub fn tag_version(location: &str) -> Option<Version> {
    let tag = location.trim_end_matches('/').rsplit('/').next()?;
    Version::parse(tag.strip_prefix("os-v")?).ok()
}

/// `latest` when it's newer than `current` (this build's version). A build whose version doesn't parse is offered
/// nothing.
pub fn newer(current: &str, latest: &Version) -> Option<Update> {
    let current = Version::parse(current).ok()?;
    (latest > &current).then(|| Update {
        version: latest.to_string(),
        notes_url: format!("https://github.com/Flologix/marv-os-releases/releases/tag/os-v{latest}"),
        download_url: DOWNLOAD_URL.to_string(),
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Checked {
    /// Seconds since the epoch.
    at: u64,
    latest: String,
}

fn cache_path(data: &Path) -> PathBuf {
    data.join("update-check.json")
}

fn load(data: &Path) -> Option<Checked> {
    serde_json::from_str(&std::fs::read_to_string(cache_path(data)).ok()?).ok()
}

fn save(data: &Path, checked: &Checked) {
    if let Ok(text) = serde_json::to_string(checked) {
        let _ = std::fs::create_dir_all(data);
        let _ = std::fs::write(cache_path(data), text);
    }
}

/// Where a renamed repository's `releases/latest` now is: GitHub answers the old name with a redirect to the new name's
/// `releases/latest` (not to the tag), which is asked once more. Only a github.com `releases/latest` page is followed.
pub fn moved_latest(location: &str) -> Option<&str> {
    (location.starts_with("https://github.com/") && location.trim_end_matches('/').ends_with("/releases/latest"))
        .then_some(location)
}

/// The latest release's version from GitHub: the `releases/latest` redirect's tag (through one rename of the
/// releases repository, see [`moved_latest`]). `None` on any failure.
async fn fetch_latest(url: &str, current: &str) -> Option<Version> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
        .connect_timeout(TIMEOUT)
        .user_agent(format!("Nebula/{current}"))
        .build()
        .ok()?;
    let ask = |url: String| {
        let client = client.clone();
        async move {
            let response = client.get(url).send().await.ok()?;
            response.headers().get(reqwest::header::LOCATION)?.to_str().ok().map(str::to_string)
        }
    };
    let location = ask(url.to_string()).await?;
    if let Some(version) = tag_version(&location) {
        return Some(version);
    }
    let moved = moved_latest(&location)?.to_string();
    tag_version(&ask(moved).await?)
}

/// Whether the kept answer is under a day old: the next [`latest`] asks nothing (and nothing checks in).
pub fn fresh(data: &Path, now: u64) -> bool {
    load(data).is_some_and(|c| now.saturating_sub(c.at) < FRESH_SECS)
}

/// This install's random id (32 hex characters), made the first time and kept in the data folder. One that can't be
/// kept is made anew each time, which only counts this install twice.
pub fn install_id(data: &Path) -> String {
    let path = data.join("install-id");
    if let Ok(id) = std::fs::read_to_string(&path).map(|s| s.trim().to_string())
        && id.len() == 32
        && id.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return id;
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    let _ = std::fs::create_dir_all(data);
    let _ = std::fs::write(&path, &id);
    id
}

/// The check-in's address: the install, this build's version and the system (`macos`, `windows`, `linux`).
pub fn ping_url(base: &str, install: &str, version: &str, os: &str) -> String {
    format!("{base}?install={install}&v={version}&os={os}")
}

/// Sends the check-in; its answer and any failure are ignored.
pub async fn ping(url: String, current: &str) {
    if let Ok(client) = reqwest::Client::builder().timeout(TIMEOUT).user_agent(format!("Nebula/{current}")).build() {
        let _ = client.get(url).send().await;
    }
}

/// The latest release's version: the kept answer while it's under a day old, else asked again (and kept). A failed
/// check isn't kept, so the next one asks again.
pub async fn latest(data: &Path, url: &str, current: &str, now: u64) -> Option<Version> {
    if let Some(checked) = load(data).filter(|c| now.saturating_sub(c.at) < FRESH_SECS) {
        return Version::parse(&checked.latest).ok();
    }
    let latest = fetch_latest(url, current).await?;
    save(data, &Checked { at: now, latest: latest.to_string() });
    Some(latest)
}

#[cfg(test)]
mod tests {

    /// A renamed releases repository answers with its new name's `releases/latest`, which is asked again; nothing
    /// else is followed.
    #[test]
    fn a_renamed_repositorys_latest_page_is_followed_once() {
        let moved = "https://github.com/Flologix/nebula-releases/releases/latest";
        assert_eq!(moved_latest(moved), Some(moved));
        assert_eq!(moved_latest("https://github.com/Flologix/nebula-releases/releases/tag/os-v1.1.0"), None);
        assert_eq!(moved_latest("https://example.com/x/releases/latest"), None);
        assert!(tag_version(moved).is_none(), "the moved page names no tag: it's asked again");
    }
    use super::*;

    #[test]
    fn a_release_tag_names_its_version() {
        let v = |s: &str| tag_version(s).map(|v| v.to_string());
        assert_eq!(v("https://github.com/Flologix/marv-os-releases/releases/tag/os-v1.0.1").as_deref(), Some("1.0.1"));
        assert_eq!(v("os-v1.2.0-rc.1").as_deref(), Some("1.2.0-rc.1"));
        assert_eq!(v("https://github.com/Flologix/marv-os-releases/releases/tag/os-v1.0.1/").as_deref(), Some("1.0.1"));
        // No release yet (GitHub sends the list) or another tag: nothing.
        assert_eq!(v("https://github.com/Flologix/marv-os-releases/releases"), None);
        assert_eq!(v("https://github.com/Flologix/marv-os-releases/releases/tag/v0.16.5"), None);
    }

    #[test]
    fn only_a_newer_release_is_offered() {
        let latest = Version::parse("1.0.1").unwrap();
        let update = newer("1.0.0", &latest).unwrap();
        assert_eq!(update.version, "1.0.1");
        assert_eq!(update.notes_url, "https://github.com/Flologix/marv-os-releases/releases/tag/os-v1.0.1");
        assert!(newer("1.0.1", &latest).is_none());
        assert!(newer("1.1.0", &latest).is_none());
        // A release candidate is offered its release.
        assert!(newer("1.0.1-rc.1", &latest).is_some());
        assert!(newer("not a version", &latest).is_none());
    }

    #[test]
    fn off_by_setting_environment_or_debug_build() {
        let none = |_: &str| None;
        assert!(enabled(true, none, false));
        assert!(!enabled(false, none, false));
        assert!(!enabled(true, none, true));
        assert!(!enabled(true, |k: &str| (k == "MARV_NO_UPDATE_CHECK").then(|| "1".into()), false));
        assert!(!enabled(true, |k: &str| (k == "CI").then(|| "true".into()), false));
    }

    #[test]
    fn an_install_keeps_one_random_id() {
        let dir = tempfile::tempdir().unwrap();
        let id = install_id(dir.path());
        assert_eq!(id.len(), 32);
        assert_eq!(install_id(dir.path()), id, "kept");
        std::fs::write(dir.path().join("install-id"), "not an id").unwrap();
        assert_ne!(install_id(dir.path()), "not an id");
        assert_eq!(
            ping_url(PING_URL, "0123456789abcdef0123456789abcdef", "1.1.5", "macos"),
            "https://www.flologixai.com/api/nebula/ping?install=0123456789abcdef0123456789abcdef&v=1.1.5&os=macos"
        );
    }

    #[tokio::test]
    async fn a_fresh_answer_is_used_without_asking() {
        let dir = tempfile::tempdir().unwrap();
        save(dir.path(), &Checked { at: 1_000, latest: "1.0.3".into() });
        // The URL can't answer: only the kept answer can give 1.0.3.
        let got = latest(dir.path(), "http://127.0.0.1:9/never", "1.0.0", 1_000 + FRESH_SECS - 1).await;
        assert_eq!(got.map(|v| v.to_string()).as_deref(), Some("1.0.3"));
        // A day later it asks again, and a failed check gives nothing.
        assert_eq!(latest(dir.path(), "http://127.0.0.1:9/never", "1.0.0", 1_000 + FRESH_SECS).await, None);
    }
}
