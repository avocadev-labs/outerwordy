//! The Apps screen's Status layout: for everyone's projects, the newest release and the next step.
//! What is stuck comes from the open pull requests, which `prs` reads.

use std::collections::HashMap;

use ow_core::cache::Cache;
use ow_core::github::{self, Release};
use ow_core::model::{Domain, MoveKind, MoveState};
use serde::Serialize;
use tauri::State;

use super::prs;
use super::{err, store, CmdResult};
use crate::AppState;

/// The last releases GitHub gave, shown again when it cannot be reached.
const RELEASES_KEY: &str = "releases";

/// The move a project's next step comes from, when it has one.
#[derive(Serialize)]
pub struct NextMove {
    id: String,
    kind: MoveKind,
    /// Who is on it, when someone is.
    by: Option<String>,
}

/// One project, whoever owns it. The window's field holds only the person's own.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStatus {
    id: String,
    title: String,
    owner: String,
    collaborators: Vec<String>,
    domain: Domain,
    /// `owner/name`, for the team's own repos only.
    repo: Option<String>,
    shelved: bool,
    waiting_on: Option<String>,
    next: Option<String>,
    next_move: Option<NextMove>,
    /// The first move still open: a problem found while trying goes just before it.
    first_open_move: Option<String>,
    tried_version: Option<String>,
    parked_prs: Vec<u32>,
    release: Option<Release>,
}

/// Asks GitHub for the newest release per repo and remembers them for `status_read`. Returns
/// whether GitHub answered; when it did not, the last known ones stay.
#[tauri::command(async)]
pub fn status_refresh(state: State<AppState>) -> CmdResult<bool> {
    let slugs: Vec<String> = prs::repos(&state)?.into_values().map(|(slug, _)| slug).collect();
    let Some(found) = github::latest_releases(&slugs) else { return Ok(false) };
    // Loaded just before saving: the GitHub refresh writes the same file.
    let mut cache = Cache::load();
    cache.put(RELEASES_KEY, &found);
    cache.save();
    Ok(true)
}

/// Every project that is not archived, with its last known release and its next step. Asks
/// nothing of GitHub, so the window calls it whenever something changed.
#[tauri::command(async)]
pub fn status_read(state: State<AppState>) -> CmdResult<Vec<ProjectStatus>> {
    let store = store(&state);
    let (projects, _) = store.load_all().map_err(err)?;
    let repos = prs::repos(&state)?;
    let mut releases: HashMap<String, Release> = Cache::load().get_stale(RELEASES_KEY).unwrap_or_default();
    Ok(projects
        .into_iter()
        .filter(|p| !p.archived)
        .map(|p| {
            let moves = store.load_moves(&p.id);
            let first_open = moves.iter().find(|m| m.open());
            let next = moves.iter().find(|m| m.open() && m.state == MoveState::Doing).or(first_open);
            let repo = repos.get(&p.id).map(|(slug, _)| slug.clone());
            ProjectStatus {
                next: next.map(|m| m.text.clone()).or(p.next),
                next_move: next.map(|m| NextMove { id: m.id.clone(), kind: m.kind, by: m.by.clone() }),
                first_open_move: first_open.map(|m| m.id.clone()),
                release: repo.as_ref().and_then(|slug| releases.remove(slug)),
                shelved: p.shelved_at.is_some(),
                repo,
                id: p.id,
                title: p.title,
                owner: p.owner,
                collaborators: p.collaborators,
                domain: p.domain,
                waiting_on: p.waiting_on,
                tried_version: p.tried_version,
                parked_prs: p.parked_prs,
            }
        })
        .collect())
}
