//! GitHub through the `gh` CLI, which is already signed in on each machine. No token handling
//! here: if `gh auth status` fails, everything returns `None` and the app says so.

use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::model::Plan;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GhUser {
    pub login: String,
    pub avatar_url: String,
}

fn gh(args: &[&str]) -> Option<String> {
    let out = Command::new("gh").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// The signed-in user, or `None` when `gh` is missing or logged out.
pub fn me() -> Option<GhUser> {
    serde_json::from_str(&gh(&["api", "user", "--jq", "{login: .login, avatarUrl: .avatar_url}"])?).ok()
}

/// The organisations the signed-in user belongs to, or `None` when `gh` cannot say.
pub fn orgs() -> Option<Vec<String>> {
    Some(gh(&["api", "user/orgs", "--jq", ".[].login"])?.lines().map(str::to_owned).collect())
}

pub fn user(login: &str) -> Option<GhUser> {
    serde_json::from_str(&gh(&["api", &format!("users/{login}"), "--jq", "{login: .login, avatarUrl: .avatar_url}"])?).ok()
}

/// One request that asks GitHub for the four counts, instead of listing every issue and pull
/// request to count them: a public repo with thousands of issues took minutes that way.
const PLAN_QUERY: &str = "query($owner: String!, $name: String!) { repository(owner: $owner, name: $name) { \
    issues { totalCount } closed: issues(states: CLOSED) { totalCount } \
    open: pullRequests(states: OPEN) { totalCount } merged: pullRequests(states: MERGED) { totalCount } } }";
const PLAN_COUNTS: &str = ".data.repository | [.issues.totalCount, .closed.totalCount, .open.totalCount, .merged.totalCount] | @tsv";

/// The four tab-separated counts GitHub answered with: total issues, closed issues, open pull
/// requests, merged pull requests.
fn plan_from(counts: &str) -> Option<Plan> {
    let n: Vec<u32> = counts.split('\t').map(|c| c.trim().parse().ok()).collect::<Option<_>>()?;
    match n[..] {
        [total, done, open_prs, merged_prs] => Some(Plan { done, total, open_prs, merged_prs }),
        _ => None,
    }
}

/// Closed / total issues (pull requests excluded), open and merged pull requests for `owner/name`.
pub fn plan(slug: &str) -> Option<Plan> {
    let (owner, name) = slug.split_once('/')?;
    plan_from(&gh(&["api", "graphql", "-f", &format!("query={PLAN_QUERY}"), "-f", &format!("owner={owner}"), "-f", &format!("name={name}"), "--jq", PLAN_COUNTS])?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_counts_become_a_plan_and_anything_else_is_refused() {
        assert_eq!(plan_from("12\t9\t2\t30"), Some(Plan { done: 9, total: 12, open_prs: 2, merged_prs: 30 }));
        assert_eq!(plan_from("12\t9\t2"), None);
        assert_eq!(plan_from(""), None);
        assert_eq!(plan_from("a\tb\tc\td"), None);
    }
}
