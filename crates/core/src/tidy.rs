//! Leftover worktrees and local branches of work that already landed, removed so an app's
//! folder holds only work in progress. Landed needs evidence, never just "nothing new on it":
//! the commit is the last one of a merged pull request (which covers squash merges), or the
//! branch was pushed, its branch on GitHub is gone, and the default branch holds it. A fresh
//! worktree has neither. Never touched: the main checkout, any app folder, a folder a Claude
//! session works in, a worktree used in the last two hours or holding another worktree, one
//! with changes, untracked files or ignored files other than build output, and the default
//! branch.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

/// How long a worktree must have been left alone (no commit, checkout or reset) before it goes.
const QUIET_FOR: Duration = Duration::from_secs(2 * 60 * 60);

/// Ignored files and folders a worktree may hold and still go: build output, rebuilt on demand.
/// Anything else ignored (`.env`, local data, settings) keeps it.
const DISPOSABLE: &[&str] =
    &["target", "node_modules", "build", "dist", ".build", "DerivedData", "__pycache__", ".venv", ".svelte-kit", ".DS_Store"];

/// Branch names never deleted, whatever the remote says its default is.
const PROTECTED: &[&str] = &["main", "master", "develop"];

/// A merged pull request's branch and the commit it ended on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedHead {
    pub branch: String,
    pub oid: String,
}

/// One entry of `git worktree list --porcelain`.
#[derive(Debug, PartialEq, Eq)]
struct Worktree {
    path: PathBuf,
    head: String,
    /// `None` when detached.
    branch: Option<String>,
}

/// Fetches `dir`'s origin, then removes the worktrees and local branches whose work landed.
/// `merged` is the repo's merged pull requests; `held` the folders never to remove from under:
/// every app folder and every folder a Claude session works in.
/// Returns what it removed, as "worktree <path>" or "branch <name>".
pub fn tidy(dir: &Path, merged: &[MergedHead], held: &[PathBuf]) -> Vec<String> {
    tidy_after(dir, merged, held, QUIET_FOR)
}

fn tidy_after(dir: &Path, merged: &[MergedHead], held: &[PathBuf], quiet_for: Duration) -> Vec<String> {
    let fetch = ["-c", "http.lowSpeedLimit=1000", "-c", "http.lowSpeedTime=20", "fetch", "-q", "--prune", "origin"];
    if git_ok(dir, &fetch).is_none() {
        return Vec::new();
    }
    let main = default_branch(dir);
    let gone = gone_branches(dir);
    let landed = |oid: &str, branch: Option<&str>| {
        let by_pr = merged.iter().any(|m| m.oid == oid && branch.is_none_or(|b| b == m.branch));
        let by_push = branch.is_some_and(|b| gone.iter().any(|g| g == b))
            && main.as_ref().is_some_and(|m| git_ok(dir, &["merge-base", "--is-ancestor", oid, &format!("origin/{m}")]).is_some());
        by_pr || by_push
    };
    let keep_branch = |b: &str| PROTECTED.contains(&b) || main.as_deref() == Some(b);
    let held: Vec<PathBuf> = held.iter().map(|folder| real(folder)).chain([real(dir)]).collect();
    let before = worktrees(dir);
    let mut removed = Vec::new();
    for wt in before.iter().skip(1) {
        let path = real(&wt.path);
        let holds = held.iter().any(|folder| folder.starts_with(&path))
            || before.iter().any(|other| other.path != wt.path && real(&other.path).starts_with(&path));
        if holds || recent(&wt.path, quiet_for) || !disposable_only(&wt.path) || !landed(&wt.head, wt.branch.as_deref()) {
            continue;
        }
        if git_ok(dir, &["worktree", "remove", &wt.path.to_string_lossy()]).is_none() {
            continue;
        }
        removed.push(format!("worktree {}", wt.path.display()));
        if let Some(branch) = wt.branch.as_deref().filter(|b| !keep_branch(b)) {
            if git_ok(dir, &["branch", "-D", branch]).is_some() {
                removed.push(format!("branch {branch}"));
            }
        }
    }
    let checked_out: Vec<String> = worktrees(dir).into_iter().filter_map(|wt| wt.branch).collect();
    let branches = git_out(dir, &["for-each-ref", "refs/heads", "--format=%(refname:short) %(objectname)"]).unwrap_or_default();
    for (branch, oid) in branches.lines().filter_map(|line| line.split_once(' ')) {
        if keep_branch(branch) || checked_out.iter().any(|b| b == branch) || !landed(oid, Some(branch)) {
            continue;
        }
        if git_ok(dir, &["branch", "-D", branch]).is_some() {
            removed.push(format!("branch {branch}"));
        }
    }
    removed
}

/// `path` resolved, since macOS names one folder both /var/… and /private/var/…. A path that no
/// longer exists is resolved through its nearest existing parent, so it still compares right.
fn real(path: &Path) -> PathBuf {
    path.ancestors()
        .find_map(|base| Some(base.canonicalize().ok()?.join(path.strip_prefix(base).ok()?)))
        .unwrap_or_else(|| path.to_path_buf())
}

/// The branch origin's HEAD names; `None` when it names none, which turns off the rule that
/// needs it rather than guessing.
fn default_branch(dir: &Path) -> Option<String> {
    git_out(dir, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).and_then(|r| r.strip_prefix("origin/").map(str::to_owned))
}

/// Local branches that were pushed and whose branch on origin has since been deleted.
fn gone_branches(dir: &Path) -> Vec<String> {
    let text = git_out(dir, &["for-each-ref", "refs/heads", "--format=%(refname:short) %(upstream:track)"]).unwrap_or_default();
    text.lines().filter_map(|line| line.strip_suffix(" [gone]")).map(str::to_owned).collect()
}

/// Whether the worktree at `path` had a commit, checkout or reset within `quiet_for`: its own
/// reflog, which reading it never touches.
fn recent(path: &Path, quiet_for: Duration) -> bool {
    let Some(admin) = git_out(path, &["rev-parse", "--absolute-git-dir"]) else { return true };
    let log = Path::new(&admin).join("logs").join("HEAD");
    let changed = std::fs::metadata(&log).or_else(|_| std::fs::metadata(&admin)).and_then(|m| m.modified());
    changed.map_or(true, |at| SystemTime::now().duration_since(at).unwrap_or_default() < quiet_for)
}

/// Whether the worktree at `path` holds nothing but committed files and build output: no
/// changes, no untracked files (asked for explicitly, whatever the person's git config hides),
/// and no ignored entry whose own name is outside `DISPOSABLE` (listed folder by folder, so a
/// build folder counts once).
fn disposable_only(path: &Path) -> bool {
    let changes = git_out(path, &["status", "--porcelain", "--untracked-files=all"]);
    let ignored = git_out(path, &["status", "--porcelain", "--ignored", "--untracked-files=normal"]);
    let (Some(changes), Some(ignored)) = (changes, ignored) else { return false };
    changes.is_empty()
        && ignored.lines().all(|line| {
            line.strip_prefix("!! ")
                .is_some_and(|entry| DISPOSABLE.contains(&entry.trim_end_matches('/').rsplit('/').next().unwrap_or_default()))
        })
}

fn worktrees(dir: &Path) -> Vec<Worktree> {
    parse_worktrees(&git_out(dir, &["worktree", "list", "--porcelain"]).unwrap_or_default())
}

/// Reads `git worktree list --porcelain`: blocks of lines, the main checkout first.
fn parse_worktrees(text: &str) -> Vec<Worktree> {
    text.split("\n\n")
        .filter_map(|block| {
            let field = |key: &str| block.lines().find_map(|l| l.strip_prefix(key));
            Some(Worktree {
                path: PathBuf::from(field("worktree ")?),
                head: field("HEAD ")?.to_owned(),
                branch: field("branch refs/heads/").map(str::to_owned),
            })
        })
        .collect()
}

/// Runs git in `dir` without ever asking for credentials; its trimmed output when it succeeds.
fn git_out(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes -o ConnectTimeout=10 -o ServerAliveInterval=15 -o ServerAliveCountMax=2")
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn git_ok(dir: &Path, args: &[&str]) -> Option<()> {
    git_out(dir, args).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn run(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    fn commit(dir: &Path, file: &str) -> String {
        fs::write(dir.join(file), file).unwrap();
        run(dir, &["add", "."]);
        run(dir, &["commit", "-q", "-m", file]);
        run(dir, &["rev-parse", "HEAD"])
    }

    /// A clone of a fresh origin, with a worktree per case beside it.
    fn setup(root: &Path) -> (PathBuf, PathBuf) {
        let (origin, clone) = (root.join("origin"), root.join("clone"));
        fs::create_dir(&origin).unwrap();
        run(&origin, &["init", "-q", "-b", "main"]);
        fs::write(origin.join(".gitignore"), ".env\ntarget/\n").unwrap();
        commit(&origin, "base");
        run(root, &["clone", "-q", origin.to_str().unwrap(), "clone"]);
        (origin, clone)
    }

    fn worktree(clone: &Path, root: &Path, name: &str) -> PathBuf {
        let path = root.join(name);
        run(clone, &["worktree", "add", "-q", "-b", name, path.to_str().unwrap()]);
        path
    }

    #[test]
    fn removes_only_landed_clean_idle_worktrees_and_branches() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        let (origin, clone) = setup(root);

        // Landed by push: merged on origin, its branch there deleted.
        let merged = worktree(&clone, root, "merged");
        commit(&merged, "m");
        run(&merged, &["push", "-q", "-u", "origin", "merged"]);
        run(&origin, &["merge", "-q", "--no-ff", "-m", "merge", "merged"]);
        run(&origin, &["branch", "-q", "-D", "merged"]);
        // Landed by a squash merge, which only the merged pull request list knows; build output
        // does not keep it.
        let squashed = worktree(&clone, root, "squashed");
        let squashed_oid = commit(&squashed, "s");
        fs::create_dir(squashed.join("target")).unwrap();
        fs::write(squashed.join("target").join("bin"), "x").unwrap();
        // Kept: fresh with no commits, not landed, untracked file, ignored .env, in use.
        let fresh = worktree(&clone, root, "fresh");
        let open = worktree(&clone, root, "open");
        commit(&open, "o");
        let dirty = worktree(&clone, root, "dirty");
        fs::write(dirty.join("note"), "x").unwrap();
        let secret = worktree(&clone, root, "secret");
        let secret_oid = commit(&secret, "c");
        fs::write(secret.join(".env"), "KEY=1").unwrap();
        let busy = worktree(&clone, root, "busy");
        let busy_oid = commit(&busy, "b");
        // A local branch with no worktree, merged by squash.
        run(&clone, &["branch", "loose", &squashed_oid]);

        let head = |branch: &str, oid: &String| MergedHead { branch: branch.into(), oid: oid.clone() };
        let heads = [head("squashed", &squashed_oid), head("loose", &squashed_oid), head("secret", &secret_oid), head("busy", &busy_oid)];
        let held = [busy.join("src")];
        // Every worktree was used just now; only the branch without one goes.
        assert_eq!(tidy(&clone, &heads, &held), ["branch loose"]);
        tidy_after(&clone, &heads, &held, Duration::ZERO);

        assert!(!merged.exists() && !squashed.exists());
        assert!([&fresh, &open, &dirty, &secret, &busy].iter().all(|wt| wt.exists()));
        let branches = run(&clone, &["branch", "--format=%(refname:short)"]);
        let left: Vec<&str> = branches.lines().collect();
        assert_eq!(left, ["busy", "dirty", "fresh", "main", "open", "secret"]);
    }

    #[test]
    fn reads_worktree_listings() {
        let text = "worktree /a\nHEAD 1\nbranch refs/heads/main\n\nworktree /a/w\nHEAD 2\ndetached\n";
        assert_eq!(
            parse_worktrees(text),
            [
                Worktree { path: "/a".into(), head: "1".into(), branch: Some("main".into()) },
                Worktree { path: "/a/w".into(), head: "2".into(), branch: None },
            ]
        );
    }
}
