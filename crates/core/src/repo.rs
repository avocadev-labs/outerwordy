//! What a local git repo says about its project: branch, last commit, remote, README, and a
//! guess at the domain from the files it holds.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::model::{Domain, Plan};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoInfo {
    pub path: String,
    pub branch: Option<String>,
    pub last_commit_at: Option<DateTime<Utc>>,
    pub last_commit: Option<String>,
    /// `owner/name` from the origin remote, when it is on GitHub.
    pub slug: Option<String>,
    /// First paragraph of the README, for a suggested description.
    pub readme: Option<String>,
    pub has_claude_md: bool,
    pub has_plan: bool,
    /// Checkbox progress from `docs/PLAN.md` when it has any, the local planning fallback.
    pub plan_md: Option<Plan>,
    /// Commits on the current branch: a rough weight of how much has been built.
    pub commits: u32,
    pub dirty: bool,
    pub suggested_domain: Domain,
}

pub fn expand_home(p: &str) -> PathBuf {
    match (p.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(p),
    }
}

pub fn contract_home(p: &Path) -> String {
    match dirs::home_dir().and_then(|h| p.strip_prefix(h).ok().map(|r| r.to_path_buf())) {
        Some(rest) => format!("~/{}", rest.display()),
        None => p.display().to_string(),
    }
}

/// Work in a folder that is not safe yet: files not committed, commits not pushed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unsaved {
    pub changed: u32,
    pub ahead: u32,
    pub branch: Option<String>,
}

/// What in `dir` is not committed or not pushed; `None` when it is not a git repo.
pub fn unsaved(dir: &Path) -> Option<Unsaved> {
    git(dir, &["rev-parse", "--git-dir"])?;
    let changed = git(dir, &["status", "--porcelain"]).map_or(0, |s| s.lines().count() as u32);
    // No upstream (a branch never pushed) counts as nothing to push rather than guessing.
    let ahead = git(dir, &["rev-list", "--count", "@{u}..HEAD"]).and_then(|s| s.parse().ok()).unwrap_or(0);
    Some(Unsaved { changed, ahead, branch: git(dir, &["branch", "--show-current"]) })
}

/// Brings the repo holding `dir` up to its remote `main`, but only when it sits on `main` with
/// no tracked file changed, so work in progress there is never touched (a fast-forward refuses
/// to overwrite untracked files by itself). Never asks for credentials and gives up on a
/// stalled connection. Returns whether the pull ran and succeeded.
pub fn fast_forward_main(dir: &Path) -> bool {
    let on_main = git(dir, &["branch", "--show-current"]).as_deref() == Some("main");
    if !on_main || git(dir, &["status", "--porcelain", "--untracked-files=no"]).is_some() {
        return false;
    }
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "credential.interactive=never", "-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=10"])
        .args(["pull", "-q", "--ff-only", "origin", "main"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes -o ConnectTimeout=10")
        .output()
        .is_ok_and(|out| out.status.success())
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if s.is_empty() { None } else { Some(s) }
}

/// Turns `git@github.com:o/n.git` or `https://github.com/o/n` into `o/n`.
pub fn slug_from_remote(url: &str) -> Option<String> {
    let rest = url.strip_prefix("git@github.com:").or_else(|| url.split("github.com/").nth(1))?;
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let mut parts = rest.splitn(3, '/');
    Some(format!("{}/{}", parts.next()?, parts.next()?))
}

fn readme_summary(dir: &Path) -> Option<String> {
    let text = ["README.md", "readme.md", "README"].iter().find_map(|n| fs::read_to_string(dir.join(n)).ok())?;
    let para = text
        .split("\n\n")
        .map(str::trim)
        .find(|p| !p.is_empty() && !p.starts_with('#') && !p.starts_with("![") && !p.starts_with("[!") && !p.starts_with('<'))?;
    let one_line = para.lines().map(str::trim).collect::<Vec<_>>().join(" ");
    Some(one_line.chars().take(400).collect())
}

fn plan_md(dir: &Path) -> Option<Plan> {
    let text = fs::read_to_string(dir.join("docs/PLAN.md")).ok()?;
    let boxes = |mark: &str| text.lines().filter(|l| l.trim_start().starts_with(mark)).count() as u32;
    let done = boxes("- [x]") + boxes("- [X]");
    let total = done + boxes("- [ ]");
    (total > 0).then_some(Plan { done, total, open_prs: 0, merged_prs: 0 })
}

fn has_any(dir: &Path, names: &[&str]) -> bool {
    names.iter().any(|n| dir.join(n).exists())
}

fn count_ext(dir: &Path, exts: &[&str]) -> usize {
    fs::read_dir(dir)
        .map(|rd| rd.flatten().filter(|e| e.path().extension().is_some_and(|x| exts.contains(&x.to_string_lossy().as_ref()))).count())
        .unwrap_or(0)
}

fn guess_domain(dir: &Path) -> Domain {
    if count_ext(dir, &["kicad_pro", "kicad_sch", "kicad_pcb", "sch", "brd"]) > 0 || has_any(dir, &["hardware", "pcb", "kicad"]) {
        return Domain::Electronics;
    }
    if count_ext(dir, &["als", "alp", "amxd", "syx", "wav"]) > 0 || has_any(dir, &["Ableton", "samples"]) {
        return Domain::Music;
    }
    if has_any(dir, &["platformio.ini", "Makefile.deluge"]) || dir.to_string_lossy().contains("Firmware") {
        return Domain::Music;
    }
    if count_ext(dir, &["stl", "3mf", "step", "f3d", "scad"]) > 0 {
        return Domain::Hardware;
    }
    if has_any(dir, &["next.config.js", "next.config.ts", "astro.config.mjs", "app.yaml", "cloudbuild.yaml", "Dockerfile"]) {
        return Domain::Web;
    }
    if count_ext(dir, &["fig", "sketch", "afdesign", "psd"]) > 0 {
        return Domain::Design;
    }
    if has_any(dir, &["notes", "lab1", "exercises"]) || count_ext(dir, &["ipynb"]) > 0 {
        return Domain::Learning;
    }
    Domain::Software
}

/// Reads the repo at `path` (with `~` allowed). `None` when it is not a git repo.
pub fn inspect(path: &str) -> Option<RepoInfo> {
    let dir = expand_home(path);
    if !dir.join(".git").exists() {
        return None;
    }
    let last_commit_at = git(&dir, &["log", "-1", "--format=%cI"]).and_then(|s| DateTime::parse_from_rfc3339(&s).ok()).map(|d| d.with_timezone(&Utc));
    Some(RepoInfo {
        path: path.to_owned(),
        branch: git(&dir, &["rev-parse", "--abbrev-ref", "HEAD"]),
        last_commit_at,
        last_commit: git(&dir, &["log", "-1", "--format=%s"]),
        slug: git(&dir, &["remote", "get-url", "origin"]).and_then(|u| slug_from_remote(&u)),
        readme: readme_summary(&dir),
        has_claude_md: dir.join("CLAUDE.md").exists(),
        has_plan: dir.join("docs/PLAN.md").exists(),
        plan_md: plan_md(&dir),
        commits: git(&dir, &["rev-list", "--count", "HEAD"]).and_then(|s| s.parse().ok()).unwrap_or(0),
        dirty: git(&dir, &["status", "--porcelain"]).is_some(),
        suggested_domain: guess_domain(&dir),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(slug_from_remote("git@github.com:Alina-sul/outerwordy.git").as_deref(), Some("Alina-sul/outerwordy"));
        assert_eq!(slug_from_remote("https://github.com/Alina-sul/outerwordy").as_deref(), Some("Alina-sul/outerwordy"));
        assert_eq!(slug_from_remote("https://gitlab.com/x/y"), None);
    }

    #[test]
    fn inspects_a_fresh_repo() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        assert!(inspect(&p.display().to_string()).is_none());
        Command::new("git").args(["-C", &p.display().to_string(), "init", "-q"]).status().unwrap();
        fs::write(p.join("README.md"), "# Title\n\n![badge](x)\n\nThe first real paragraph\nspans two lines.\n\nMore.").unwrap();
        fs::write(p.join("board.kicad_pcb"), "").unwrap();
        let info = inspect(&p.display().to_string()).unwrap();
        assert_eq!(info.readme.as_deref(), Some("The first real paragraph spans two lines."));
        assert_eq!(info.suggested_domain, Domain::Electronics);
        assert!(info.last_commit_at.is_none());
    }

    #[test]
    fn counts_files_not_committed() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path();
        assert_eq!(unsaved(p), None);
        Command::new("git").args(["-C", &p.display().to_string(), "init", "-q"]).status().unwrap();
        fs::write(p.join("a.txt"), "a").unwrap();
        fs::write(p.join("b.txt"), "b").unwrap();
        let u = unsaved(p).unwrap();
        assert_eq!((u.changed, u.ahead), (2, 0));
    }

    fn run(dir: &Path, args: &[&str]) {
        let ok = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).output().unwrap().status.success();
        assert!(ok, "git {args:?}");
    }

    fn commit(dir: &Path, file: &str) {
        fs::write(dir.join(file), file).unwrap();
        run(dir, &["add", "."]);
        run(dir, &["commit", "-q", "-m", file]);
    }

    #[test]
    fn fast_forwards_only_a_clean_main() {
        let root = tempfile::tempdir().unwrap();
        let (origin, clone) = (root.path().join("origin"), root.path().join("clone"));
        fs::create_dir(&origin).unwrap();
        run(&origin, &["init", "-q", "-b", "main"]);
        commit(&origin, "one");
        run(root.path(), &["clone", "-q", origin.to_str().unwrap(), "clone"]);
        commit(&origin, "two");
        run(&clone, &["checkout", "-q", "-b", "work"]);
        assert!(!fast_forward_main(&clone), "a branch is left alone");
        run(&clone, &["checkout", "-q", "main"]);
        fs::write(clone.join("one"), "edited").unwrap();
        assert!(!fast_forward_main(&clone), "local edits are left alone");
        run(&clone, &["checkout", "-q", "--", "one"]);
        assert!(fast_forward_main(&clone) && clone.join("two").exists());
    }
}
