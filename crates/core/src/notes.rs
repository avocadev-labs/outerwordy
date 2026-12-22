//! Session notes: one small file per Claude session that is the session's memory.
//!
//! The app creates the file, starts Claude with the folder added and a standing instruction to
//! read it before working and keep it current. Compact and a fresh start both lean on it: what
//! is in the notes survives either. Local only, like the terminals themselves.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::Result;

/// The longest goal line a session shows as its title.
pub const GOAL_MAX: usize = 90;
const FILE: &str = "NOTES.md";
const GOAL_HEADING: &str = "## Goal";
const UNSET: &str = "(not set yet)";
const NEXT_HEADING: &str = "## Next for you";
const COACH_HEADING: &str = "## Coach task";

/// One Coach suggestion a session was started for: the Coach's own id for it, and its title.
#[derive(Debug, Clone, Deserialize)]
pub struct CoachTask {
    pub id: String,
    pub title: String,
}

/// The folder that holds every session's notes folder.
pub fn root() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp")).join(".outerwordy").join("notes")
}

/// One session's own folder under `root`: the only extra folder its Claude is given.
pub fn dir(root: &Path, id: &str) -> PathBuf {
    root.join(id)
}

pub fn path(root: &Path, id: &str) -> PathBuf {
    dir(root, id).join(FILE)
}

/// A request cut down to one line that can stand as a session's goal.
pub fn goal_line(request: &str) -> Option<String> {
    let line = request.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty())?;
    Some(line.chars().take(GOAL_MAX).collect())
}

/// The goal of a session the Coach started: what the tasks are, not the prompt's opening line,
/// which is the same for every one of them.
pub fn coach_goal(tasks: &[CoachTask]) -> Option<String> {
    match tasks {
        [] => None,
        [only] => goal_line(&only.title),
        many => {
            let titles: Vec<&str> = many.iter().map(|t| t.title.as_str()).collect();
            goal_line(&format!("{} Coach tasks: {}", many.len(), titles.join("; ")))
        }
    }
}

/// Records what the Coach asked for at the end of a new session's notes: each task's id and
/// title, then the whole request. Last in the file, so no heading in the request can be taken
/// for one of the notes' own sections.
fn add_coach_tasks(root: &Path, id: &str, tasks: &[CoachTask], request: &str) -> Result<()> {
    let list: String = tasks.iter().map(|t| format!("- `{}`: {}\n", t.id, t.title)).collect();
    write(root, id, &format!("{}\n{COACH_HEADING}\n{list}\n{}\n", read(root, id), request.trim()))
}

/// The empty shape every session starts from.
pub fn template(goal: Option<&str>) -> String {
    format!("# Session notes\n\n{GOAL_HEADING}\n{}\n\n## Done when\n\n## Plan\n\n## Decisions\n\n## Only a person can test\n\n## Handover\n\n{NEXT_HEADING}\n", goal.unwrap_or(UNSET))
}

/// The goal written in a notes text, when one has been set.
pub fn goal_of(text: &str) -> Option<String> {
    let mut lines = text.lines().skip_while(|l| l.trim() != GOAL_HEADING).skip(1);
    let line = lines.find(|l| !l.trim().is_empty())?.trim();
    (!line.starts_with('#') && line != UNSET).then(|| line.chars().take(GOAL_MAX).collect())
}

/// The one next step Claude wrote for the person, when there is one.
pub fn next_of(text: &str) -> Option<String> {
    let mut lines = text.lines().skip_while(|l| l.trim() != NEXT_HEADING).skip(1);
    let line = lines.find(|l| !l.trim().is_empty())?.trim();
    (!line.starts_with('#')).then(|| line.trim_start_matches(['-', '*', ' ']).to_owned())
}

/// Makes sure a session has a notes file. A new one starts from another session's notes when
/// `from` is given (a fresh start), else from the template.
pub fn ensure(root: &Path, id: &str, goal: Option<&str>, from: Option<&str>) -> Result<()> {
    let file = path(root, id);
    if file.exists() {
        return Ok(());
    }
    fs::create_dir_all(dir(root, id))?;
    let inherited = from.map(|other| read(root, other)).filter(|text| !text.trim().is_empty());
    fs::write(file, inherited.unwrap_or_else(|| template(goal)))?;
    Ok(())
}

/// The notes of a session being started: the usual file, plus the Coach's tasks and the whole
/// `request` when the Coach started it.
pub fn start(root: &Path, id: &str, goal: Option<&str>, from: Option<&str>, coach: &[CoachTask], request: &str) -> Result<()> {
    ensure(root, id, goal, from)?;
    if coach.is_empty() {
        return Ok(());
    }
    add_coach_tasks(root, id, coach, request)
}

/// The notes as they are now; empty when the session has none.
pub fn read(root: &Path, id: &str) -> String {
    fs::read_to_string(path(root, id)).unwrap_or_default()
}

pub fn write(root: &Path, id: &str, text: &str) -> Result<()> {
    fs::create_dir_all(dir(root, id))?;
    fs::write(path(root, id), text)?;
    Ok(())
}

pub fn forget(root: &Path, id: &str) {
    let _ = fs::remove_dir_all(dir(root, id));
}

/// What Claude is told about the notes, appended to its system prompt on every start. `ow` is
/// the CLI it files leftover findings with, so they become the app's action items (moves).
pub fn instruction(file: &Path, ow: &Path) -> String {
    format!(
        "Outerwordy keeps a notes file for this session at {}. It is this session's memory and it survives /compact and a fresh session.\n\
         - Before your first action, read it. If Goal, Done when or Plan are empty, fill them from the request: a one-line goal, the checks that mean the work is finished, and short steps as `- [ ]` items.\n\
         - After each step, update it: tick finished steps, write every decision the person makes under Decisions with its reason, and list under \"Only a person can test\" what you could not verify yourself (a device, a sound, the installed app).\n\
         - Keep Handover current in at most five lines: where things stand and what comes next.\n\
         - Keep \"Next for you\" to one line: the single next thing only the person can do (answer, approve, try something, run a command), or empty when nothing waits on them. The app shows it as a button.\n\
         - When there is a \"Coach task\" section, it is the request this session was started with: leave it as written, at the end of the file.\n\
         - Keep the file under 60 lines, not counting \"Coach task\", and never ask the person to edit it.\n\
         - A finding or problem you leave unfixed: before you finish, file each as an action item in this app with `'{}' move add . \"<one line>\"`, so it stays visible after this conversation closes.\n\
         - End your final message in short plain sentences: what was done, whether it is installed and running, and what the person should try.",
        file.display(),
        ow.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_goal_is_the_first_real_line_of_the_request() {
        assert_eq!(goal_line("\n# Fix the swing timing\nmore").as_deref(), Some("Fix the swing timing"));
        assert_eq!(goal_line("  \n"), None);
        assert_eq!(goal_line(&"x".repeat(200)).map(|g| g.len()), Some(GOAL_MAX));
    }

    fn coach_task(id: &str, title: &str) -> CoachTask {
        CoachTask { id: id.into(), title: title.into() }
    }

    /// The notes a session gets when the Coach starts it with `request`.
    fn coach_notes(tasks: &[CoachTask], request: &str) -> String {
        let root = tempfile::tempdir().unwrap();
        start(root.path(), "s", coach_goal(tasks).as_deref(), None, tasks, request).unwrap();
        read(root.path(), "s")
    }

    #[test]
    fn a_coach_task_keeps_its_title_reason_instructions_and_id() {
        let request = "The Outerwordy Coach's analysis of how I work with Claude found this worth doing:\n\nFix the swing\nWhy: asked three times\nWhat to do: Change the timing\n\nDo not merge.";
        let text = coach_notes(&[coach_task("task:1abc", "Fix the swing")], request);
        assert_eq!(goal_of(&text).as_deref(), Some("Fix the swing"));
        assert!(text.contains("- `task:1abc`: Fix the swing\n"));
        assert!(text.contains(request));
        assert_eq!(next_of(&text), None);
    }

    #[test]
    fn a_coach_session_with_many_parts_keeps_every_part() {
        let request = "The Outerwordy Coach found 2 things worth doing. Do all of them from this one session.\n\n### Part 1: Fix the swing\nWhere: ~/a\n\nWhy: late\n\n### Part 2: Add a test\nWhere: shared config\n\n## Next for you\nnot a real section";
        let text = coach_notes(&[coach_task("task:1", "Fix the swing"), coach_task("task:2", "Add a test")], request);
        assert_eq!(goal_of(&text).as_deref(), Some("2 Coach tasks: Fix the swing; Add a test"));
        assert!(text.contains("- `task:1`: Fix the swing\n- `task:2`: Add a test\n"));
        assert!(text.contains(request));
        assert_eq!(next_of(&text), None);
    }

    #[test]
    fn the_goal_reads_back_from_the_notes_until_it_is_set() {
        assert_eq!(goal_of(&template(None)), None);
        assert_eq!(goal_of(&template(Some("Rename a patch"))).as_deref(), Some("Rename a patch"));
        assert_eq!(goal_of("no headings here"), None);
    }

    #[test]
    fn the_next_step_reads_back_once_claude_writes_one() {
        assert_eq!(next_of(&template(None)), None);
        assert_eq!(next_of(&format!("{}- Try the fix\n", template(None))).as_deref(), Some("Try the fix"));
    }

    #[test]
    fn a_fresh_start_inherits_the_notes_and_never_overwrites() {
        let root = tempfile::tempdir().unwrap();
        ensure(root.path(), "old", Some("Fix swing"), None).unwrap();
        write(root.path(), "old", "## Goal\nFix swing\n\n## Handover\nCard is written").unwrap();
        ensure(root.path(), "new", None, Some("old")).unwrap();
        assert!(read(root.path(), "new").contains("Card is written"));
        ensure(root.path(), "new", Some("Other"), None).unwrap();
        assert!(read(root.path(), "new").contains("Card is written"));
        forget(root.path(), "new");
        assert_eq!(read(root.path(), "new"), "");
    }
}
