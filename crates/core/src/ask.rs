//! Tell Claude: one line from the person, one headless Claude run in the project folder, one
//! result. In `Moves` mode Claude answers with an `outerwordy/v1` envelope that the app previews
//! and applies like any paste; in `Ask` mode it answers in plain text. The run's session id comes
//! back so the conversation can continue in a terminal. There is no chat state to keep.

use std::path::Path;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::{Move, Note, Project};
use crate::{Error, Result, SCHEMA};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AskMode {
    /// Turn what was said into a change to the project's moves.
    Moves,
    /// Answer a question about the project.
    Ask,
    /// Read the project's folder and say where it really stands: what is done, what is left.
    Assess,
    /// Review how the person works with Claude across every app. The window writes the whole
    /// prompt (the Coach's ledger is front-end state), so the project context is left out.
    Coach,
}

/// What a run produced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    /// Claude's words, without the envelope block.
    pub text: String,
    /// The envelope to preview and apply, in `Moves` mode when Claude gave one.
    pub envelope: Option<String>,
    /// Resume this to keep talking in a terminal.
    pub session_id: Option<String>,
}

/// Tools the run may use: it can read the project and its history to answer well, and can
/// change nothing.
const READ_ONLY_TOOLS: &str = "Read,Grep,Glob,Bash(git log:*)";
/// The Coach's review also reads the end of the prompt history and the pull requests waiting in
/// the shared config. Still nothing that changes a file.
const COACH_TOOLS: &str = "Read,Grep,Glob,Bash(git log:*),Bash(tail:*),Bash(wc:*),Bash(gh pr list:*)";
const NOTES_SHOWN: usize = 20;

/// The name of a config language, as a prompt should say it.
pub(crate) fn language(lang: &str) -> &'static str {
    if lang == "he" {
        "Hebrew"
    } else {
        "English"
    }
}

fn tag<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

/// The project as Claude sees it: small on purpose, the repo itself is one `Read` away.
fn context(project: &Project, moves: &[Move], notes: &[Note]) -> String {
    let mut out = format!("Project: {} (id `{}`, {})\n", project.title, project.id, project.domain.as_str());
    if let Some(d) = project.description.as_deref().or(project.one_liner.as_deref()) {
        out.push_str(&format!("About: {d}\n"));
    }
    out.push_str("\nMoves, in order (id | state | size | kind | text):\n");
    for m in moves.iter().filter(|m| !m.dropped) {
        out.push_str(&format!("- {} | {} | {:?} | {} | {}\n", m.id, tag(&m.state), m.size, tag(&m.kind), m.text));
    }
    if moves.iter().all(|m| m.dropped) {
        out.push_str("- (none yet)\n");
    }
    let shown: Vec<&Note> = notes.iter().filter(|n| !n.dropped).take(NOTES_SHOWN).collect();
    if !shown.is_empty() {
        out.push_str("\nNotebook (kind: title):\n");
        for n in shown {
            out.push_str(&format!("- {}: {}\n", n.kind.as_str(), n.title));
        }
    }
    out
}

/// The whole prompt for one run.
pub fn build_prompt(project: &Project, moves: &[Move], notes: &[Note], mode: AskMode, said: &str, lang: &str) -> String {
    let lang = language(lang);
    let task = match mode {
        AskMode::Ask => format!("Answer briefly and concretely, in {lang}. You may read files in this folder if that helps. Do not change anything."),
        AskMode::Moves => format!(
            "Turn this into a change to the project's moves. Reply with exactly one ```json block holding an `{SCHEMA}` envelope, then one short sentence in {lang} saying what you changed and why.\n\
             Envelope shape: {{\"schema\":\"{SCHEMA}\",\"op\":\"upsert\",\"project\":{{\"id\":\"{id}\",\"moves\":[…],\"notes\":[…]}}}}\n\
             A move item with a known `id` changes that move; without `id` it adds one and needs `text`. Fields: `text`, `size` (S about 20 minutes, M about an hour, L two hours or more), \
             `kind` (`claude` when a Claude session does it, `own` when the person does it by hand), `before` (a move id, to place it), `dropped` (true removes it). \
             Never set `state`. Write move text in {lang}, as a short action. Add at most three moves; prefer one. \
             If part of what was said is an idea for later rather than work for now, also add it to `notes` as {{\"kind\":\"idea\",\"title\":…}}.",
            id = project.id
        ),
        AskMode::Assess => format!(
            "Work out where this project really stands, from this folder and not from memory: read the README, CLAUDE.md, any plan or to-do file (docs/PLAN.md and the like) and run `git log --oneline -40`. \
             Reply with exactly one ```json block holding an `{SCHEMA}` envelope, then at most three sentences in {lang}: where it stands and what you would do next.\n\
             Envelope shape: {{\"schema\":\"{SCHEMA}\",\"op\":\"upsert\",\"project\":{{\"id\":\"{id}\",\"description\":…,\"oneLiner\":…,\"next\":…,\"moves\":[…],\"notes\":[…]}}}}\n\
             `description`: two to four sentences, what it is, why, how far it has come. `oneLiner`: at most 90 characters. `next`: one action, at most 90 characters. Add `waitingOn` only when it is truly blocked on something outside the code.\n\
             `moves`: first the milestones already reached, each a new move with \"state\":\"done\" (at most six, the ones that show real progress, oldest first); then what is left, each a new move without `state` (at most five, in the order to do them, a short concrete action). \
             Every new move needs `text`, `size` (S about 20 minutes, M about an hour, L two hours or more) and `kind` (`claude` when a Claude session does it, `own` when the person does it by hand). \
             When a move listed above is already finished, send {{\"id\":…,\"state\":\"done\"}} for it; never add a move that repeats a listed one.\n\
             `notes`: at most five ideas for later that the files mention, as {{\"kind\":\"idea\",\"title\":…}}.\n\
             Write the texts in {lang}; keep names, ids and code words as they are. State only what the files show. If the folder tells you nothing, say so and send an envelope with only the id.",
            id = project.id
        ),
        AskMode::Coach => return said.trim().to_owned(),
    };
    let said = Some(said.trim()).filter(|s| !s.is_empty()).map(|s| format!("The person says:\n{s}\n\n")).unwrap_or_default();
    format!("{}\n{said}{task}", context(project, moves, notes))
}

/// Pulls the envelope out of an answer and returns it with the remaining words.
pub fn split_envelope(answer: &str) -> (String, Option<String>) {
    let Some(start) = answer.find("```") else { return (answer.trim().to_owned(), None) };
    let after = &answer[start + 3..];
    let Some(end) = after.find("```") else { return (answer.trim().to_owned(), None) };
    let block = after[..end].trim_start_matches(|c: char| c.is_ascii_alphabetic()).trim();
    let is_envelope = serde_json::from_str::<Value>(block).is_ok_and(|v| v.get("schema").and_then(Value::as_str) == Some(SCHEMA));
    if !is_envelope {
        return (answer.trim().to_owned(), None);
    }
    let words = format!("{}{}", &answer[..start], &after[end + 3..]);
    (words.trim().to_owned(), Some(block.to_owned()))
}

/// Reads what `claude -p --output-format json` printed.
pub fn parse_output(stdout: &str) -> Result<Answer> {
    let v: Value = serde_json::from_str(stdout.trim()).map_err(|e| Error::Other(format!("Claude's reply was not readable: {e}")))?;
    if v.get("is_error").and_then(Value::as_bool) == Some(true) {
        return Err(Error::Other(v.get("result").and_then(Value::as_str).unwrap_or("Claude reported an error").to_owned()));
    }
    let result = v.get("result").and_then(Value::as_str).ok_or_else(|| Error::Other("Claude's reply had no text".into()))?;
    let (text, envelope) = split_envelope(result);
    Ok(Answer { text, envelope, session_id: v.get("session_id").and_then(Value::as_str).map(str::to_owned) })
}

/// Runs Claude once in `cwd` and waits for the answer. Blocking: call it off the main thread.
/// An assessment or a Coach review leaves no session behind: a session in the folder counts as
/// work on the project and would move it into Now, and reading is not working on it.
pub fn run(cwd: &Path, prompt: &str, mode: AskMode) -> Result<Answer> {
    let tools = if mode == AskMode::Coach { COACH_TOOLS } else { READ_ONLY_TOOLS };
    let leaves_none = matches!(mode, AskMode::Assess | AskMode::Coach);
    let mut args = vec!["-p", prompt, "--output-format", "json", "--allowedTools", tools];
    if leaves_none {
        args.push("--no-session-persistence");
    }
    // The Coach reads the shared rules and prompt history in ~/.claude, outside its folder; a
    // headless run cannot ask for that permission, so it is granted up front.
    let claude_home = dirs::home_dir().map(|h| h.join(".claude").to_string_lossy().into_owned());
    if let (AskMode::Coach, Some(dir)) = (mode, claude_home.as_deref()) {
        args.extend(["--add-dir", dir]);
    }
    let mut answer = run_claude(cwd, &args)?;
    if leaves_none {
        answer.session_id = None;
    }
    Ok(answer)
}

/// One headless `claude` call with these arguments, read back as an answer.
pub(crate) fn run_claude(cwd: &Path, args: &[&str]) -> Result<Answer> {
    let out = Command::new("claude")
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::Other(format!("couldn't run claude: {e}")))?;
    if !out.status.success() && out.stdout.is_empty() {
        return Err(Error::Other(format!("claude: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    parse_output(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn project() -> Project {
        serde_json::from_value(json!({"id":"dorcula","title":"Dorcula","domain":"electronics","owner":"alina","description":"Drum synth for the Deluge."})).unwrap()
    }

    fn mv(id: &str, text: &str, dropped: bool) -> Move {
        serde_json::from_value(json!({"id":id,"text":text,"kind":"own","dropped":dropped,"createdAt":"2026-11-21T09:00:00Z","createdBy":"alina","updatedAt":"2026-11-21T09:00:00Z"})).unwrap()
    }

    #[test]
    fn the_prompt_carries_the_project_its_moves_and_the_language() {
        let p = build_prompt(&project(), &[mv("m1", "Flash the build", false), mv("m2", "Gone", true)], &[], AskMode::Moves, "  add a swing knob  ", "he");
        assert!(p.contains("- m1 | todo | S | own | Flash the build"));
        assert!(!p.contains("Gone"), "removed moves are not shown");
        assert!(p.contains("The person says:\nadd a swing knob\n"));
        assert!(p.contains("in Hebrew") && p.contains("\"id\":\"dorcula\"") && p.contains("Never set `state`"));
        let ask = build_prompt(&project(), &[], &[], AskMode::Ask, "why?", "en");
        assert!(ask.contains("- (none yet)") && ask.contains("Do not change anything") && !ask.contains("envelope"));
        let assess = build_prompt(&project(), &[], &[], AskMode::Assess, " ", "he");
        assert!(assess.contains("git log") && assess.contains("\"state\":\"done\"") && !assess.contains("The person says"), "nothing said, nothing quoted");
        let coach = build_prompt(&project(), &[mv("m1", "Flash the build", false)], &[], AskMode::Coach, "  Review how I work.  ", "he");
        assert_eq!(coach, "Review how I work.", "the Coach's prompt goes as written, without the project");
    }

    #[test]
    fn an_envelope_block_is_split_from_the_words() {
        let answer = "```json\n{\"schema\":\"outerwordy/v1\",\"op\":\"upsert\",\"project\":{\"id\":\"p\"}}\n```\nAdded one move.";
        let (words, envelope) = split_envelope(answer);
        assert_eq!(words, "Added one move.");
        assert!(envelope.unwrap().starts_with("{\"schema\""));
        let (plain, none) = split_envelope("Here is code:\n```rust\nfn main() {}\n```");
        assert!(none.is_none() && plain.contains("fn main"), "an ordinary code block stays in the answer");
    }

    #[test]
    fn claude_s_json_output_becomes_an_answer_or_an_error() {
        let ok = parse_output(r#"{"type":"result","is_error":false,"result":"Because of X.","session_id":"abc"}"#).unwrap();
        assert_eq!(ok, Answer { text: "Because of X.".into(), envelope: None, session_id: Some("abc".into()) });
        assert!(parse_output(r#"{"is_error":true,"result":"Credit balance is too low"}"#).unwrap_err().to_string().contains("Credit"));
        assert!(parse_output("not json").is_err());
    }
}
