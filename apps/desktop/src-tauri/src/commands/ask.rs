//! Headless Claude runs for the window. Tell Claude: one question or idea in, one answer or
//! proposed change out. Digest: a session's latest message, retold short. Last answer: that
//! message word for word, for the clipboard. Conversation: every prompt and answer, for ⌘A.

use std::path::PathBuf;

use ow_core::ask::{self, AskMode};
use ow_core::digest::{self, DigestKind};
use ow_core::sessions::SessionScanner;
use ow_core::{repo, session_state, write, Envelope, Preview, Store};
use serde::Serialize;
use tauri::State;

use super::{config, err, my_login, CmdResult};
use crate::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AskReply {
    pub text: String,
    /// Resume this in a terminal to keep talking.
    pub session_id: Option<String>,
    /// The proposed change, to hand to `apply` unchanged when the person accepts it.
    pub envelope: Option<String>,
    /// What applying it would do. Missing when there is no proposal or it does not parse.
    pub preview: Option<Preview>,
    /// Why a proposal could not be previewed, so the card can say so instead of offering Apply.
    pub preview_error: Option<String>,
}

/// The transcript of the conversation terminal `id` shows: `session` when the window knows it
/// (an agent pane, or a conversation switched inside Claude), else the one its hooks reported.
/// A conversation whose hooks never reported (an agent pane, a resumed session not run yet) is
/// looked up in Claude's own folders by its id.
fn transcript_for(id: &str, session: Option<String>) -> Option<PathBuf> {
    let saved = session_state::load(&session_state::dir(), id);
    let shown = session.or_else(|| saved.as_ref().and_then(|s| s.session_id.clone())).unwrap_or_else(|| id.to_owned());
    let reported = saved.and_then(|s| s.transcript).map(PathBuf::from).filter(|path| path.is_file());
    let matches = |path: &PathBuf| path.file_stem().is_some_and(|stem| stem == shown.as_str());
    reported.clone().filter(matches).or_else(|| SessionScanner::default().transcript_of(&shown)).or(reported)
}

/// Retells the latest message of the Claude session in terminal `id`, short and in the app's
/// language. Reads the session's transcript; the session itself is not touched.
#[tauri::command(async)]
pub fn digest(state: State<AppState>, id: String, session: Option<String>, kind: DigestKind) -> CmdResult<String> {
    let transcript = transcript_for(&id, session).ok_or("Claude has not written anything in this session yet")?;
    digest::run(&transcript, kind, &config(&state).lang).map_err(err)
}

/// The latest answer of the conversation terminal `id` shows, word for word, for ⌘⇧A to copy.
/// None only when Claude has written nothing in it at all.
#[tauri::command(async)]
pub fn last_answer(id: String, session: Option<String>) -> Option<String> {
    digest::from_transcript(&transcript_for(&id, session)?, digest::last_answer)
}

/// The whole conversation terminal `id` shows, prompts and answers without progress notes, for
/// ⌘A to copy. Reads the whole transcript, not its tail. None when nothing has been said yet.
#[tauri::command(async)]
pub fn conversation(id: String, session: Option<String>) -> Option<String> {
    // Lossy, as the tail reader is: one broken byte must not hide the whole conversation.
    let bytes = std::fs::read(transcript_for(&id, session)?).ok()?;
    digest::conversation(&String::from_utf8_lossy(&bytes))
}

/// Runs Claude once in the project's folder. Nothing is written: a proposal comes back as an
/// envelope with its preview, and only `apply` changes anything.
#[tauri::command(async)]
pub fn ask(state: State<AppState>, project: String, mode: AskMode, text: String) -> CmdResult<AskReply> {
    let cfg = config(&state);
    let store = Store::open(&cfg.data_dir);
    let p = store.load(&project).map_err(err)?.ok_or_else(|| format!("no project {project}"))?;
    // A project without code still has a folder: its own in the data repo, where its notes live.
    let dir = p.local_path.as_deref().map(repo::expand_home).filter(|d| d.is_dir()).unwrap_or_else(|| store.root().join("projects").join(&project));
    let prompt = ask::build_prompt(&p, &store.load_moves(&project), &store.load_notes(&project), mode, &text, &cfg.lang);
    let answer = ask::run(&dir, &prompt, mode).map_err(err)?;
    let (preview, preview_error) = match answer.envelope.as_deref().map(|e| Envelope::parse(e).and_then(|env| write::plan_write(&store, &env, &my_login(&cfg), "claude"))) {
        Some(Ok(outcome)) => (Some(outcome.preview), None),
        Some(Err(e)) => (None, Some(e.to_string())),
        None => (None, None),
    };
    Ok(AskReply { text: answer.text, session_id: answer.session_id, envelope: answer.envelope, preview, preview_error })
}
