//! A newer Claude Code, offered in the top bar the way Outerwordy's own update is. How to look
//! for it and install it depends on how the `claude` on the `PATH` was installed: Claude's own
//! installer (`native`) or Homebrew (`brew`).

mod brew;
mod native;

use serde::{Deserialize, Serialize};

use crate::Result;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeUpdate {
    pub current: String,
    pub latest: String,
}

/// A version's numeric parts, for comparing `2.1.332` with `2.1.323` as numbers.
fn version_key(version: &str) -> Vec<u64> {
    version.split(|c: char| !c.is_ascii_digit()).filter_map(|part| part.parse().ok()).collect()
}

/// The update to offer when `latest` really is newer than `current`.
fn newer(current: &str, latest: &str) -> Option<ClaudeUpdate> {
    (version_key(latest) > version_key(current))
        .then(|| ClaudeUpdate { current: current.to_owned(), latest: latest.to_owned() })
}

/// Asks whether Claude Code is behind. `refresh` asks the source again (slow with Homebrew, so
/// hourly); without it the answer comes from what is already known. `Ok(None)` when it is
/// current or there is nothing to ask.
pub fn check(refresh: bool) -> Result<Option<ClaudeUpdate>> {
    match native::installed() {
        Some(current) => Ok(native::check(&current, refresh)),
        None => brew::check(refresh),
    }
}

/// Updates Claude Code. `Ok(None)` when it was already current, else the new version. Running
/// sessions keep the version they started with; new ones get the update.
pub fn upgrade() -> Result<Option<String>> {
    match native::installed() {
        Some(current) => native::upgrade(&current),
        None => brew::upgrade(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_only_a_higher_version() {
        assert_eq!(newer("2.1.99", "2.1.100"), Some(ClaudeUpdate { current: "2.1.99".into(), latest: "2.1.100".into() }));
        assert_eq!(newer("2.1.357", "2.1.357"), None);
        assert_eq!(newer("2.1.357", "2.1.352"), None);
    }
}
