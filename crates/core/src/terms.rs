//! The terminals this Mac has open, remembered across app restarts. Local only: a session is a
//! process on this machine, so the list never goes into the shared data repo.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TermKind {
    Claude,
    Shell,
    /// One of Claude's own background agents, opened here with `claude attach`. Its id is the
    /// agent's short id, and ending the terminal only lets go of it: the agent runs on.
    Agent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Term {
    /// Also the Claude session id for a Claude terminal, so reopening is `claude --resume <id>`.
    pub id: String,
    pub project: String,
    pub kind: TermKind,
    pub cwd: String,
    pub created_at: DateTime<Utc>,
    /// The move this session was started for, when it was started from one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub move_id: Option<String>,
    /// One line saying what the session is for, taken from its first message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// The background agent a Claude session runs as (Claude's short id); its terminal only
    /// attaches to it, so closing the window or the pane never stops the work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
}

/// The registry file, next to the config.
pub fn registry_path() -> PathBuf {
    Config::path().with_file_name("terms.json")
}

/// Where the hosts' sockets live. Short on purpose: a unix socket path has a small length limit.
pub fn sock_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp")).join(".outerwordy").join("term")
}

pub fn sock_path(id: &str) -> PathBuf {
    sock_dir().join(format!("{id}.sock"))
}

pub fn load(path: &Path) -> Vec<Term> {
    fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save(path: &Path, terms: &[Term]) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, serde_json::to_string_pretty(terms)? + "\n")?;
    Ok(())
}

pub fn add(path: &Path, term: Term) -> Result<()> {
    let mut terms = load(path);
    terms.retain(|t| t.id != term.id);
    terms.push(term);
    save(path, &terms)
}

/// Where a session that belongs to no app runs. Not the home folder: Claude never remembers
/// trusting that one, so every such session opened on its "trust this folder?" question, and
/// `claude --bg` refused to start there.
pub fn workspace_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp")).join(".outerwordy").join("workspace")
}

pub fn remove(path: &Path, id: &str) -> Result<()> {
    let mut terms = load(path);
    terms.retain(|t| t.id != id);
    save(path, &terms)
}

/// The program a terminal runs. A Claude terminal reports to `ow hook` and is given its notes
/// folder with the standing instruction to use it; `resume` reopens a conversation that already
/// exists, `prompt` hands a new one its first message and `dirs` are more folders it may work in
/// without asking (a session that writes in several apps).
pub fn argv(term: &Term, ow: &Path, shell: &str, resume: bool, prompt: Option<&str>, dirs: &[PathBuf]) -> Vec<String> {
    match term.kind {
        TermKind::Shell => vec![shell.to_owned(), "-l".to_owned()],
        TermKind::Agent => vec!["claude".to_owned(), "attach".to_owned(), term.id.clone()],
        TermKind::Claude => match &term.agent {
            Some(agent) => vec!["claude".to_owned(), "attach".to_owned(), agent.clone()],
            None => {
                let mut argv = vec!["claude".to_owned(), if resume { "--resume" } else { "--session-id" }.to_owned(), term.id.clone()];
                argv.extend(claude_flags(term, ow, prompt, dirs));
                argv
            }
        },
    }
}

/// What every Claude session started here carries: its notes folder and the other folders it
/// may write in, the hooks and status line that report to this app, the notes instruction and
/// the first message.
fn claude_flags(term: &Term, ow: &Path, prompt: Option<&str>, dirs: &[PathBuf]) -> Vec<String> {
    let notes = crate::notes::root();
    // `--add-dir` takes several folders, so an option has to follow it, never the prompt.
    let mut argv = vec!["--add-dir".to_owned(), crate::notes::dir(&notes, &term.id).to_string_lossy().into_owned()];
    argv.extend(dirs.iter().map(|d| d.to_string_lossy().into_owned()));
    argv.extend(["--settings".to_owned(), crate::session_state::hook_settings(ow, &term.id)]);
    argv.extend(["--append-system-prompt".to_owned(), crate::notes::instruction(&crate::notes::path(&notes, &term.id), ow)]);
    argv.extend(prompt.filter(|p| !p.trim().is_empty()).map(str::to_owned));
    argv
}

/// The command that starts a Claude session as a background agent (`claude --bg`); `resume`
/// names a conversation to continue. Claude picks the agent's id and prints it.
pub fn background_argv(term: &Term, ow: &Path, resume: Option<&str>, prompt: Option<&str>, dirs: &[PathBuf]) -> Vec<String> {
    let mut argv = vec!["claude".to_owned(), "--bg".to_owned()];
    argv.extend(resume.into_iter().flat_map(|id| ["--resume".to_owned(), id.to_owned()]));
    argv.extend(claude_flags(term, ow, prompt, dirs));
    argv
}

/// The agent id in what `claude --bg` prints: `backgrounded · 5580b9f4 (idle — …)`.
pub fn backgrounded_id(output: &str) -> Option<String> {
    let rest = &output[output.find("backgrounded · ")? + "backgrounded · ".len()..];
    let id: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
    (!id.is_empty()).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(id: &str, kind: TermKind) -> Term {
        Term { id: id.into(), project: "p".into(), kind, cwd: "/tmp".into(), created_at: Utc::now(), move_id: None, goal: None, agent: None }
    }

    #[test]
    fn the_registry_adds_replaces_and_removes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/terms.json");
        assert!(load(&path).is_empty());
        add(&path, term("a", TermKind::Claude)).unwrap();
        add(&path, term("b", TermKind::Shell)).unwrap();
        add(&path, term("a", TermKind::Claude)).unwrap();
        assert_eq!(load(&path).iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        remove(&path, "b").unwrap();
        assert_eq!(load(&path).len(), 1);
    }

    #[test]
    fn a_claude_terminal_starts_with_its_id_hooks_and_first_message() {
        let ow = Path::new("/x/ow");
        let fresh = argv(&term("id-1", TermKind::Claude), ow, "/bin/zsh", false, Some("Flash the build"), &[]);
        assert_eq!(&fresh[..3], ["claude", "--session-id", "id-1"]);
        assert_eq!((fresh[3].as_str(), fresh[5].as_str(), fresh[7].as_str()), ("--add-dir", "--settings", "--append-system-prompt"));
        assert!(fresh[4].ends_with("notes/id-1") && fresh[8].contains("NOTES.md"));
        assert_eq!(fresh.last().map(String::as_str), Some("Flash the build"));
        let again = argv(&term("id-1", TermKind::Claude), ow, "/bin/zsh", true, None, &[]);
        assert_eq!((again[1].as_str(), again.len()), ("--resume", 9));
        assert_eq!(argv(&term("s", TermKind::Shell), ow, "/bin/zsh", false, Some("ignored"), &[]), ["/bin/zsh", "-l"]);
        let several = argv(&term("id-2", TermKind::Claude), ow, "/bin/zsh", false, Some("Write them"), &[PathBuf::from("/a"), PathBuf::from("/b")]);
        assert_eq!((several[3].as_str(), several[5].as_str(), several[6].as_str(), several[7].as_str()), ("--add-dir", "/a", "/b", "--settings"));
        assert_eq!(argv(&term("0fb3", TermKind::Agent), ow, "/bin/zsh", true, None, &[]), ["claude", "attach", "0fb3"]);
    }

    #[test]
    fn a_session_running_as_an_agent_is_attached_and_started_in_the_background() {
        let ow = Path::new("/A/ow");
        let mut t = term("0fb3", TermKind::Claude);
        let bg = background_argv(&t, ow, Some("s-1"), Some("hi"), &[]);
        assert_eq!(&bg[..5], ["claude", "--bg", "--resume", "s-1", "--add-dir"]);
        assert_eq!(bg.last().map(String::as_str), Some("hi"));
        t.agent = Some("5580b9f4".into());
        assert_eq!(argv(&t, ow, "/bin/zsh", true, None, &[]), ["claude", "attach", "5580b9f4"]);
    }

    #[test]
    fn the_agent_id_is_read_from_what_claude_prints() {
        assert_eq!(backgrounded_id("backgrounded · 1203c4fe\n  claude agents").as_deref(), Some("1203c4fe"));
        assert_eq!(backgrounded_id("backgrounded · 5580b9f4 (idle — send a prompt to start)").as_deref(), Some("5580b9f4"));
        assert_eq!(backgrounded_id("Workspace not trusted. Run `claude` …"), None);
    }
}
