//! GitHub through the `gh` CLI, which is already signed in on each machine. No token handling
//! here: if `gh auth status` fails, everything returns `None` and the app says so.

use std::collections::HashMap;
use std::process::Command;

use chrono::{DateTime, Utc};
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

/// The newest release of a repo, as the Status view shows it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    /// The tag without its leading `v`.
    pub version: String,
    pub published_at: DateTime<Utc>,
    /// One plain sentence about what is new, when whoever landed the change wrote one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whats_new: Option<String>,
}

/// The sentence in a release's notes, or `None` when they only name branches. Avocado Sync writes
/// the notes from merge subjects, so a sentence is what follows `Merge <branch>: `.
fn whats_new(notes: &str) -> Option<String> {
    notes.lines().find_map(|line| {
        let line = line.trim().trim_start_matches(['-', '*']).trim();
        let said = match line.strip_prefix("Merge ") {
            Some(rest) => rest.split_once(": ").filter(|(branch, _)| !branch.contains(' '))?.1,
            None => line,
        };
        let said = said.trim();
        let sentence = said.contains(' ') && !said.starts_with('#') && !said.contains("://");
        sentence.then(|| said.to_owned())
    })
}

/// A GraphQL query naming each repo `r<index>`. Slugs that are not plain `owner/name` are left
/// out, since they are written into the query.
fn releases_query(slugs: &[String]) -> String {
    let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let repos: String = slugs
        .iter()
        .enumerate()
        .filter_map(|(i, slug)| slug.split_once('/').map(|(owner, name)| (i, owner, name)))
        .filter(|(_, owner, name)| plain(owner) && plain(name))
        .map(|(i, owner, name)| {
            format!("r{i}: repository(owner: \"{owner}\", name: \"{name}\") {{ latestRelease {{ tagName publishedAt description }} }} ")
        })
        .collect();
    format!("query {{ {repos}}}")
}

/// The releases in GitHub's answer, by repo. A repo with none, or that this account cannot see,
/// is left out. `None` when the answer holds no data at all.
fn releases_from(json: &str, slugs: &[String]) -> Option<HashMap<String, Release>> {
    let answer: serde_json::Value = serde_json::from_str(json).ok()?;
    let data = answer.get("data")?.as_object()?;
    let release = |i: usize| {
        let latest = data.get(&format!("r{i}"))?.get("latestRelease")?;
        let text = |key: &str| latest.get(key)?.as_str();
        Some(Release {
            version: text("tagName")?.trim_start_matches('v').to_owned(),
            published_at: text("publishedAt")?.parse().ok()?,
            whats_new: text("description").and_then(whats_new),
        })
    };
    Some(slugs.iter().enumerate().filter_map(|(i, slug)| Some((slug.clone(), release(i)?))).collect())
}

/// The newest release of every repo in `slugs`, in one request however many there are.
/// `None` when GitHub could not be asked.
pub fn latest_releases(slugs: &[String]) -> Option<HashMap<String, Release>> {
    if slugs.is_empty() {
        return Some(HashMap::new());
    }
    // `gh` fails when one repo is out of reach, yet still prints what it got for the others.
    let out = Command::new("gh").args(["api", "graphql", "-f", &format!("query={}", releases_query(slugs))]).output().ok()?;
    releases_from(&String::from_utf8_lossy(&out.stdout), slugs)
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
    /// For a Combine & resolve pull request, the ones it holds; they are closed once it exists.
    #[serde(skip)]
    pub includes: Vec<u32>,
    /// The commit its branch points at, and the branch it merges into.
    #[serde(skip)]
    pub head_oid: String,
    #[serde(skip)]
    pub base: String,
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
    #[serde(default)]
    head_ref_oid: String,
    #[serde(default)]
    base_ref_name: String,
    #[serde(default)]
    body: String,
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

const PR_FIELDS: &str = "number,title,author,url,createdAt,isDraft,headRefName,headRefOid,baseRefName,body,mergeable,latestReviews,reviewRequests";

/// The branch prefix Combine & resolve sessions push (`prPrompts.ts`).
const COMBINE_BRANCH: &str = "combine/";

/// The pull requests a combined one holds: its body's "Includes #N" lines (`prPrompts.ts`).
/// Any other pull request holds none, whatever its body says.
fn includes_of(branch: &str, body: &str) -> Vec<u32> {
    if !branch.starts_with(COMBINE_BRANCH) {
        return Vec::new();
    }
    body.lines()
        .filter_map(|line| line.trim_start_matches(['-', '*', ' ']).strip_prefix("Includes #"))
        .filter_map(|rest| rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok())
        .collect()
}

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
                includes: includes_of(&pr.head_ref_name, &pr.body),
                head_oid: pr.head_ref_oid,
                base: pr.base_ref_name,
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

/// The branches and last commits of `owner/name`'s latest merged pull requests, which tell a
/// squash-merged branch apart from work in progress (`tidy`). Empty when `gh` cannot say.
pub fn merged_heads(slug: &str) -> Vec<crate::tidy::MergedHead> {
    let Ok(out) = Command::new("gh")
        .args(["pr", "list", "-R", slug, "--state", "merged", "--limit", "100", "--json", "headRefName,headRefOid"])
        .args(["--jq", ".[] | \"\\(.headRefName) \\(.headRefOid)\""])
        .output()
    else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(branch, oid)| crate::tidy::MergedHead { branch: branch.to_owned(), oid: oid.to_owned() })
        .collect()
}

/// The ids of the invitations in a `user/repository_invitations` listing (one "id inviter repo"
/// line each) that someone in `team` sent for a repo someone in `team` owns. Both must match, so
/// a stray name among the apps' people cannot let a stranger's invitation in.
fn invitations_from(listing: &str, team: &[String]) -> Vec<String> {
    let known = |login: &str| team.iter().any(|member| member.eq_ignore_ascii_case(login));
    listing
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let (id, inviter, repo) = (parts.next()?, parts.next()?, parts.next()?);
            (known(inviter) && known(repo.split('/').next()?)).then(|| id.to_owned())
        })
        .collect()
}

/// Accepts the repository invitations waiting for the signed-in person that someone in `team`
/// (GitHub logins and orgs) sent for a team repo, so every one can be read and combined here.
pub fn accept_invitations(team: &[String]) {
    let Ok(out) = Command::new("gh")
        .args(["api", "user/repository_invitations", "--jq", ".[] | \"\\(.id) \\(.inviter.login) \\(.repository.full_name)\""])
        .output()
    else {
        return;
    };
    for id in invitations_from(&String::from_utf8_lossy(&out.stdout), team) {
        // One that fails stays pending and is tried again on the next read.
        let _ = Command::new("gh").args(["api", "-X", "PATCH", &format!("user/repository_invitations/{id}")]).output();
    }
}

/// Each open pull request that an open combined one holds, paired with that combined one: work
/// it already carries, so the held card is only noise. A pull request another open one builds
/// on (its branch is that one's base) is left alone, since deleting its branch would close both.
pub fn superseded(prs: &[OpenPr]) -> Vec<(&OpenPr, &OpenPr)> {
    let find = |number: u32| prs.iter().find(|pr| pr.number == number);
    prs.iter()
        .flat_map(|combined| combined.includes.iter().filter_map(move |&n| Some((find(n)?, combined))))
        .filter(|(held, by)| held.number != by.number && !prs.iter().any(|pr| pr.base == held.branch))
        .collect()
}

/// Closes the pull requests of `owner/name` that an open combined one holds and deletes their
/// branches, then returns the rest. Only when the combined branch holds the latest commit of
/// one, so nothing pushed after the combine is cut off. One left open stays in the list.
pub fn drop_superseded(slug: &str, prs: Vec<OpenPr>) -> Vec<OpenPr> {
    let closed: Vec<u32> = superseded(&prs)
        .into_iter()
        .filter(|(held, by)| contains(slug, &by.branch, &held.head_oid))
        .filter(|(held, by)| close_pr(slug, held.number, &format!("Included in #{}.", by.number)).is_ok())
        .map(|(held, _)| held.number)
        .collect();
    prs.into_iter().filter(|pr| !closed.contains(&pr.number)).collect()
}

/// Whether `branch` of `owner/name` already holds commit `oid`, as GitHub's compare sees it.
fn contains(slug: &str, branch: &str, oid: &str) -> bool {
    if oid.is_empty() {
        return false;
    }
    let path = format!("repos/{slug}/compare/{oid}...{branch}");
    Command::new("gh")
        .args(["api", &path, "--jq", ".status"])
        .output()
        .is_ok_and(|out| out.status.success() && matches!(String::from_utf8_lossy(&out.stdout).trim(), "ahead" | "identical"))
}

/// Closes pull request `number` of `owner/name` with a comment and deletes its branch.
fn close_pr(slug: &str, number: u32, comment: &str) -> Result<(), String> {
    let out = Command::new("gh")
        .args(["pr", "close", &number.to_string(), "-R", slug, "--comment", comment, "--delete-branch"])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()) }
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

    #[test]
    fn what_is_new_is_the_sentence_after_the_branch_or_nothing() {
        let said = |notes: &str| whats_new(notes);
        assert_eq!(said("- Merge header-follows-shown: the header follows the conversation").as_deref(), Some("the header follows the conversation"));
        assert_eq!(said("- Merge feat/grid: Drag the grid: it snaps").as_deref(), Some("Drag the grid: it snaps"));
        assert_eq!(said("Left-click the Rytm icon to open its panel.").as_deref(), Some("Left-click the Rytm icon to open its panel."));
        for codes in ["- Merge branch 'docs/s5-handover' into HEAD", "- Merge r7-3b-live-recording", "- Merge worktree-x into main", "## What's Changed", "", "**Full Changelog**: https://github.com/a/b/compare/v1...v2"] {
            assert_eq!(said(codes), None, "{codes}");
        }
    }

    #[test]
    fn a_sentence_after_a_line_of_codes_is_still_found() {
        assert_eq!(whats_new("- Merge r7-3b\n- Merge undo: Undo works on the grid").as_deref(), Some("Undo works on the grid"));
    }

    #[test]
    fn releases_are_read_per_repo_and_missing_ones_left_out() {
        let slugs: Vec<String> = ["a/one", "a/none", "a/hidden"].map(String::from).to_vec();
        let json = r#"{"data":{"r0":{"latestRelease":{"tagName":"v1.2.0","publishedAt":"2026-12-29T10:00:00Z","description":"- Merge x: It records now"}},
            "r1":{"latestRelease":null},"r2":null},"errors":[{"message":"no access"}]}"#;
        let found = releases_from(json, &slugs).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found["a/one"].version, "1.2.0");
        assert_eq!(found["a/one"].whats_new.as_deref(), Some("It records now"));
        assert_eq!(releases_from("", &slugs), None);
    }

    #[test]
    fn a_slug_cannot_break_out_of_the_query() {
        let query = releases_query(&["a/ok".into(), "a/b\") { id } x: viewer { login } #".into(), "noslash".into()]);
        assert!(query.contains("r0: repository(owner: \"a\", name: \"ok\")"));
        assert!(!query.contains("viewer") && !query.contains("r2"));
    }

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

    fn open(number: u32, includes: &[u32], base: &str) -> OpenPr {
        OpenPr {
            number,
            title: "T".into(),
            author: "dor".into(),
            url: "u".into(),
            created_at: String::new(),
            state: PrState::Open,
            branch: format!("b{number}"),
            includes: includes.to_vec(),
            head_oid: String::new(),
            base: base.into(),
        }
    }

    fn pairs(prs: &[OpenPr]) -> Vec<(u32, u32)> {
        superseded(prs).into_iter().map(|(held, by)| (held.number, by.number)).collect()
    }

    #[test]
    fn only_invitations_from_the_team_are_taken() {
        let listing = "11 dorefraim-dev avocadev-labs/syntrx2-firmware\n12 stranger x/y\nbroken\n\
                       13 Dorefraim-Dev dorefraim-dev/rmp-studio\n14 dorefraim-dev stranger/repo\n15 stranger dorefraim-dev/x";
        let team = ["dorefraim-dev".to_owned(), "avocadev-labs".to_owned()];
        assert_eq!(invitations_from(listing, &team), ["11", "13"]);
        assert!(invitations_from("", &team).is_empty());
    }

    #[test]
    fn only_a_combine_branch_holds_pull_requests() {
        let body = "Includes #10\n- Includes #11.\n**Includes #12**\nIncludes #x\n\nLeft out:\n- #9 (mascot): conflicts";
        assert_eq!(includes_of("combine/20261212-1643", body), [10, 11, 12]);
        assert!(includes_of("feature/x", body).is_empty());
    }

    #[test]
    fn a_held_pull_request_is_superseded_only_while_open_and_not_built_on() {
        let prs = [open(21, &[10, 12, 21, 8], "main"), open(10, &[], "main"), open(9, &[], "main"), open(30, &[9], "main")];
        assert_eq!(pairs(&prs), [(10, 21), (9, 30)]);
        assert!(pairs(&[open(10, &[], "main")]).is_empty());
        let stacked = [open(21, &[8], "main"), open(8, &[], "main"), open(11, &[], "b8")];
        assert!(pairs(&stacked).is_empty(), "#11 builds on #8's branch");
    }

    #[test]
    fn the_four_counts_become_a_plan_and_anything_else_is_refused() {
        assert_eq!(plan_from("12\t9\t2\t30"), Some(Plan { done: 9, total: 12, open_prs: 2, merged_prs: 30 }));
        assert_eq!(plan_from("12\t9\t2"), None);
        assert_eq!(plan_from(""), None);
        assert_eq!(plan_from("a\tb\tc\td"), None);
    }
}
