//! What a Claude session in one of our terminals is doing, learned from Claude Code hooks.
//!
//! The app starts Claude with `--settings` carrying hooks that run `ow hook <event> --term <id>`.
//! Each call folds the event into a small state file per terminal; the window watches the folder.
//! Nothing in the user's own Claude settings is touched, and sessions started elsewhere simply
//! have no state here.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::config::Config;

/// The hook events the app asks Claude Code to report.
pub const EVENTS: [&str; 8] = ["SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse", "PermissionRequest", "Notification", "Stop", "SessionEnd"];
/// Events that carry a tool name and therefore need a matcher in the settings.
const TOOL_EVENTS: [&str; 3] = ["PreToolUse", "PostToolUse", "PermissionRequest"];
/// How much of the end of a transcript is read to find the latest token usage.
const TRANSCRIPT_TAIL: u64 = 512 * 1024;
const TEXT_MAX: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Activity {
    #[default]
    Idle,
    Running,
    /// Stopped on something only the person can give.
    Needs,
    Ended,
}

/// What a waiting session wants. The window turns the kind into a button label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NeedKind {
    Plan,
    Question,
    Permission,
    Notice,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Need {
    pub kind: NeedKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SessionState {
    pub term: String,
    pub activity: Activity,
    pub need: Option<Need>,
    /// While running: the tool in use, when known.
    pub tool: Option<String>,
    /// Tokens in the conversation after the latest turn: what "context" shows.
    pub context_tokens: Option<u64>,
    /// The same, for each conversation that reported here lately. A session started from this
    /// terminal's agents view reports to the same file, so the window reads the size of the one
    /// on screen from here rather than whichever reported last.
    pub context_by_session: HashMap<String, u64>,
    /// Claude's own to-do list for the turn, when it keeps one.
    pub todos: Vec<Todo>,
    /// Where Claude Code keeps this conversation, for reading its latest message back.
    pub transcript: Option<String>,
    /// The conversation the terminal shows now. It starts as the terminal's own and changes when
    /// the person resumes another one or switches to an agent inside Claude.
    pub session_id: Option<String>,
    pub at: Option<DateTime<Utc>>,
}

fn short(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(TEXT_MAX).collect()
}

fn todos_from(input: &Value) -> Option<Vec<Todo>> {
    let list = input.get("todos")?.as_array()?;
    Some(list.iter().filter_map(|t| Some(Todo { text: short(t.get("content")?.as_str()?), done: t.get("status").and_then(Value::as_str) == Some("completed") })).collect())
}

/// Folds one hook event into the state. `payload` is what Claude Code wrote to the hook's stdin.
pub fn reduce(prev: Option<SessionState>, term: &str, event: &str, payload: &Value, now: DateTime<Utc>) -> SessionState {
    let mut s = prev.unwrap_or_default();
    s.term = term.to_owned();
    s.at = Some(now);
    let tool = payload.get("tool_name").and_then(Value::as_str);
    let need = |kind, text: &str| Some(Need { kind, text: short(text) });
    match event {
        "SessionStart" | "Stop" => {
            s.activity = Activity::Idle;
            s.need = None;
            s.tool = None;
        }
        "UserPromptSubmit" => {
            s.activity = Activity::Running;
            s.need = None;
            s.tool = None;
        }
        "PreToolUse" => match tool {
            Some("ExitPlanMode") => {
                s.activity = Activity::Needs;
                s.need = need(NeedKind::Plan, "");
            }
            Some("AskUserQuestion") => {
                s.activity = Activity::Needs;
                s.need = need(NeedKind::Question, "");
            }
            _ => {
                s.activity = Activity::Running;
                s.need = None;
                s.tool = tool.map(str::to_owned);
                if tool == Some("TodoWrite") {
                    if let Some(todos) = payload.get("tool_input").and_then(todos_from) {
                        s.todos = todos;
                    }
                }
            }
        },
        "PostToolUse" => {
            s.activity = Activity::Running;
            s.need = None;
        }
        "PermissionRequest" => {
            s.activity = Activity::Needs;
            s.need = need(NeedKind::Permission, tool.unwrap_or_default());
        }
        // Claude Code also sends a notice when it has simply been idle; that is not a new need.
        "Notification" if s.activity != Activity::Idle => {
            s.activity = Activity::Needs;
            s.need.get_or_insert(Need { kind: NeedKind::Notice, text: short(payload.get("message").and_then(Value::as_str).unwrap_or_default()) });
        }
        "SessionEnd" => {
            s.activity = Activity::Ended;
            s.need = None;
            s.tool = None;
        }
        _ => {}
    }
    s
}

/// The end of a transcript, one JSON entry per line. Transcripts grow to many megabytes and only
/// the latest turn matters, so the first line may be cut short.
pub fn transcript_tail(transcript: &Path) -> Option<String> {
    let mut file = fs::File::open(transcript).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(TRANSCRIPT_TAIL))).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    // The cut can land inside a multi-byte character; lossy decoding keeps the rest readable.
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The size of the conversation after its latest turn, read from the end of the transcript:
/// input plus both cache counts of the last main-thread assistant message.
pub fn context_tokens(transcript: &Path) -> Option<u64> {
    transcript_tail(transcript)?.lines().rev().find_map(|line| {
        let entry: Value = serde_json::from_str(line).ok()?;
        if entry.get("type")?.as_str()? != "assistant" || entry.get("isSidechain").and_then(Value::as_bool) == Some(true) {
            return None;
        }
        let usage = entry.get("message")?.get("usage")?;
        let n = |key: &str| usage.get(key).and_then(Value::as_u64).unwrap_or(0);
        Some(n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens")).filter(|t| *t > 0)
    })
}

/// Where the state files live: next to the config, one per terminal.
pub fn dir() -> PathBuf {
    Config::path().with_file_name("sessions")
}

fn file(dir: &Path, term: &str) -> PathBuf {
    dir.join(format!("{term}.json"))
}

pub fn load(dir: &Path, term: &str) -> Option<SessionState> {
    serde_json::from_str(&fs::read_to_string(file(dir, term)).ok()?).ok()
}

pub fn load_all(dir: &Path) -> Vec<SessionState> {
    let Ok(rd) = fs::read_dir(dir) else { return Vec::new() };
    rd.flatten().filter_map(|e| serde_json::from_str(&fs::read_to_string(e.path()).ok()?).ok()).collect()
}

pub fn forget(dir: &Path, term: &str) {
    let _ = fs::remove_file(file(dir, term));
}

/// How many conversations' sizes one terminal's file keeps.
const SIZES_KEPT: usize = 8;

/// One hook call, start to finish: fold the event in, refresh the context size, write the file.
pub fn record(dir: &Path, term: &str, event: &str, payload: &Value) -> crate::Result<SessionState> {
    let mut state = reduce(load(dir, term), term, event, payload, Utc::now());
    follow_conversation(&mut state, payload);
    save(dir, &state)?;
    Ok(state)
}

/// Takes the conversation, its transcript and its context size from a payload that names them.
fn follow_conversation(state: &mut SessionState, payload: &Value) {
    if let Some(id) = payload.get("session_id").and_then(Value::as_str) {
        state.session_id = Some(id.to_owned());
    }
    if let Some(path) = payload.get("transcript_path").and_then(Value::as_str) {
        state.transcript = Some(path.to_owned());
        if let Some(tokens) = context_tokens(Path::new(path)) {
            state.context_tokens = Some(tokens);
            if let Some(id) = state.session_id.clone() {
                // A handful is plenty: more than a few conversations rarely share one terminal.
                // Make room by dropping one, so the others sharing it keep their sizes.
                if state.context_by_session.len() >= SIZES_KEPT && !state.context_by_session.contains_key(&id) {
                    if let Some(old) = state.context_by_session.keys().next().cloned() {
                        state.context_by_session.remove(&old);
                    }
                }
                state.context_by_session.insert(id, tokens);
            }
        }
    }
}

/// One status line call: notes which conversation the terminal shows. It runs after every
/// update, so the file is written only when the conversation changed.
pub fn record_shown(dir: &Path, term: &str, payload: &Value) -> crate::Result<()> {
    let Some(id) = payload.get("session_id").and_then(Value::as_str) else { return Ok(()) };
    let mut state = load(dir, term).unwrap_or_else(|| SessionState { term: term.to_owned(), ..SessionState::default() });
    if state.session_id.as_deref() == Some(id) {
        return Ok(());
    }
    follow_conversation(&mut state, payload);
    save(dir, &state)
}

fn save(dir: &Path, state: &SessionState) -> crate::Result<()> {
    fs::create_dir_all(dir)?;
    // Write then rename, so the window never reads half a file.
    let tmp = dir.join(format!(".{}.tmp", state.term));
    fs::write(&tmp, serde_json::to_string(state)?)?;
    fs::rename(tmp, file(dir, &state.term))?;
    Ok(())
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The `--settings` value that makes one Claude session report to `ow hook`, and its status line
/// to `ow statusline` (the only place Claude Code reports the plan's limits, see `usage`).
pub fn hook_settings(ow: &Path, term: &str) -> String {
    let ow_quoted = shell_quote(&ow.to_string_lossy());
    let hooks: serde_json::Map<String, Value> = EVENTS
        .iter()
        .map(|event| {
            let command = format!("{ow_quoted} hook {event} --term {}", shell_quote(term));
            let mut entry = json!({ "hooks": [{ "type": "command", "command": command }] });
            if TOOL_EVENTS.contains(event) {
                entry["matcher"] = json!("*");
            }
            ((*event).to_owned(), json!([entry]))
        })
        .collect();
    let status_line = json!({ "type": "command", "command": format!("{ow_quoted} statusline --term {}", shell_quote(term)) });
    json!({ "hooks": hooks, "statusLine": status_line }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(prev: Option<SessionState>, event: &str, payload: Value) -> SessionState {
        reduce(prev, "t1", event, &payload, Utc::now())
    }

    #[test]
    fn the_status_line_follows_a_switch_to_another_conversation() {
        let dir = std::env::temp_dir().join(format!("ow-shown-{}", std::process::id()));
        record(&dir, "t1", "SessionStart", &json!({ "session_id": "t1" })).unwrap();
        record_shown(&dir, "t1", &json!({ "session_id": "other" })).unwrap();
        let state = load(&dir, "t1").unwrap();
        assert_eq!(state.session_id.as_deref(), Some("other"));
        assert_eq!(state.activity, Activity::Idle);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_turn_goes_running_then_idle() {
        let s = step(None, "UserPromptSubmit", json!({}));
        assert_eq!(s.activity, Activity::Running);
        let s = step(Some(s), "PreToolUse", json!({"tool_name":"Edit"}));
        assert_eq!((s.activity, s.tool.as_deref()), (Activity::Running, Some("Edit")));
        let s = step(Some(s), "Stop", json!({}));
        assert_eq!((s.activity, s.tool), (Activity::Idle, None));
    }

    #[test]
    fn plans_questions_and_permissions_need_the_person() {
        let plan = step(None, "PreToolUse", json!({"tool_name":"ExitPlanMode"}));
        assert_eq!((plan.activity, plan.need.as_ref().map(|n| n.kind)), (Activity::Needs, Some(NeedKind::Plan)));
        let ask = step(None, "PreToolUse", json!({"tool_name":"AskUserQuestion"}));
        assert_eq!(ask.need.map(|n| n.kind), Some(NeedKind::Question));
        let perm = step(None, "PermissionRequest", json!({"tool_name":"Bash"}));
        assert_eq!(perm.need, Some(Need { kind: NeedKind::Permission, text: "Bash".into() }));
        let answered = step(Some(perm), "PostToolUse", json!({"tool_name":"Bash"}));
        assert_eq!((answered.activity, answered.need), (Activity::Running, None));
    }

    #[test]
    fn an_idle_notice_is_not_a_need_but_one_mid_turn_is() {
        let idle = step(None, "Stop", json!({}));
        assert_eq!(step(Some(idle), "Notification", json!({"message":"Claude is waiting for your input"})).activity, Activity::Idle);
        let running = step(None, "UserPromptSubmit", json!({}));
        let s = step(Some(running), "Notification", json!({"message":"Claude needs your permission to use Bash"}));
        assert_eq!((s.activity, s.need.map(|n| n.kind)), (Activity::Needs, Some(NeedKind::Notice)));
    }

    #[test]
    fn claude_s_to_do_list_is_kept() {
        let s = step(None, "PreToolUse", json!({"tool_name":"TodoWrite","tool_input":{"todos":[{"content":"pty host","status":"completed"},{"content":"resize frame","status":"pending"}]}}));
        assert_eq!(s.todos, vec![Todo { text: "pty host".into(), done: true }, Todo { text: "resize frame".into(), done: false }]);
    }

    #[test]
    fn each_conversation_keeps_its_own_size() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, read: u64| {
            let path = dir.path().join(name);
            let line = format!(r#"{{"type":"assistant","message":{{"usage":{{"input_tokens":0,"cache_read_input_tokens":{read},"cache_creation_input_tokens":0}}}}}}"#);
            fs::write(&path, line).unwrap();
            path.to_string_lossy().into_owned()
        };
        let (a, b) = (write("a.jsonl", 60_000), write("b.jsonl", 480_000));
        let mut state = SessionState::default();
        follow_conversation(&mut state, &json!({"session_id": "a", "transcript_path": a}));
        follow_conversation(&mut state, &json!({"session_id": "b", "transcript_path": b}));
        assert_eq!(state.context_tokens, Some(480_000));
        assert_eq!(state.context_by_session.get("a"), Some(&60_000));
        assert_eq!(state.context_by_session.get("b"), Some(&480_000));
    }

    #[test]
    fn context_is_the_last_main_thread_usage() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.jsonl");
        let lines = [
            r#"{"type":"assistant","message":{"usage":{"input_tokens":5,"cache_read_input_tokens":1000,"cache_creation_input_tokens":20,"output_tokens":9}}}"#,
            r#"{"type":"user","message":{"content":"hi"}}"#,
            r#"{"type":"assistant","message":{"usage":{"input_tokens":2,"cache_read_input_tokens":4000,"cache_creation_input_tokens":0,"output_tokens":50}}}"#,
            r#"{"type":"assistant","isSidechain":true,"message":{"usage":{"input_tokens":1,"cache_read_input_tokens":7,"cache_creation_input_tokens":0}}}"#,
            "not json",
        ];
        fs::write(&path, lines.join("\n")).unwrap();
        assert_eq!(context_tokens(&path), Some(4002));
        assert_eq!(context_tokens(&dir.path().join("missing")), None);
    }

    #[test]
    fn record_writes_a_file_the_window_can_read_back() {
        let dir = tempfile::tempdir().unwrap();
        record(dir.path(), "t1", "UserPromptSubmit", &json!({})).unwrap();
        record(dir.path(), "t1", "PermissionRequest", &json!({"tool_name":"Bash"})).unwrap();
        let all = load_all(dir.path());
        assert_eq!((all.len(), all[0].activity), (1, Activity::Needs));
        forget(dir.path(), "t1");
        assert!(load(dir.path(), "t1").is_none());
    }

    #[test]
    fn settings_name_every_event_and_quote_the_paths() {
        let v: Value = serde_json::from_str(&hook_settings(Path::new("/Applications/Outer wordy.app/ow"), "abc")).unwrap();
        assert_eq!(v["hooks"].as_object().unwrap().len(), EVENTS.len());
        assert_eq!(v["hooks"]["Stop"][0]["hooks"][0]["command"], "'/Applications/Outer wordy.app/ow' hook Stop --term 'abc'");
        assert_eq!(v["hooks"]["PreToolUse"][0]["matcher"], "*");
        assert!(v["hooks"]["Stop"][0].get("matcher").is_none());
        assert_eq!(v["statusLine"]["command"], "'/Applications/Outer wordy.app/ow' statusline --term 'abc'");
    }
}
