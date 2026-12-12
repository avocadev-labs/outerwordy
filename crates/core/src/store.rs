//! The data repo on disk: `projects/<id>/project.json`, plus git sync through the `git` CLI.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::local_paths::{self, LocalPaths};
use crate::model::{Move, Note, Project};
use crate::{merge, repo};
use crate::{Error, Result};

#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct SyncReport {
    pub pulled: bool,
    pub committed: Option<String>,
    pub pushed: bool,
    /// The pull brought in someone else's changes, so what is on screen may be stale.
    pub changed: bool,
    pub warnings: Vec<String>,
}

impl Store {
    pub fn open(root: impl Into<PathBuf>) -> Store {
        Store { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Creates the folder layout and a git repo if missing. Safe to call repeatedly.
    pub fn init(&self) -> Result<()> {
        fs::create_dir_all(self.root.join("projects"))?;
        if !self.root.join(".git").exists() {
            self.git(&["init", "-q", "-b", "main"])?;
        }
        let readme = self.root.join("README.md");
        if !readme.exists() {
            fs::write(readme, "# outerwordy data\n\nOne folder per project: `projects/<id>/project.json`. Edited by the Outerwordy app and the `ow` CLI.\n")?;
        }
        Ok(())
    }

    fn file(&self, id: &str) -> PathBuf {
        self.root.join("projects").join(id).join("project.json")
    }

    pub fn load(&self, id: &str) -> Result<Option<Project>> {
        let path = self.file(id);
        if !path.exists() {
            return Ok(None);
        }
        self.read(&path, &mut local_paths::load(&self.root)).map(Some)
    }

    /// Reads one record and gives it this machine's folder. A record written before paths were
    /// per machine still carries one: it is kept for this machine when the folder exists here,
    /// and taken out of the shared record either way.
    fn read(&self, path: &Path, paths: &mut LocalPaths) -> Result<Project> {
        let mut p: Project = serde_json::from_str(&fs::read_to_string(path)?)?;
        if let Some(shared) = p.local_path.take() {
            if !paths.contains_key(&p.id) && repo::expand_home(&shared).is_dir() {
                paths.insert(p.id.clone(), shared);
                local_paths::save(&self.root, paths)?;
            }
            self.write_record(&p)?;
        }
        p.local_path = paths.get(&p.id).cloned();
        Ok(p)
    }

    /// Writes the shared record: everything about the project except where it is on this Mac.
    fn write_record(&self, p: &Project) -> Result<()> {
        let path = self.file(&p.id);
        fs::create_dir_all(path.parent().unwrap_or(&self.root))?;
        let mut text = serde_json::to_string_pretty(&Project { local_path: None, ..p.clone() })?;
        text.push('\n');
        fs::write(path, text)?;
        Ok(())
    }

    /// Records where a project's folder is on this machine (`None` forgets it). Nothing shared
    /// changes.
    pub fn set_local_path(&self, id: &str, path: Option<&str>) -> Result<()> {
        let mut paths = local_paths::load(&self.root);
        if paths.get(id).map(String::as_str) == path {
            return Ok(());
        }
        match path {
            Some(path) => paths.insert(id.to_owned(), path.to_owned()),
            None => paths.remove(id),
        };
        local_paths::save(&self.root, &paths)
    }

    /// Every project on disk, including archived ones, sorted by id. Unreadable files are skipped
    /// and reported so one bad paste never hides the rest.
    pub fn load_all(&self) -> Result<(Vec<Project>, Vec<String>)> {
        let dir = self.root.join("projects");
        let mut out = Vec::new();
        let mut warnings = Vec::new();
        if !dir.exists() {
            return Ok((out, warnings));
        }
        let mut paths = local_paths::load(&self.root);
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path().join("project.json");
            if !path.is_file() {
                continue;
            }
            match self.read(&path, &mut paths) {
                Ok(p) => out.push(p),
                Err(e) => warnings.push(format!("{}: {e}", path.display())),
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok((out, warnings))
    }

    /// Saves a project: the record for everyone, its folder for this machine only.
    pub fn save(&self, p: &Project) -> Result<()> {
        self.set_local_path(&p.id, p.local_path.as_deref())?;
        self.write_record(p)
    }

    fn project_dir(&self, id: &str) -> PathBuf {
        self.root.join("projects").join(id)
    }

    /// Reads every `*.<ext>` file in a folder as `(file stem, text)`. A missing folder is empty.
    fn read_dir_texts(dir: &Path, ext: &str) -> Vec<(String, String)> {
        let Ok(rd) = fs::read_dir(dir) else { return Vec::new() };
        rd.flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == ext))
            .filter_map(|p| Some((p.file_stem()?.to_string_lossy().into_owned(), fs::read_to_string(&p).ok()?)))
            .collect()
    }

    /// A project's moves in list order, dropped ones included. Unreadable files are skipped.
    pub fn load_moves(&self, project: &str) -> Vec<Move> {
        let mut moves: Vec<Move> = Self::read_dir_texts(&self.project_dir(project).join("moves"), "json")
            .into_iter()
            .filter_map(|(_, text)| serde_json::from_str(&text).ok())
            .collect();
        moves.sort_by(|a: &Move, b: &Move| a.order.total_cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
        moves
    }

    pub fn save_move(&self, project: &str, m: &Move) -> Result<()> {
        let dir = self.project_dir(project).join("moves");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(format!("{}.json", m.id)), serde_json::to_string_pretty(m)? + "\n")?;
        Ok(())
    }

    /// A project's notebook, newest first, dropped ones included.
    pub fn load_notes(&self, project: &str) -> Vec<Note> {
        let mut notes: Vec<Note> = Self::read_dir_texts(&self.project_dir(project).join("notes"), "md")
            .into_iter()
            .filter_map(|(id, text)| Note::parse(&id, &text).ok())
            .collect();
        notes.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
        notes
    }

    pub fn save_note(&self, project: &str, n: &Note) -> Result<()> {
        let dir = self.project_dir(project).join("notes");
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(format!("{}.md", n.id)), n.to_markdown())?;
        Ok(())
    }


    /// Runs git in the data repo and returns its output exactly as printed.
    fn git_raw(&self, args: &[&str]) -> Result<String> {
        let out = Command::new("git").arg("-C").arg(&self.root).args(args).output()?;
        if !out.status.success() {
            return Err(Error::Git(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim())));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn git(&self, args: &[&str]) -> Result<String> {
        self.git_raw(args).map(|s| s.trim().to_owned())
    }

    pub fn has_remote(&self) -> bool {
        self.git(&["remote"]).map(|r| !r.is_empty()).unwrap_or(false)
    }

    pub fn is_dirty(&self) -> bool {
        self.git(&["status", "--porcelain"]).map(|s| !s.is_empty()).unwrap_or(false)
    }

    fn rebasing(&self) -> bool {
        let git_dir = self.root.join(".git");
        git_dir.join("rebase-merge").exists() || git_dir.join("rebase-apply").exists()
    }

    /// One version of a conflicted file: stage 1 is the common base, 2 upstream, 3 this Mac's.
    fn staged(&self, stage: u8, path: &str) -> Option<String> {
        self.git_raw(&["show", &format!(":{stage}:{path}")]).ok()
    }

    /// Finishes a pull that stopped on conflicts, settling each file with `merge::resolve`.
    /// On any failure the rebase is aborted, which leaves the local commits exactly as they were.
    fn finish_rebase(&self) -> Result<()> {
        // Each replayed commit can stop once; the bound only guards against a loop that never ends.
        for _ in 0..200 {
            if !self.rebasing() {
                return Ok(());
            }
            let conflicted = self.git(&["diff", "--name-only", "--diff-filter=U"])?;
            for path in conflicted.lines().filter(|l| !l.is_empty()) {
                let merged = merge::resolve(self.staged(1, path).as_deref(), self.staged(2, path).as_deref(), self.staged(3, path).as_deref());
                match merged {
                    Some(text) => {
                        let file = self.root.join(path);
                        if let Some(dir) = file.parent() {
                            fs::create_dir_all(dir)?;
                        }
                        fs::write(file, text)?;
                        self.git(&["add", "--", path])?;
                    }
                    None => {
                        self.git(&["rm", "-q", "-f", "--", path])?;
                    }
                }
            }
            // A commit that became empty after merging is skipped instead of stopping the rebase.
            if self.git(&["-c", "core.editor=true", "rebase", "--continue"]).is_err() && self.rebasing() {
                self.git(&["rebase", "--skip"])?;
            }
        }
        Err(Error::Git("the pull did not finish".into()))
    }

    /// Commit whatever changed under `message`, pull (settling conflicts), push. Each step that
    /// fails becomes a warning rather than an error, so the local write always survives.
    pub fn sync(&self, message: &str) -> SyncReport {
        let mut r = SyncReport::default();
        let remote = self.has_remote();
        // Commit first: a pull then replays whole commits, which is what the conflict rules expect.
        if self.is_dirty() {
            let res = self.git(&["add", "-A"]).and_then(|_| self.git(&["commit", "-q", "-m", message]));
            match res {
                Ok(_) => r.committed = Some(message.to_owned()),
                Err(e) => r.warnings.push(e.to_string()),
            }
        }
        if remote {
            let upstream_before = self.git(&["rev-parse", "@{u}"]).ok();
            let pulled = self.git(&["pull", "--rebase", "-q"]).or_else(|e| if self.rebasing() { self.finish_rebase() } else { Err(e) }.map(|_| String::new()));
            match pulled {
                Ok(_) => {
                    r.pulled = true;
                    r.changed = self.git(&["rev-parse", "@{u}"]).ok() != upstream_before;
                }
                Err(e) => {
                    let _ = self.git(&["rebase", "--abort"]);
                    r.warnings.push(e.to_string());
                }
            }
        }
        if remote {
            match self.git(&["push", "-q"]) {
                Ok(_) => r.pushed = true,
                Err(e) => r.warnings.push(e.to_string()),
            }
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Domain;

    #[test]
    fn a_project_s_folder_stays_on_this_machine() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path());
        store.init().unwrap();
        let here = dir.path().to_string_lossy().into_owned();
        let mut p: Project = serde_json::from_value(serde_json::json!({"id":"demo","title":"Demo","domain":"software","owner":"alina"})).unwrap();
        p.local_path = Some(here.clone());
        store.save(&p).unwrap();
        assert!(!fs::read_to_string(store.file("demo")).unwrap().contains("localPath"), "the shared record carries no path");
        assert_eq!(store.load("demo").unwrap().unwrap().local_path, Some(here.clone()));

        // A record from before the change: its path is adopted when the folder exists here,
        // dropped when it is someone else's, and leaves the shared file either way.
        let old = |id: &str, path: &str| {
            fs::create_dir_all(store.project_dir(id)).unwrap();
            fs::write(store.file(id), serde_json::json!({"id":id,"title":id,"domain":"software","owner":"alina","localPath":path}).to_string()).unwrap();
        };
        old("mine", &here);
        old("theirs", "/Users/someone-else/code/theirs");
        let (all, _) = store.load_all().unwrap();
        let path_of = |id: &str| all.iter().find(|p| p.id == id).unwrap().local_path.clone();
        assert_eq!((path_of("mine"), path_of("theirs")), (Some(here), None));
        assert!(!fs::read_to_string(store.file("theirs")).unwrap().contains("localPath"));
        store.set_local_path("demo", None).unwrap();
        assert_eq!(store.load("demo").unwrap().unwrap().local_path, None);
    }

    #[test]
    fn roundtrip_and_sync_without_remote() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path());
        store.init().unwrap();
        let p: Project = serde_json::from_value(serde_json::json!({
            "id": "demo", "title": "Demo", "domain": "software", "owner": "alina", "extraField": 1
        })).unwrap();
        assert_eq!(p.domain, Domain::Software);
        store.save(&p).unwrap();
        let (all, warnings) = store.load_all().unwrap();
        assert_eq!(all.len(), 1);
        assert!(warnings.is_empty());
        assert_eq!(all[0].extra.get("extraField"), Some(&serde_json::json!(1)), "unknown fields survive");
        let report = store.sync("demo: created");
        assert_eq!(report.committed.as_deref(), Some("demo: created"));
        assert!(!report.pushed);
        assert!(!store.is_dirty());
    }

    fn sh(dir: &Path, args: &[&str]) {
        let ok = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap().status.success();
        assert!(ok, "git {args:?}");
    }

    /// Two clones of one bare repo, standing in for the two Macs.
    fn two_clones(tmp: &Path) -> (Store, Store) {
        let bare = tmp.join("remote.git");
        fs::create_dir_all(&bare).unwrap();
        sh(&bare, &["init", "-q", "--bare", "-b", "main"]);
        let clone = |name: &str| {
            let dir = tmp.join(name);
            sh(tmp, &["clone", "-q", &bare.to_string_lossy(), name]);
            sh(&dir, &["checkout", "-q", "-B", "main"]);
            Store::open(dir)
        };
        let a = clone("a");
        a.init().unwrap();
        a.sync("init");
        sh(a.root(), &["push", "-q", "-u", "origin", "main"]);
        let b = clone("b");
        sh(b.root(), &["pull", "-q", "origin", "main"]);
        sh(b.root(), &["branch", "-q", "--set-upstream-to=origin/main", "main"]);
        (a, b)
    }

    fn a_move(id: &str, state: &str, at: &str) -> Move {
        serde_json::from_value(serde_json::json!({
            "id": id, "text": "T", "state": state, "createdAt": "2026-11-21T09:00:00Z", "createdBy": "alina", "updatedAt": at
        }))
        .unwrap()
    }

    #[test]
    fn moves_notes_and_days_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path());
        store.init().unwrap();
        let mut second = a_move("b", "todo", "2026-11-21T09:00:00Z");
        second.order = 2.0;
        let mut first = a_move("a", "todo", "2026-11-21T09:00:00Z");
        first.order = 1.0;
        store.save_move("p", &second).unwrap();
        store.save_move("p", &first).unwrap();
        assert_eq!(store.load_moves("p").iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert!(store.load_moves("none").is_empty());
        let note = Note { id: "n1".into(), kind: Default::default(), title: "Idea".into(), url: None, body: "b".into(), by: "dor".into(), at: chrono::Utc::now(), dropped: false };
        store.save_note("p", &note).unwrap();
        assert_eq!(store.load_notes("p")[0].title, "Idea");
    }

    #[test]
    fn two_people_changing_different_moves_both_land() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = two_clones(tmp.path());
        a.save_move("p", &a_move("one", "done", "2026-11-21T10:00:00Z")).unwrap();
        b.save_move("p", &a_move("two", "doing", "2026-11-21T10:01:00Z")).unwrap();
        assert!(a.sync("a").warnings.is_empty());
        let report = b.sync("b");
        assert!(report.warnings.is_empty() && report.pushed, "{:?}", report.warnings);
        a.sync("pull");
        assert_eq!(a.load_moves("p").len(), 2);
    }

    #[test]
    fn the_same_move_changed_twice_keeps_the_newer_edit() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = two_clones(tmp.path());
        a.save_move("p", &a_move("m", "todo", "2026-11-21T09:00:00Z")).unwrap();
        a.sync("seed");
        b.sync("pull");
        a.save_move("p", &a_move("m", "doing", "2026-11-21T10:00:00Z")).unwrap();
        b.save_move("p", &a_move("m", "done", "2026-11-21T10:05:00Z")).unwrap();
        a.sync("a starts");
        let report = b.sync("b finishes");
        assert!(report.warnings.is_empty() && report.pushed, "{:?}", report.warnings);
        assert!(!b.rebasing());
        a.sync("pull");
        let state = |s: &Store| s.load_moves("p")[0].state;
        assert_eq!((state(&a), state(&b)), (crate::model::MoveState::Done, crate::model::MoveState::Done));
    }
}
