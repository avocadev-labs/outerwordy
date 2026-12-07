//! Ties the shared projects to this machine. A project's folder is different on every Mac, so
//! the record carries the GitHub repo and each machine finds its own clone: a project without a
//! folder here takes the found repo with the same remote (or the same name), and a project with
//! a folder tells the shared record which repo it is, so the next machine can do the same.

use ow_core::discover::{self, Candidate};
use ow_core::{repo, write, Config, Envelope, Project, Store, SCHEMA};

/// Links what can be linked and returns the found repos that are still nobody's project, plus
/// whether a shared record changed and needs syncing. Failures leave a project unlinked; the
/// next load tries again.
pub fn link_folders(store: &Store, cfg: &Config, login: &str, names: &[String], projects: &mut [Project]) -> (Vec<Candidate>, bool) {
    let known: Vec<String> = projects.iter().filter_map(|p| p.local_path.clone()).collect();
    let mut candidates = discover::scan(&cfg.roots_to_scan(),&known, &cfg.excluded_paths);
    let mut shared_changed = false;
    for p in projects.iter_mut().filter(|p| !p.archived && p.involves_any(names)) {
        match p.local_path.as_deref() {
            None => {
                let Some(path) = discover::folder_for(p, &candidates).map(|c| c.path.clone()) else { continue };
                if store.set_local_path(&p.id, Some(&path)).is_ok() {
                    candidates.retain(|c| c.path != path);
                    p.local_path = Some(path);
                }
            }
            Some(folder) if p.repo.is_none() => {
                let Some(slug) = repo::inspect(folder).and_then(|info| info.slug) else { continue };
                if name_repo(store, login, &p.id, &slug) {
                    p.repo = Some(slug);
                    shared_changed = true;
                }
            }
            Some(_) => {}
        }
    }
    (candidates, shared_changed)
}

/// Writes a project's repo into its record, through the same path as every other change.
fn name_repo(store: &Store, login: &str, id: &str, slug: &str) -> bool {
    let text = serde_json::json!({ "schema": SCHEMA, "op": "upsert", "project": { "id": id, "repo": slug } }).to_string();
    Envelope::parse(&text).and_then(|env| write::plan_write(store, &env, login, "link")).and_then(|outcome| write::commit(store, &outcome)).is_ok()
}
