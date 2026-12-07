//! The Coach's scan, for the window: what on this Mac is worth setting up in Claude.

use ow_core::coach::{self, App, Finding};
use ow_core::terms::{self, TermKind};
use ow_core::repo;
use tauri::State;

use super::{config, err, my_names, store, CmdResult};
use crate::AppState;

/// Claude Code's own prompt history and the person's global rules, under `~/.claude`.
const HISTORY: &str = "history.jsonl";
const GLOBAL_RULES: &str = "CLAUDE.md";

/// Looks at the person's projects and prompt history and returns what the Coach would suggest.
/// Reads only; a suggestion is carried out by a Claude session the person starts with a button.
#[tauri::command(async)]
pub fn coach_scan(state: State<AppState>) -> CmdResult<Vec<Finding>> {
    let names = my_names(&config(&state));
    let (projects, _) = store(&state).load_all().map_err(err)?;
    let apps: Vec<App> = projects
        .into_iter()
        .filter(|p| !p.archived && p.involves_any(&names))
        .filter_map(|p| p.local_path.as_deref().map(|dir| App { id: p.id.clone(), dir: repo::expand_home(dir) }))
        .collect();
    let claude = dirs::home_dir().ok_or("no home folder")?.join(".claude");
    let mut found = coach::supervisors(open_sessions().iter().map(|t| (t.project.as_str(), t.goal.as_deref())));
    found.extend(coach::scan(&coach::text_of(&claude.join(HISTORY)), &coach::text_of(&claude.join(GLOBAL_RULES)), &apps));
    Ok(found)
}

/// The Claude sessions open in this window's terminals right now.
fn open_sessions() -> Vec<terms::Term> {
    terms::load(&terms::registry_path()).into_iter().filter(|t| t.kind == TermKind::Claude && ow_pty::alive(&terms::sock_path(&t.id))).collect()
}
