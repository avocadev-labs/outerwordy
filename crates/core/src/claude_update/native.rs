//! Claude Code installed with its own installer: `~/.local/bin/claude` links to
//! `~/.local/share/claude/versions/<version>`. It updates itself sooner or later; the button
//! brings the update now, and resting sessions move onto it.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;

use serde_json::Value;

use super::{newer, version_key, ClaudeUpdate};
use crate::{agents, Error, Result};

/// Where the installer publishes each channel's current version, as one line of text.
const RELEASES: &str = "https://downloads.claude.ai/claude-code-releases";

/// Offline must not hold the check up: the answer is one short line.
const FETCH_SECONDS: &str = "10";

/// A release channel and the newest version last read from it.
type Remembered = (&'static str, String);

/// The newest version last read from the release channel, kept for the quick check on window
/// focus so that one does not go to the network. The channel is kept with it: the two channels
/// are at different versions, so one's answer says nothing about the other.
static LATEST: Mutex<Option<Remembered>> = Mutex::new(None);

/// The version of the `claude` new sessions get, when Claude's own installer put it there.
pub fn installed() -> Option<String> {
    agents::installed_claude().as_deref().and_then(version_of)
}

/// The version a Claude binary is, when its path is the installer's `claude/versions/<version>`.
fn version_of(program: &Path) -> Option<String> {
    let versions = program.parent()?;
    let in_installer_folder = versions.file_name()? == "versions" && versions.parent()?.file_name()? == "claude";
    let version = program.file_name()?.to_str()?;
    (in_installer_folder && is_version(version)).then(|| version.to_owned())
}

/// Numbers and dots only, so a web error page is never taken for a version.
fn is_version(text: &str) -> bool {
    version_key(text).len() >= 2 && text.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// The release channel Claude's settings ask for: `stable`, or `latest` when unset or unreadable.
fn channel_of(settings: &str) -> &'static str {
    let chosen = serde_json::from_str::<Value>(settings).ok();
    match chosen.as_ref().and_then(|v| v["autoUpdatesChannel"].as_str()) {
        Some("stable") => "stable",
        _ => "latest",
    }
}

fn channel() -> &'static str {
    let settings = dirs::home_dir().map(|home| home.join(".claude/settings.json"));
    channel_of(&settings.and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default())
}

/// Reads the channel's current version from the release server. `None` offline or on any answer
/// that is not a version.
fn fetch_latest(channel: &str) -> Option<String> {
    let url = format!("{RELEASES}/{channel}");
    let out = Command::new("curl")
        .args(["-fsS", "--max-time", FETCH_SECONDS, &url])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let version = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success() && is_version(&version)).then_some(version)
}

/// What to remember for `channel` after a look that `fetched` a version or none: the fetched
/// one, else what was `known`, unless that was read from the other channel.
fn remember(known: Option<Remembered>, channel: &'static str, fetched: Option<String>) -> Option<Remembered> {
    match fetched {
        Some(version) => Some((channel, version)),
        None => known.filter(|(of, _)| *of == channel),
    }
}

/// The newest version known: read again when `refresh`, else the one remembered. Offline keeps
/// the remembered one. The network read comes before the lock, so a slow one never holds up
/// the quick check.
fn latest(refresh: bool) -> Option<String> {
    let channel = channel();
    let fetched = if refresh { fetch_latest(channel) } else { None };
    let mut known = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    *known = remember(known.take(), channel, fetched);
    known.as_ref().map(|(_, version)| version.clone())
}

/// Whether the release channel has a newer Claude Code than `current`.
pub fn check(current: &str, refresh: bool) -> Option<ClaudeUpdate> {
    newer(current, &latest(refresh)?)
}

/// What an update run came to: the new version, `None` when there was nothing newer, or an error
/// when a newer one is known and Claude stayed where it was.
fn outcome(before: &str, after: &str, wanted: Option<&str>) -> Result<Option<String>> {
    if version_key(after) > version_key(before) {
        return Ok(Some(after.to_owned()));
    }
    match wanted.and_then(|latest| newer(after, latest)) {
        Some(_) => Err(Error::Other(format!("claude update left Claude Code at {after}"))),
        None => Ok(None),
    }
}

/// Why a failed `claude update` says it failed: its error output, else its normal output, else
/// its exit `status`, so the message is never empty.
fn failure(stderr: &str, stdout: &str, status: &str) -> String {
    [stderr.trim(), stdout.trim()].into_iter().find(|text| !text.is_empty()).unwrap_or(status).to_owned()
}

/// Runs Claude's own `claude update` and confirms the installed version really moved, reading
/// it again afterwards. `current` is the version before the run.
pub fn upgrade(current: &str) -> Result<Option<String>> {
    let out = Command::new("claude")
        .arg("update")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::Other(format!("couldn't run claude update: {e}")))?;
    if !out.status.success() {
        let why = failure(&String::from_utf8_lossy(&out.stderr), &String::from_utf8_lossy(&out.stdout), &out.status.to_string());
        return Err(Error::Other(format!("claude update: {why}")));
    }
    let after = installed().unwrap_or_else(|| current.to_owned());
    outcome(current, &after, latest(false).as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_from_the_installer_path() {
        let program = Path::new("/Users/x/.local/share/claude/versions/2.1.357");
        assert_eq!(version_of(program), Some("2.1.357".into()));
    }

    #[test]
    fn other_installs_are_not_native() {
        assert_eq!(version_of(Path::new("/opt/homebrew/Caskroom/claude-code/2.1.352/claude")), None);
        assert_eq!(version_of(Path::new("/Users/x/other/versions/2.1.357")), None);
        assert_eq!(version_of(Path::new("/Users/x/.local/share/claude/versions/bundles")), None);
    }

    #[test]
    fn only_numbers_and_dots_are_a_version() {
        assert!(is_version("2.1.357"));
        assert!(!is_version("<html>503</html>"));
        assert!(!is_version("357"));
        assert!(!is_version(""));
    }

    #[test]
    fn channel_follows_claude_settings() {
        assert_eq!(channel_of(r#"{"autoUpdatesChannel":"stable"}"#), "stable");
        assert_eq!(channel_of(r#"{"autoUpdatesChannel":"latest"}"#), "latest");
        assert_eq!(channel_of("{}"), "latest");
        assert_eq!(channel_of(""), "latest");
    }

    #[test]
    fn a_failed_refresh_keeps_the_remembered_version() {
        let known = Some(("latest", "2.1.357".to_owned()));
        assert_eq!(remember(known.clone(), "latest", None), known);
        assert_eq!(remember(known, "latest", Some("2.1.358".into())), Some(("latest", "2.1.358".into())));
    }

    #[test]
    fn nothing_remembered_and_no_refresh_is_unknown() {
        assert_eq!(remember(None, "latest", None), None);
    }

    #[test]
    fn another_channels_version_is_not_used() {
        assert_eq!(remember(Some(("latest", "2.1.357".into())), "stable", None), None);
    }

    #[test]
    fn a_failed_update_always_says_something() {
        assert_eq!(failure(" no network\n", "checking", "exit status: 1"), "no network");
        assert_eq!(failure("\n", " up to date \n", "exit status: 1"), "up to date");
        assert_eq!(failure("", " \n", "exit status: 1"), "exit status: 1");
    }

    #[test]
    fn an_update_that_moved_reports_the_new_version() {
        assert_eq!(outcome("2.1.356", "2.1.357", Some("2.1.357")).unwrap(), Some("2.1.357".into()));
    }

    #[test]
    fn nothing_newer_is_not_an_error() {
        assert_eq!(outcome("2.1.357", "2.1.357", Some("2.1.357")).unwrap(), None);
        assert_eq!(outcome("2.1.357", "2.1.357", None).unwrap(), None);
    }

    #[test]
    fn staying_behind_a_known_version_is_an_error() {
        assert!(outcome("2.1.356", "2.1.356", Some("2.1.357")).is_err());
    }
}
