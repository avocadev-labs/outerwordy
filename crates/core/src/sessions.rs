//! Reads what Claude Code leaves on this machine: transcripts under `~/.claude/projects/` and
//! the `claude` processes currently running. Nothing here drives Claude; it only looks.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::SystemTime;
use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub cwd: String,
    pub title: Option<String>,
    pub last_at: DateTime<Utc>,
    pub running: bool,
}

#[derive(Debug, Clone)]
pub struct RunningClaude {
    pub pid: u32,
    pub cwd: Option<String>,
    pub resume_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SessionScanner {
    projects_dir: PathBuf,
}

/// Claude Code names a project folder after its path with every `/` and `.` turned into `-`.
pub fn encode_path(path: &str) -> String {
    path.chars().map(|c| if c == '/' || c == '.' { '-' } else { c }).collect()
}

fn expand_home(p: &str) -> String {
    match (p.strip_prefix("~/"), dirs::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest).to_string_lossy().into_owned(),
        _ => p.to_owned(),
    }
}

impl Default for SessionScanner {
    fn default() -> Self {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        SessionScanner { projects_dir: home.join(".claude").join("projects") }
    }
}

impl SessionScanner {
    pub fn new(projects_dir: impl Into<PathBuf>) -> Self {
        SessionScanner { projects_dir: projects_dir.into() }
    }

    /// Sessions whose working directory is `local_path` or a folder inside it (worktrees
    /// included), newest first. Background-job folders are skipped.
    pub fn sessions_for(&self, local_path: &str, running: &[RunningClaude]) -> Vec<Session> {
        let local = expand_home(local_path);
        let key = encode_path(&local);
        let mut out = Vec::new();
        let Ok(dirs) = fs::read_dir(&self.projects_dir) else { return out };
        for d in dirs.flatten() {
            let name = d.file_name().to_string_lossy().into_owned();
            if !(name == key || name.starts_with(&format!("{key}-"))) || name.contains("-claude-jobs-") {
                continue;
            }
            let Ok(files) = fs::read_dir(d.path()) else { continue };
            for f in files.flatten() {
                let path = f.path();
                if path.extension().is_none_or(|e| e != "jsonl") {
                    continue;
                }
                if let Some(s) = read_session(&path, running) {
                    out.push(s);
                }
            }
        }
        out.sort_by(|a, b| b.last_at.cmp(&a.last_at));
        out
    }

    /// Most recent session activity for a path, if any.
    pub fn last_activity(&self, local_path: &str) -> Option<DateTime<Utc>> {
        self.sessions_for(local_path, &[]).first().map(|s| s.last_at)
    }

    /// Where Claude Code keeps conversation `session_id`, in whichever project folder it lives.
    /// For a session whose hooks never reported its transcript (resumed and not yet run).
    pub fn transcript_of(&self, session_id: &str) -> Option<PathBuf> {
        let name = format!("{session_id}.jsonl");
        fs::read_dir(&self.projects_dir).ok()?.flatten().map(|dir| dir.path().join(&name)).find(|path| path.is_file())
    }

    /// What conversation `session_id` is called: the name given with `/rename`, else the title
    /// Claude gave it. Read again only when the transcript changed, since the window asks often.
    pub fn title_of(&self, session_id: &str) -> Option<String> {
        static TITLES: Mutex<Option<TitleCache>> = Mutex::new(None);
        let path = self.transcript_of(session_id)?;
        let changed = fs::metadata(&path).ok()?.modified().ok()?;
        let mut cache = TITLES.lock().unwrap_or_else(|e| e.into_inner());
        let titles = cache.get_or_insert_with(HashMap::new);
        if let Some((_, title)) = titles.get(&path).filter(|(at, _)| *at == changed) {
            return title.clone();
        }
        let title = fs::read_to_string(&path).ok().and_then(|text| {
            let (mut renamed, mut titled) = (None, None);
            for line in text.lines() {
                renamed = renamed_to(line).or(renamed);
                titled = titled_as(line).or(titled);
            }
            renamed.or(titled)
        });
        titles.insert(path, (changed, title.clone()));
        title
    }
}

/// Reads only the lines we need: the id and cwd from the first message line, the AI title and
/// last prompt wherever they appear. Transcripts can be megabytes; this is a few string scans.
fn read_session(path: &Path, running: &[RunningClaude]) -> Option<Session> {
    let meta = fs::metadata(path).ok()?;
    if meta.len() > 64 * 1024 * 1024 {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    let id = path.file_stem()?.to_string_lossy().into_owned();
    let mut cwd = None;
    let mut title = None;
    let mut renamed = None;
    let mut last_prompt = None;
    let mut first_user = None;
    for line in text.lines() {
        if line.len() > 200_000 {
            continue;
        }
        if cwd.is_none() && line.contains("\"cwd\"") {
            cwd = field(line, "cwd");
        }
        if let Some(name) = renamed_to(line) {
            renamed = Some(name);
        } else if let Some(name) = titled_as(line) {
            title = Some(name);
        } else if line.contains("\"type\":\"last-prompt\"") {
            last_prompt = field(line, "lastPrompt");
        } else if first_user.is_none() && line.starts_with("{\"parentUuid\":null") && line.contains("\"type\":\"user\"") {
            first_user = field(line, "content").map(|s| s.chars().take(120).collect());
        }
    }
    let cwd = cwd?;
    let last_at: DateTime<Utc> = meta.modified().ok()?.into();
    let is_running = running.iter().any(|r| r.resume_id.as_deref() == Some(id.as_str()))
        || running.iter().any(|r| r.cwd.as_deref() == Some(cwd.as_str()) && Utc::now().signed_duration_since(last_at).num_minutes() < 30);
    Some(Session { id, cwd, title: renamed.or(title).or(last_prompt).or(first_user), last_at, running: is_running })
}

/// Each transcript's name, with the modified time it was read at.
type TitleCache = HashMap<PathBuf, (SystemTime, Option<String>)>;

/// The name a `/rename` line gives the conversation.
fn renamed_to(line: &str) -> Option<String> {
    line.contains("\"type\":\"custom-title\"").then(|| field(line, "customTitle")).flatten()
}

/// The title Claude gave the conversation on its own.
fn titled_as(line: &str) -> Option<String> {
    line.contains("\"type\":\"ai-title\"").then(|| field(line, "aiTitle")).flatten()
}

/// Pulls a top-level-ish string field out of a JSON line without parsing the whole thing.
fn field(line: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":\"");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push(' '),
                't' => out.push(' '),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        out.push(ch);
                    }
                }
                other => out.push(other),
            },
            c => out.push(c),
        }
    }
    None
}

/// Interactive `claude` processes with their working directories. Daemons and pty hosts are
/// skipped. Uses `ps` and `lsof`, so it is macOS/Linux only and best effort.
pub fn running_claudes() -> Vec<RunningClaude> {
    let Ok(out) = Command::new("ps").args(["-eo", "pid=,args="]).output() else { return vec![] };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut found = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some((pid, args)) = line.split_once(' ') else { continue };
        let Ok(pid) = pid.trim().parse::<u32>() else { continue };
        let first = args.split_whitespace().next().unwrap_or("");
        let is_claude = first == "claude" || first.ends_with("/claude");
        if !is_claude || args.contains(" daemon ") || args.contains("bg-pty") || args.contains("--bg-spare") {
            continue;
        }
        let resume_id = args
            .split_whitespace()
            .skip_while(|a| *a != "--resume" && *a != "-r")
            .nth(1)
            .map(str::to_owned);
        found.push(RunningClaude { pid, cwd: cwd_of(pid), resume_id });
    }
    found
}

fn cwd_of(pid: u32) -> Option<String> {
    let out = Command::new("lsof").args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"]).output().ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix('n').map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_like_claude_code() {
        assert_eq!(
            encode_path("/Users/a/.claude/jobs"),
            "-Users-a--claude-jobs"
        );
    }

    #[test]
    fn extracts_fields_cheaply() {
        let line = r#"{"type":"ai-title","aiTitle":"Fix the \"thing\" — now","sessionId":"x"}"#;
        assert_eq!(field(line, "aiTitle").as_deref(), Some("Fix the \"thing\" — now"));
        assert_eq!(field(line, "missing"), None);
    }

    #[test]
    fn finds_sessions_in_matching_and_worktree_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let key = encode_path("/Users/a/proj");
        for (sub, id) in [(key.clone(), "s1"), (format!("{key}--claude-worktrees-x"), "s2"), (format!("{key}ect"), "s3")] {
            let d = dir.path().join(sub);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join(format!("{id}.jsonl")), "{\"parentUuid\":null,\"type\":\"user\",\"cwd\":\"/Users/a/proj\",\"message\":{\"content\":\"hello\"}}\n{\"type\":\"ai-title\",\"aiTitle\":\"Hello\"}\n").unwrap();
        }
        let s = SessionScanner::new(dir.path()).sessions_for("/Users/a/proj", &[]);
        let mut ids: Vec<_> = s.iter().map(|s| s.id.as_str()).collect();
        ids.sort();
        assert_eq!(ids, ["s1", "s2"], "sibling `project` folder is not ours");
        assert_eq!(s[0].title.as_deref(), Some("Hello"));
    }

    #[test]
    fn a_rename_wins_over_claudes_title() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join(encode_path("/Users/a/proj"));
        fs::create_dir_all(&d).unwrap();
        let path = d.join("s1.jsonl");
        fs::write(&path, "{\"type\":\"ai-title\",\"aiTitle\":\"Claude's name\"}\n").unwrap();
        let scanner = SessionScanner::new(dir.path());
        assert_eq!(scanner.title_of("s1").as_deref(), Some("Claude's name"));
        let renamed = "{\"type\":\"ai-title\",\"aiTitle\":\"Claude's name\"}\n{\"type\":\"custom-title\",\"customTitle\":\"abelton flow\"}\n";
        fs::write(&path, renamed).unwrap();
        // The cache keys on the file's modified time, which may not tick within one test.
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        fs::File::options().write(true).open(&path).unwrap().set_modified(later).unwrap();
        assert_eq!(scanner.title_of("s1").as_deref(), Some("abelton flow"));
        assert_eq!(scanner.title_of("missing"), None);
    }
}
