//! The Sessions rail's "PRs waiting for merge": open pull requests per app, and the Merge button.

use std::collections::HashMap;
use std::thread;

use ow_core::github::{self, OpenPr};
use ow_core::repo;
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

/// The open, non-draft pull requests of every app with a repo, by app id. One `gh` call per
/// repo, all at once, so twenty repos take about as long as one. Apps with none are left out.
#[tauri::command(async)]
pub fn prs_open(state: State<AppState>) -> CmdResult<HashMap<String, Vec<OpenPr>>> {
    let slugs = slugs(&state)?;
    Ok(thread::scope(|scope| {
        let asks: Vec<_> = slugs
            .iter()
            .map(|(id, slug)| (id, scope.spawn(move || github::open_prs(slug))))
            .collect();
        asks.into_iter()
            .filter_map(|(id, ask)| Some((id.clone(), ask.join().ok()??)))
            .filter(|(_, prs)| !prs.is_empty())
            .collect()
    }))
}

/// Merges pull request `number` of `project`'s repo. The window asks the person first.
#[tauri::command(async)]
pub fn pr_merge(state: State<AppState>, project: String, number: u32) -> CmdResult<()> {
    let slug = slugs(&state)?.remove(&project).ok_or_else(|| format!("{project} has no GitHub repo"))?;
    github::merge_pr(&slug, number)
}
