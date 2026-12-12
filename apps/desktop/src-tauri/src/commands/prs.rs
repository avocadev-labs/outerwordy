//! The Sessions rail's "PRs waiting for merge": open pull requests per app, and the Merge button.

use std::collections::HashMap;
use std::thread;

use ow_core::github::{self, OpenPr};
use ow_core::model::{Domain, Project};
use ow_core::repo;
use serde::Serialize;
use tauri::State;

use super::{err, slug_of, store, CmdResult};
use crate::AppState;

/// What a PR card shows of its app. The window's field holds only the person's own apps, and
/// this section shows everyone's, so the card's name and colour come with the read.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PrApp {
    title: String,
    domain: Domain,
}

/// Each app's GitHub repo and how its card looks, by app id. Left out: apps without a repo,
/// and repos that are not the team's (an upstream project an app tracks, such as a fork's
/// source), whose pull requests are strangers' and must never meet Merge all.
fn repos(state: &State<AppState>) -> CmdResult<HashMap<String, (String, PrApp)>> {
    let (projects, _) = store(state).load_all().map_err(err)?;
    let linked: Vec<(Project, String)> = projects
        .into_iter()
        .filter(|p| !p.archived)
        .filter_map(|p| {
            let info = p.local_path.as_deref().and_then(repo::inspect);
            let slug = slug_of(&p, info.as_ref())?.to_lowercase();
            Some((p, slug))
        })
        .collect();
    // The team's org owns many of the apps' repos; an upstream an app tracks owns one. Read
    // from the apps themselves, so no GitHub call decides it and none can fail to.
    let mut repos_of: HashMap<&str, usize> = HashMap::new();
    for (_, slug) in &linked {
        *repos_of.entry(slug.split('/').next().unwrap_or_default()).or_default() += 1;
    }
    let mut found: Vec<(String, String, PrApp)> = linked
        .iter()
        .filter(|(p, slug)| {
            let owner = slug.split('/').next().unwrap_or_default();
            let person = |login: &String| login.eq_ignore_ascii_case(owner);
            person(&p.owner) || p.collaborators.iter().any(person) || repos_of.get(owner).copied().unwrap_or(0) > 1
        })
        .map(|(p, slug)| (p.id.clone(), slug.clone(), PrApp { title: p.title.clone(), domain: p.domain }))
        .collect();
    // Two apps can share a repo; its pull requests show once, under the app named like it.
    let named_like = |id: &str, slug: &str| !slug.ends_with(&format!("/{}", id.to_lowercase()));
    found.sort_by(|a, b| (&a.1, named_like(&a.0, &a.1), &a.0).cmp(&(&b.1, named_like(&b.0, &b.1), &b.0)));
    found.dedup_by(|later, first| later.1 == first.1);
    Ok(found.into_iter().map(|(id, slug, app)| (id, (slug, app))).collect())
}

/// A repo whose pull requests could not be read, and why, so the rail can say so.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrReadFailure {
    project: String,
    repo: String,
    why: String,
}

/// Every app's open pull requests and the repos that could not be read.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenPrs {
    by_project: HashMap<String, Vec<OpenPr>>,
    /// The name and colour of each app listed in `by_project` or `failed`.
    apps: HashMap<String, PrApp>,
    failed: Vec<PrReadFailure>,
}

/// The open pull requests of every app with a repo, by app id, drafts too. One `gh` call per
/// repo, all at once, so twenty repos take about as long as one. Apps with none are left out;
/// a repo `gh` could not read is reported instead of dropped. Pull requests an open Combine &
/// resolve pull request holds are closed here rather than listed, which also tidies combines
/// made before their session closed them itself.
#[tauri::command(async)]
pub fn prs_open(state: State<AppState>) -> CmdResult<OpenPrs> {
    let repos = repos(&state)?;
    Ok(thread::scope(|scope| {
        let asks: Vec<_> = repos
            .iter()
            .map(|(id, (slug, app))| (id, slug, app, scope.spawn(move || github::open_prs(slug).map(|prs| github::drop_superseded(slug, prs)))))
            .collect();
        let mut out = OpenPrs { by_project: HashMap::new(), apps: HashMap::new(), failed: Vec::new() };
        for (id, slug, app, ask) in asks {
            match ask.join().unwrap_or_else(|_| Err("the read stopped".into())) {
                Ok(prs) if prs.is_empty() => continue,
                Ok(prs) => {
                    out.by_project.insert(id.clone(), prs);
                }
                Err(why) => out.failed.push(PrReadFailure { project: id.clone(), repo: slug.clone(), why }),
            }
            out.apps.insert(id.clone(), app.clone());
        }
        out
    }))
}

/// Merges pull request `number` of `project`'s repo, marking a draft ready first. The window
/// asks the person first.
#[tauri::command(async)]
pub fn pr_merge(state: State<AppState>, project: String, number: u32, draft: bool) -> CmdResult<()> {
    let (slug, _) = repos(&state)?.remove(&project).ok_or_else(|| format!("{project} has no GitHub repo"))?;
    github::merge_pr(&slug, number, draft)
}
