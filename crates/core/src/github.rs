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

/// Where an open pull request stands, as the rail colours it. Only an approved one without
/// conflicts gets a Merge button; one with conflicts gets Resolve conflicts, draft or not.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PrState {
    Approved,
    ChangesRequested,
    ReviewRequested,
    Conflicts,
    Draft,
    Open,
}

/// One open pull request, drafts too.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OpenPr {
    pub number: u32,
    pub title: String,
    pub author: String,
    pub url: String,
    pub created_at: String,
    pub state: PrState,
    /// The branch it merges from, which a Resolve conflicts session works on.
    pub branch: String,
}

/// What `gh pr list --json` answers with, only the fields read here.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhPr {
    number: u32,
    title: String,
    author: GhLogin,
    url: String,
    created_at: String,
    is_draft: bool,
    head_ref_name: String,
    mergeable: String,
    latest_reviews: Vec<GhReview>,
    review_requests: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct GhLogin {
    login: String,
}

#[derive(Deserialize)]
struct GhReview {
    state: String,
}

const PR_FIELDS: &str = "number,title,author,url,createdAt,isDraft,headRefName,mergeable,latestReviews,reviewRequests";

/// Reads the latest reviews rather than `reviewDecision`, which stays empty in a repo without
/// branch rules (all of ours), even after an approval.
fn state_of(pr: &GhPr) -> PrState {
    let any = |state: &str| pr.latest_reviews.iter().any(|r| r.state == state);
    if pr.mergeable == "CONFLICTING" {
        PrState::Conflicts
    } else if pr.is_draft {
        PrState::Draft
    } else if any("CHANGES_REQUESTED") {
        PrState::ChangesRequested
    } else if any("APPROVED") {
        PrState::Approved
    } else if !pr.review_requests.is_empty() {
        PrState::ReviewRequested
    } else {
        PrState::Open
    }
}

/// The open pull requests in a `gh pr list --json` answer.
fn open_prs_from(json: &str) -> Option<Vec<OpenPr>> {
    let prs: Vec<GhPr> = serde_json::from_str(json).ok()?;
    Some(
        prs.into_iter()
            .map(|pr| OpenPr {
                state: state_of(&pr),
                number: pr.number,
                title: pr.title,
                author: pr.author.login,
                url: pr.url,
                created_at: pr.created_at,
                branch: pr.head_ref_name,
            })
            .collect(),
    )
}

/// The open pull requests of `owner/name`, or why `gh` could not list them.
pub fn open_prs(slug: &str) -> Result<Vec<OpenPr>, String> {
    let out = Command::new("gh")
        .args(["pr", "list", "-R", slug, "--state", "open", "--limit", "50", "--json", PR_FIELDS])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    open_prs_from(&String::from_utf8_lossy(&out.stdout)).ok_or_else(|| "gh gave an answer that could not be read".into())
}

/// Merges pull request `number` of `owner/name` and deletes its branch. A merge commit first,
/// as `land.sh` does; a repo that only allows squash or rebase gets that instead.
/// A draft is marked ready first, since GitHub refuses to merge one. Returns why it could not merge.
pub fn merge_pr(slug: &str, number: u32, draft: bool) -> Result<(), String> {
    let number = number.to_string();
    if draft {
        let out = Command::new("gh")
            .args(["pr", "ready", &number, "-R", slug])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
        }
    }
    let mut why = String::new();
    for method in ["--merge", "--squash", "--rebase"] {
        let out = Command::new("gh")
            .args(["pr", "merge", &number, "-R", slug, method, "--delete-branch"])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            return Ok(());
        }
        why = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        if !why.contains("not allowed") {
            break;
        }
    }
    Err(why)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pr(draft: bool, mergeable: &str, reviews: &[&str], requested: usize) -> String {
        let reviews: Vec<String> = reviews.iter().map(|s| format!("{{\"state\":\"{s}\"}}")).collect();
        let requests = vec!["{}"; requested].join(",");
        format!(
            "{{\"number\":7,\"title\":\"T\",\"author\":{{\"login\":\"dor\"}},\"url\":\"u\",\"createdAt\":\"2026-12-12T00:00:00Z\",\
             \"isDraft\":{draft},\"headRefName\":\"b\",\"mergeable\":\"{mergeable}\",\"latestReviews\":[{}],\"reviewRequests\":[{requests}]}}",
            reviews.join(",")
        )
    }

    fn states(prs: &[String]) -> Vec<PrState> {
        open_prs_from(&format!("[{}]", prs.join(","))).unwrap().into_iter().map(|p| p.state).collect()
    }

    #[test]
    fn each_pr_gets_its_state_drafts_too() {
        let prs = [
            pr(true, "MERGEABLE", &["APPROVED"], 0),
            pr(true, "CONFLICTING", &[], 0),
            pr(false, "MERGEABLE", &["APPROVED"], 0),
            pr(false, "MERGEABLE", &["APPROVED", "CHANGES_REQUESTED"], 0),
            pr(false, "CONFLICTING", &["APPROVED"], 0),
            pr(false, "UNKNOWN", &["COMMENTED"], 1),
            pr(false, "MERGEABLE", &[], 0),
        ];
        assert_eq!(
            states(&prs),
            [
                PrState::Draft,
                PrState::Conflicts,
                PrState::Approved,
                PrState::ChangesRequested,
                PrState::Conflicts,
                PrState::ReviewRequested,
                PrState::Open
            ]
        );
        assert_eq!(open_prs_from("not json"), None);
    }

    #[test]
    fn the_four_counts_become_a_plan_and_anything_else_is_refused() {
        assert_eq!(plan_from("12\t9\t2\t30"), Some(Plan { done: 9, total: 12, open_prs: 2, merged_prs: 30 }));
        assert_eq!(plan_from("12\t9\t2"), None);
        assert_eq!(plan_from(""), None);
        assert_eq!(plan_from("a\tb\tc\td"), None);
    }
}
