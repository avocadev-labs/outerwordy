//! Claude's own agents view: the sessions Claude Code is running on this Mac right now, in the
//! background or in another terminal. Read through `claude agents --json`, the interface Claude
//! documents for scripts; the files under `~/.claude/jobs` are not stable.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentKind {
    /// Runs without a terminal: `claude attach <id>` opens it in one.
    Background,
    /// Sits in someone's terminal already, so it cannot be opened a second time.
    Interactive,
}

/// What an agent is doing, in the words Claude's list uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentState {
    Working,
    /// Stopped on something only the person can give.
    Blocked,
    /// Finished, stopped or failed, with nothing left running: what `--all` adds to the list.
    #[serde(alias = "done", alias = "stopped", alias = "failed")]
    Ended,
    #[serde(other)]
    Resting,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent {
    /// The short id `claude attach` takes. Only a background agent has one.
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    pub cwd: String,
    pub kind: AgentKind,
    #[serde(default = "resting")]
    pub state: AgentState,
    /// `idle` or `busy` while its process is alive; missing once it has exited.
    #[serde(default, skip_serializing)]
    pub status: Option<String>,
    /// What a blocked agent waits for (`input needed`, `dialog open`, ...).
    #[serde(default, skip_serializing)]
    pub waiting_for: Option<String>,
    /// The agent's process, while it is alive.
    #[serde(default, skip_serializing)]
    pub pid: Option<u32>,
    /// When Claude started it, in milliseconds since 1970; orders the rail like Claude's list.
    #[serde(default)]
    pub started_at: Option<i64>,
    /// The project whose folder the agent works in; filled in by the caller, never by Claude.
    #[serde(default)]
    pub project: Option<String>,
    /// The terminal here whose session Claude moved into this agent; filled in by `list`.
    #[serde(default)]
    pub term: Option<String>,
}

fn resting() -> AgentState {
    AgentState::Resting
}

impl Agent {
    /// Whether restarting this agent loses nothing: a background agent Claude reports as idle.
    /// A working or blocked one (a question, a permission or any other dialog may be open) is
    /// left alone; what `waitingFor` values mean is not documented, so none counts as safe.
    pub fn can_restart(&self) -> bool {
        self.kind == AgentKind::Background
            && self.id.is_some()
            && self.pid.is_some()
            && !matches!(self.state, AgentState::Working | AgentState::Blocked | AgentState::Ended)
            && self.status.as_deref() == Some("idle")
    }
}

/// Reads Claude's list. An entry this build cannot read is skipped, so a new field or kind in a
/// later Claude never empties the whole list. A finished agent whose process is still alive
/// waits for the person like any resting session; only an exited one counts as ended. A busy
/// session in someone's terminal counts as working.
pub fn parse(json: &str) -> Vec<Agent> {
    try_parse(json).unwrap_or_default()
}

/// `parse`, with `None` for output that is no list at all: a failed read, not an empty list.
fn try_parse(json: &str) -> Option<Vec<Agent>> {
    let entries: Vec<serde_json::Value> = serde_json::from_str(json).ok()?;
    let mut found: Vec<Agent> = entries.into_iter().filter_map(|entry| serde_json::from_value(entry).ok()).collect();
    for agent in &mut found {
        if agent.state == AgentState::Ended && agent.status.is_some() {
            agent.state = AgentState::Resting;
        }
        // Claude gives a session in someone's terminal no state, only whether it is busy.
        if agent.kind == AgentKind::Interactive && agent.status.as_deref() == Some("busy") {
            agent.state = AgentState::Working;
        }
    }
    Some(found)
}

/// The terminal named in a job's saved launch flags: a session started here carries
/// `--term '<id>'` in its hooks, and Claude keeps those flags when it moves the session into a
/// background agent. Only an id made of hex digits and dashes is taken.
pub fn term_in(job_state: &str) -> Option<String> {
    let start = job_state.find("--term '")? + "--term '".len();
    let id: String = job_state[start..].chars().take_while(|c| c.is_ascii_hexdigit() || *c == '-').collect();
    (!id.is_empty() && job_state[start + id.len()..].starts_with('\'')).then_some(id)
}

/// Which terminal here an agent came from. Claude's job files are not a stable interface, so a
/// file that is missing or changed shape only means no link.
fn term_of(id: &str) -> Option<String> {
    let path = dirs::home_dir()?.join(".claude").join("jobs").join(id).join("state.json");
    term_in(&std::fs::read_to_string(path).ok()?)
}

/// Every agent Claude knows on this Mac, running or ended, as its agents view lists them, each
/// linked to the terminal here it was moved out of. Empty when Claude is not installed or has none.
pub fn list() -> Vec<Agent> {
    try_list().unwrap_or_default()
}

/// `list`, with `None` when Claude's list could not be read this time, so a caller that keeps the
/// last one does not take a failed read for every agent being gone.
pub fn try_list() -> Option<Vec<Agent>> {
    let out = Command::new("claude").args(["agents", "--json", "--all"]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    let mut found = try_parse(&String::from_utf8_lossy(&out.stdout))?;
    for agent in found.iter_mut().filter(|a| a.state != AgentState::Ended) {
        agent.term = agent.id.as_deref().and_then(term_of);
    }
    Some(found)
}

/// The Claude binary new sessions get: `claude` on the `PATH`, with its links followed (a
/// Homebrew upgrade only moves the link to a new version folder; Claude's own installer links
/// `~/.local/bin/claude` to `~/.local/share/claude/versions/<version>`, which is how
/// `claude_update` tells the two installs apart).
pub(crate) fn installed_claude() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|dir| dir.join("claude")).find(|c| c.is_file())?.canonicalize().ok()
}

/// The program a process runs, as `lsof` names it. A process that started from a binary since
/// moved or deleted still reports the old path, which is what tells it apart.
fn program_of(pid: u32) -> Option<PathBuf> {
    let out = Command::new("lsof").args(["-a", "-p", &pid.to_string(), "-d", "txt", "-Fn"]).stderr(Stdio::null()).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let first = text.lines().find_map(|line| line.strip_prefix('n'))?;
    Some(PathBuf::from(first))
}

/// Restarts every agent that can be restarted safely and still runs an older Claude than the one
/// installed, so an upgrade shows in sessions that were already open. Returns their names.
/// Claude keeps each conversation (`claude respawn`).
pub fn restart_outdated() -> Vec<String> {
    let Some(installed) = installed_claude() else { return Vec::new() };
    let outdated = list().into_iter().filter(|a| a.can_restart()).filter(|a| {
        a.pid.and_then(program_of).is_some_and(|program| program != installed)
    });
    let mut restarted = Vec::new();
    for agent in outdated {
        let id = agent.id.unwrap_or_default();
        let ok = Command::new("claude").args(["respawn", &id]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        if ok.is_ok_and(|s| s.success()) {
            restarted.push(agent.name.unwrap_or(id));
        }
    }
    restarted
}

/// How many `claude rm` run at once when many agents are deleted together.
const REMOVE_AT_ONCE: usize = 8;

fn claude_quiet(args: &[&str]) {
    let _ = Command::new("claude").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

/// Stops a background agent and takes it off Claude's list. Claude keeps the conversation and
/// refuses `rm` when the agent's worktree has unpushed work, which is then left as it is.
pub fn remove(id: &str) {
    claude_quiet(&["stop", id]);
    claude_quiet(&["rm", id]);
}

/// Takes many ended agents off Claude's list, a few at a time. Nothing is running, so there is
/// nothing to stop first.
pub fn remove_ended(ids: &[String]) {
    for chunk in ids.chunks(REMOVE_AT_ONCE) {
        std::thread::scope(|scope| {
            for id in chunk {
                scope.spawn(move || claude_quiet(&["rm", id]));
            }
        });
    }
}

/// The project an agent belongs to: the one whose folder holds its working folder, the deepest
/// when folders nest. A worktree inside the project's folder counts.
pub fn project_for<'a>(cwd: &str, folders: impl IntoIterator<Item = (&'a str, &'a Path)>) -> Option<String> {
    folders
        .into_iter()
        .filter(|(_, folder)| Path::new(cwd).starts_with(folder))
        .max_by_key(|(_, folder)| folder.components().count())
        .map(|(id, _)| id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_read_is_not_an_empty_list() {
        assert_eq!(try_parse(""), None);
        assert_eq!(try_parse("error: could not reach the daemon"), None);
        assert_eq!(try_parse("[]"), Some(Vec::new()));
    }

    #[test]
    fn claude_s_list_is_read_and_unknown_entries_are_skipped() {
        let json = r#"[
            {"id":"0fb3","cwd":"/u/a","kind":"background","sessionId":"0fb3-x","name":"install","state":"blocked","startedAt":1},
            {"pid":7,"cwd":"/u/b","kind":"interactive","sessionId":"s2","state":"done","status":"idle"},
            {"cwd":"/u/c","kind":"hologram"},
            {"pid":8,"cwd":"/u/e","kind":"interactive","status":"busy"},
            {"id":"9a","cwd":"/u/d","kind":"background","state":"done"},
            {"id":"9b","cwd":"/u/d","kind":"background","state":"failed"}
        ]"#;
        let agents = parse(json);
        assert_eq!(agents.len(), 5);
        assert_eq!(agents[2].state, AgentState::Working, "a busy one in another terminal works");
        assert_eq!((agents[3].state, agents[4].state), (AgentState::Ended, AgentState::Ended), "exited ones are ended");
        assert_eq!((agents[0].id.as_deref(), agents[0].kind, agents[0].state), (Some("0fb3"), AgentKind::Background, AgentState::Blocked));
        assert_eq!((agents[1].id.as_deref(), agents[1].kind, agents[1].state), (None, AgentKind::Interactive, AgentState::Resting));
        assert_eq!((agents[0].started_at, agents[1].started_at), (Some(1), None));
        assert!(parse("not json").is_empty());
    }

    #[test]
    fn only_a_quiet_background_agent_may_restart() {
        let json = r#"[
            {"pid":1,"id":"a","cwd":"/u","kind":"background","state":"done","status":"idle"},
            {"pid":2,"id":"b","cwd":"/u","kind":"background","state":"blocked","status":"waiting","waitingFor":"input needed"},
            {"pid":3,"id":"c","cwd":"/u","kind":"background","state":"blocked","status":"waiting","waitingFor":"dialog open"},
            {"pid":4,"id":"d","cwd":"/u","kind":"background","state":"working","status":"busy"},
            {"pid":5,"cwd":"/u","kind":"interactive","state":"done","status":"idle"},
            {"id":"f","cwd":"/u","kind":"background","state":"done"}
        ]"#;
        let restartable: Vec<bool> = parse(json).iter().map(Agent::can_restart).collect();
        assert_eq!(restartable, [true, false, false, false, false, false]);
    }

    #[test]
    fn a_moved_session_names_its_terminal() {
        let state = r#"{"respawnFlags":["--settings","{\"command\":\"'/A/ow' hook Stop --term 'd7af-12ab'\"}"]}"#;
        assert_eq!(term_in(state).as_deref(), Some("d7af-12ab"));
        assert_eq!(term_in(r#"{"x":"--term 'abc; rm'"}"#), None, "anything but an id is refused");
        assert_eq!(term_in("{}"), None);
    }

    #[test]
    fn an_agent_belongs_to_the_deepest_project_folder_around_it() {
        let folders = [("apps", Path::new("/u/apps")), ("ow", Path::new("/u/apps/ow")), ("other", Path::new("/u/other"))];
        assert_eq!(project_for("/u/apps/ow/.claude/worktrees/x", folders).as_deref(), Some("ow"));
        assert_eq!(project_for("/u/apps/owl", folders).as_deref(), Some("apps"));
        assert_eq!(project_for("/u", folders), None);
    }
}
