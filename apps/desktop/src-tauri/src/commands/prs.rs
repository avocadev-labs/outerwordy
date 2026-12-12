//! The Sessions rail's "PRs waiting for merge": open pull requests per app, and the Merge button.

use std::collections::HashMap;
use std::thread;

use ow_core::github::{self, OpenPr};
use ow_core::repo;
use serde::Serialize;
use tauri::State;

use super::{err, slug_of, store, CmdResult};
use crate::AppState;

/// Each app's GitHub repo, by app id; apps without one are left out.
fn slugs(state: &State<AppState>) -> CmdResult<HashMap<String, String>> {
    let (projects, _) = store(state).load_all().map_err(err)?;
    Ok(projects
        .iter()
        .filter(|p| !p.archived)
        .filter_map(|p| {
            let info = p.local_path.as_deref().and_then(repo::inspect);
            Some((p.id.clone(), slug_of(p, info.as_ref())?))
        })
        .collect())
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
    failed: Vec<PrReadFailure>,
}

/// The open pull requests of every app with a repo, by app id, drafts too. One `gh` call per
/// repo, all at once, so twenty repos take about as long as one. Apps with none are left out;
/// a repo `gh` could not read is reported instead of dropped.
#[tauri::command(async)]
pub fn prs_open(state: State<AppState>) -> CmdResult<OpenPrs> {
    let slugs = slugs(&state)?;
    Ok(thread::scope(|scope| {
        let asks: Vec<_> = slugs
            .iter()
            .map(|(id, slug)| (id, slug, scope.spawn(move || github::open_prs(slug))))
            .collect();
        let mut out = OpenPrs { by_project: HashMap::new(), failed: Vec::new() };
        for (id, slug, ask) in asks {
            match ask.join().unwrap_or_else(|_| Err("the read stopped".into())) {
                Ok(prs) if !prs.is_empty() => {
                    out.by_project.insert(id.clone(), prs);
                }
                Ok(_) => {}
                Err(why) => out.failed.push(PrReadFailure { project: id.clone(), repo: slug.clone(), why }),
            }
        }
        out
    }))
}

/// Merges pull request `number` of `project`'s repo, marking a draft ready first. The window
/// asks the person first.
#[tauri::command(async)]
pub fn pr_merge(state: State<AppState>, project: String, number: u32, draft: bool) -> CmdResult<()> {
    let slug = slugs(&state)?.remove(&project).ok_or_else(|| format!("{project} has no GitHub repo"))?;
    github::merge_pr(&slug, number, draft)
}
