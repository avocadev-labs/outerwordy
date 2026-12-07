//! Claude Code installed with Homebrew: whether a newer version is out, and upgrading it. The
//! top bar offers the upgrade the way it offers Outerwordy's own update. A Claude installed any
//! other way is not this module's business, so the check simply finds nothing.

use std::process::Command;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, Result};

/// The Homebrew name of Claude Code, as a cask or a formula.
const PACKAGE: &str = "claude-code";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeUpdate {
    pub current: String,
    pub latest: String,
}

/// Reads `brew outdated --json=v2`: the Claude Code entry, cask or formula, when there is one.
pub fn parse_outdated(body: &str) -> Option<ClaudeUpdate> {
    let v: Value = serde_json::from_str(body).ok()?;
    let entries = ["casks", "formulae"].into_iter().filter_map(|k| v[k].as_array()).flatten();
    let entry = entries.into_iter().find(|e| e["name"] == PACKAGE)?;
    let current = entry["installed_versions"].as_array()?.last()?.as_str()?.to_owned();
    let latest = entry["current_version"].as_str()?.to_owned();
    // `--greedy` reports any difference, so a Claude that updated itself past a stale Homebrew
    // list would be offered a "newer" version that is really older.
    (version_key(&latest) > version_key(&current)).then_some(ClaudeUpdate { current, latest })
}

/// A version's numeric parts, for comparing `2.1.332` with `2.1.323` as numbers.
fn version_key(version: &str) -> Vec<u64> {
    version.split(|c: char| !c.is_ascii_digit()).filter_map(|part| part.parse().ok()).collect()
}

/// One brew at a time: a check's `brew update` holds Homebrew's lock, and an upgrade started
/// meanwhile would sit waiting on it for minutes.
static BREW: Mutex<()> = Mutex::new(());

fn brew(args: &[&str]) -> Result<std::process::Output> {
    Command::new("brew")
        .args(args)
        // The index is refreshed by `check`; letting `upgrade` refresh it again (and tidy up
        // afterwards) is what made one click take minutes.
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .env("HOMEBREW_NO_INSTALL_CLEANUP", "1")
        .env("HOMEBREW_NO_ENV_HINTS", "1")
        .output()
        .map_err(|e| Error::Other(format!("couldn't run brew: {e}")))
}

fn outdated() -> Result<Option<ClaudeUpdate>> {
    // `--greedy` because a self-updating cask is otherwise never reported as outdated.
    let out = brew(&["outdated", "--greedy", "--json=v2", PACKAGE])?;
    Ok(parse_outdated(&String::from_utf8_lossy(&out.stdout)))
}

/// Asks whether Claude Code is behind, first refreshing Homebrew's package list when `refresh`
/// (slow, so hourly; the quick form answers from the list on disk). `Ok(None)` when it is
/// current, not installed with Homebrew, or there is no Homebrew at all.
pub fn check(refresh: bool) -> Result<Option<ClaudeUpdate>> {
    let _one = BREW.lock().unwrap_or_else(|e| e.into_inner());
    if Command::new("brew").arg("--version").output().is_err() {
        return Ok(None);
    }
    if refresh {
        // Offline is fine: the list on disk still answers, just possibly a little late.
        let _ = brew(&["update", "--quiet"]);
    }
    outdated()
}

/// Upgrades Claude Code and confirms brew really moved it, since brew also exits 0 when it skips
/// the upgrade. `Ok(None)` when it was already current (upgraded elsewhere), else the new version.
/// Running sessions keep the version they started with; new ones get the upgrade.
pub fn upgrade() -> Result<Option<String>> {
    let _one = BREW.lock().unwrap_or_else(|e| e.into_inner());
    let Some(wanted) = outdated()? else { return Ok(None) };
    let out = brew(&["upgrade", PACKAGE])?;
    if !out.status.success() {
        return Err(Error::Other(format!("brew upgrade: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    match outdated()? {
        Some(still) => Err(Error::Other(format!("brew left Claude Code at {}", still.current))),
        None => Ok(Some(wanted.latest)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_an_outdated_cask() {
        let body = r#"{"formulae":[],"casks":[{"name":"claude-code","installed_versions":["2.1.300"],"current_version":"2.1.326"}]}"#;
        assert_eq!(parse_outdated(body), Some(ClaudeUpdate { current: "2.1.300".into(), latest: "2.1.326".into() }));
    }

    #[test]
    fn finds_an_outdated_formula() {
        let body = r#"{"formulae":[{"name":"claude-code","installed_versions":["1.0.0"],"current_version":"1.1.0"}],"casks":[]}"#;
        assert_eq!(parse_outdated(body).map(|u| u.latest), Some("1.1.0".into()));
    }

    #[test]
    fn nothing_when_the_installed_version_is_newer() {
        let body = r#"{"formulae":[],"casks":[{"name":"claude-code","installed_versions":["2.1.332"],"current_version":"2.1.323"}]}"#;
        assert_eq!(parse_outdated(body), None);
    }

    #[test]
    fn nothing_when_current_or_unreadable() {
        assert_eq!(parse_outdated(r#"{"formulae":[],"casks":[]}"#), None);
        assert_eq!(parse_outdated(""), None);
    }
}
