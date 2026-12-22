//! Terminals inside the window: start a session, attach to it, type into it, end it.
//! The session itself lives in a detached host (`ow-pty`); these commands are the bridge.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use ow_core::agents::{self, Agent, AgentKind, AgentState};
use ow_core::session_state::{self, SessionState};
use ow_core::terms::{self, Term, TermKind};
use ow_core::{notes, repo, SessionScanner, Store};
use ow_pty::{Conn, Event, Spec};
use serde::Serialize;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::State;
use tauri_plugin_notification::NotificationExt;

use super::{config, err, CmdResult};
use crate::AppState;

/// The size a session starts at; the window resizes it as soon as it attaches.
const START_COLS: u16 = 120;
const START_ROWS: u16 = 32;

/// The connections this window holds open, by terminal id: the writing half of each.
#[derive(Default)]
pub struct Attached(Mutex<HashMap<String, Conn>>);

/// One terminal as the window lists it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TermView {
    #[serde(flatten)]
    pub term: Term,
    /// Whether its program is still running.
    pub alive: bool,
    /// What Claude is doing in it, when it is a Claude session that has reported.
    pub state: Option<SessionState>,
    /// The conversation's name: the one given with `/rename`, else Claude's own title.
    pub title: Option<String>,
}

/// The `ow` binary that sits beside this executable: inside the app bundle when installed,
/// in `target/<profile>` during development.
fn ow_path() -> CmdResult<PathBuf> {
    let exe = std::env::current_exe().and_then(|e| e.canonicalize()).map_err(err)?;
    let ow = exe.with_file_name("ow");
    if ow.exists() {
        Ok(ow)
    } else {
        Err(format!("the ow helper is missing next to the app ({}); build it with `cargo build -p ow`", ow.display()))
    }
}

fn shell() -> String {
    std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into())
}

fn view(term: Term) -> TermView {
    let state = session_state::load(&session_state::dir(), &term.id);
    let title = (term.kind == TermKind::Claude).then(|| SessionScanner::default().title_of(&term.id)).flatten();
    TermView { alive: ow_pty::alive(&terms::sock_path(&term.id)), state, title, term }
}

fn find(id: &str) -> CmdResult<Term> {
    terms::load(&terms::registry_path()).into_iter().find(|t| t.id == id).ok_or_else(|| format!("no terminal {id}"))
}

fn start_host(term: &Term, resume: bool, prompt: Option<&str>, dirs: &[PathBuf]) -> CmdResult<()> {
    let ow = ow_path()?;
    let spec = Spec { sock: terms::sock_path(&term.id), cwd: PathBuf::from(&term.cwd), cols: START_COLS, rows: START_ROWS, argv: terms::argv(term, &ow, &shell(), resume, prompt, dirs) };
    ow_pty::spawn_host(&ow, &spec).map_err(err)
}

/// Starts a Claude session as a background agent and returns the id Claude gave it, or `None`
/// when Claude refused (a folder it has not trusted yet, an older Claude): the caller then starts
/// the session in its terminal as before.
fn start_background(term: &Term, resume: Option<&str>, prompt: Option<&str>, dirs: &[PathBuf]) -> Option<String> {
    let argv = terms::background_argv(term, &ow_path().ok()?, resume, prompt, dirs);
    let out = std::process::Command::new(&argv[0]).args(&argv[1..]).current_dir(&term.cwd).stdin(std::process::Stdio::null()).output().ok()?;
    terms::backgrounded_id(&String::from_utf8_lossy(&out.stdout))
}

/// Gets a session's agent running again when its terminal is reopened: a live one is only
/// attached; an ended one is resumed in the background, under a new id Claude gives it.
fn revive_agent(term: &mut Term) -> CmdResult<()> {
    let Some(id) = term.agent.clone() else { return Ok(()) };
    let agent = agents::list().into_iter().find(|a| a.id.as_deref() == Some(id.as_str()));
    match agent {
        Some(a) if a.state != AgentState::Ended => Ok(()),
        Some(Agent { session_id: Some(session), .. }) => {
            term.agent = Some(start_background(term, Some(&session), None, &[]).ok_or("Claude could not resume that session")?);
            terms::add(&terms::registry_path(), term.clone()).map_err(err)
        }
        _ => Err("Claude no longer lists this session's agent".into()),
    }
}

/// Every terminal this Mac remembers, oldest first.
#[tauri::command]
pub fn term_list() -> Vec<TermView> {
    terms::load(&terms::registry_path()).into_iter().map(view).collect()
}

/// Starts a new session in a project's folder. For a Claude session `prompt` becomes its first
/// message and `move_id` records which move it was started for. `resume` opens an existing
/// Claude conversation instead (one from Tell Claude, or from the project's session list).
/// `notes_from` names a session whose notes the new one inherits: a fresh start. `also` names
/// other apps whose folders the session may work in without asking; ids, not paths, so the
/// window can only hand it folders the data repo already knows. `coach` is the Coach suggestions
/// the session carries out; its notes then keep them and the whole prompt.
#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
pub fn term_start(state: State<AppState>, project: String, kind: TermKind, prompt: Option<String>, move_id: Option<String>, resume: Option<String>, notes_from: Option<String>, also: Option<Vec<String>>, coach: Option<Vec<notes::CoachTask>>) -> CmdResult<TermView> {
    let cwd = session_folder(&state, &project)?;
    // An extra app whose folder is not on this Mac is left out, not a reason to refuse the session.
    let mut dirs: Vec<PathBuf> = also.unwrap_or_default().iter().filter_map(|app| session_folder(&state, app).ok()).collect();
    // A session outside every app may still work in any of them, as it could from the home folder.
    if project.is_empty() {
        dirs.extend(config(&state).roots_to_scan());
    }
    let resuming = resume.is_some() && kind == TermKind::Claude;
    let id = resume.filter(|_| resuming).unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let inherited = notes_from.as_deref().and_then(|from| notes::goal_of(&notes::read(&notes::root(), from)));
    let coach = coach.unwrap_or_default();
    let goal = inherited.or_else(|| notes::coach_goal(&coach)).or_else(|| prompt.as_deref().and_then(notes::goal_line));
    if kind == TermKind::Claude {
        notes::start(&notes::root(), &id, goal.as_deref(), notes_from.as_deref(), &coach, prompt.as_deref().unwrap_or_default()).map_err(err)?;
    }
    let mut term = Term { id, project, kind, cwd: cwd.to_string_lossy().into_owned(), created_at: Utc::now(), move_id, goal, agent: None };
    // A conversation that is already open in a terminal is shown, not started twice.
    if !ow_pty::alive(&terms::sock_path(&term.id)) {
        if kind == TermKind::Claude {
            term.agent = start_background(&term, resuming.then_some(term.id.as_str()), prompt.as_deref(), &dirs);
        }
        start_host(&term, resuming, prompt.as_deref(), &dirs)?;
    }
    terms::add(&terms::registry_path(), term.clone()).map_err(err)?;
    Ok(view(term))
}

/// Where a session runs: its app's folder, or the home folder for a session that has no app
/// yet (an empty `project`), the same way a Claude agent outside every app is kept.
fn session_folder(state: &State<AppState>, project: &str) -> CmdResult<PathBuf> {
    if project.is_empty() {
        let workspace = terms::workspace_dir();
        std::fs::create_dir_all(&workspace).map_err(err)?;
        return Ok(workspace);
    }
    let p = Store::open(config(state).data_dir).load(project).map_err(err)?.ok_or_else(|| format!("no project {project}"))?;
    let dir = p.local_path.ok_or("this project has no local folder yet; add one in its details")?;
    let cwd = repo::expand_home(&dir);
    if !cwd.is_dir() {
        return Err(format!("the project folder {} does not exist on this Mac", cwd.display()));
    }
    Ok(cwd)
}

/// Claude's agents on this Mac, each with the project whose folder it works in. An error when
/// Claude's list could not be read, so the window keeps the one it has.
#[tauri::command(async)]
pub fn agents_list(state: State<AppState>) -> CmdResult<Vec<Agent>> {
    let (projects, _) = Store::open(config(&state).data_dir).load_all().unwrap_or_default();
    let folders: Vec<(String, PathBuf)> = projects.into_iter().filter_map(|p| Some((p.id, repo::expand_home(&p.local_path?)))).collect();
    let mut found = agents::try_list().ok_or("Claude's agents list could not be read")?;
    for agent in &mut found {
        agent.project = agents::project_for(&agent.cwd, folders.iter().map(|(id, folder)| (id.as_str(), folder.as_path())));
    }
    Ok(found)
}

/// Opens one of Claude's background agents in a terminal here. The id must be one Claude lists
/// right now, which also keeps anything else out of the command line. A running agent is
/// attached; an ended one is resumed as a Claude session in the folder it worked in, which
/// may be a worktree its app's folder would not find.
#[tauri::command(async)]
pub fn agent_open(state: State<AppState>, id: String) -> CmdResult<TermView> {
    let agent = agents_list(state)?
        .into_iter()
        .find(|a| a.kind == AgentKind::Background && a.id.as_deref() == Some(id.as_str()))
        .ok_or("Claude no longer lists that agent")?;
    let ended = agent.state == AgentState::Ended;
    let (id, kind) = match agent.session_id.filter(|_| ended) {
        Some(session) => (session, TermKind::Claude),
        None if ended => return Err("Claude kept no conversation for that agent".into()),
        None => (id, TermKind::Agent),
    };
    if ended && !Path::new(&agent.cwd).is_dir() {
        return Err(format!("the folder that agent worked in is gone: {}", agent.cwd));
    }
    let term = Term { id, project: agent.project.unwrap_or_default(), kind, cwd: agent.cwd, created_at: Utc::now(), move_id: None, goal: agent.name, agent: None };
    if kind == TermKind::Claude {
        notes::ensure(&notes::root(), &term.id, term.goal.as_deref(), None).map_err(err)?;
    }
    if !ow_pty::alive(&terms::sock_path(&term.id)) {
        start_host(&term, ended, None, &[])?;
    }
    terms::add(&terms::registry_path(), term.clone()).map_err(err)?;
    Ok(view(term))
}

/// Deletes one of Claude's background agents: stops it and takes it off Claude's list. Only an id
/// Claude listed is passed on, so nothing else reaches its command line.
#[tauri::command(async)]
pub fn agent_remove(state: State<AppState>, id: String) -> CmdResult<()> {
    if !agents_list(state)?.iter().any(|a| a.id.as_deref() == Some(id.as_str())) {
        return Ok(());
    }
    agents::remove(&id);
    Ok(())
}

/// Deletes many ended agents at once from Claude's list. Only ids Claude lists as ended are
/// passed on, so nothing else reaches its command line and nothing running is touched.
#[tauri::command(async)]
pub fn agents_remove_ended(state: State<AppState>, ids: Vec<String>) -> CmdResult<()> {
    let ended: Vec<String> = agents_list(state)?
        .into_iter()
        .filter(|a| a.state == AgentState::Ended)
        .filter_map(|a| a.id)
        .filter(|id| ids.contains(id))
        .collect();
    agents::remove_ended(&ended);
    Ok(())
}

/// Connects the window to a terminal and streams its output: raw bytes for what the program
/// prints, then one `{"exit": code}` when it ends. A session whose host is gone is started
/// again first: Claude resumes the same conversation, a shell starts fresh.
#[tauri::command(async)]
pub fn term_attach(state: State<AppState>, id: String, cols: u16, rows: u16, on_event: Channel<InvokeResponseBody>) -> CmdResult<()> {
    let mut term = find(&id)?;
    let sock = terms::sock_path(&id);
    if !ow_pty::alive(&sock) {
        revive_agent(&mut term)?;
        // A session from before notes existed gets its file now, so the folder Claude is given exists.
        if term.kind == TermKind::Claude {
            notes::ensure(&notes::root(), &id, term.goal.as_deref(), None).map_err(err)?;
        }
        // A session closed before its first exchange (a "no" to Claude's trust question) has no
        // conversation to resume: `--resume` would fail every time, so it starts afresh instead.
        let resume = term.kind == TermKind::Claude && SessionScanner::default().transcript_of(&id).is_some();
        start_host(&term, resume, None, &[])?;
    }
    let mut reader = Conn::attach(&sock).map_err(err)?;
    let mut writer = reader.try_clone().map_err(err)?;
    writer.resize(cols, rows).map_err(err)?;
    if let Some(old) = state.attached.0.lock().map_err(err)?.insert(id, writer) {
        old.close();
    }
    std::thread::spawn(move || {
        while let Some(event) = reader.read() {
            let body = match event {
                // A new session has no scrollback yet; there is nothing to send the window.
                Event::Output(bytes) if bytes.is_empty() => continue,
                Event::Output(bytes) => InvokeResponseBody::Raw(bytes),
                Event::Exit(code) => InvokeResponseBody::Json(format!("{{\"exit\":{code}}}")),
            };
            // The window closed this channel: stop reading, the session carries on in its host.
            if on_event.send(body).is_err() {
                reader.close();
                break;
            }
        }
    });
    Ok(())
}

/// Points a pane back at its own agent after ← inside Claude took it to another one: the
/// `claude attach` in its terminal is ended and started again. Every agent keeps running.
#[tauri::command(async)]
pub fn term_reattach(state: State<AppState>, id: String) -> CmdResult<()> {
    let mut term = find(&id)?;
    if term.agent.is_none() && term.kind != TermKind::Agent {
        return Ok(());
    }
    let sock = terms::sock_path(&id);
    if let Ok(mut conn) = Conn::attach(&sock) {
        let _ = conn.hangup();
    }
    for _ in 0..REATTACH_POLLS {
        if !ow_pty::alive(&sock) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(REATTACH_POLL_MS));
    }
    term_detach(state, id)?;
    revive_agent(&mut term)?;
    start_host(&term, true, None, &[])
}

/// How long `term_reattach` waits for the old attach to end: 40 × 50 ms.
const REATTACH_POLLS: u32 = 40;
const REATTACH_POLL_MS: u64 = 50;

/// Types into a terminal. Works whether or not it is on screen, which is how buttons such as
/// Compact reach a session in another project.
#[tauri::command]
pub fn term_write(state: State<AppState>, id: String, data: String) -> CmdResult<()> {
    if let Some(conn) = state.attached.0.lock().map_err(err)?.get_mut(&id) {
        return conn.input(data.as_bytes()).map_err(err);
    }
    ow_pty::send_input(&terms::sock_path(&id), data.as_bytes()).map_err(err)
}

#[tauri::command]
pub fn term_resize(state: State<AppState>, id: String, cols: u16, rows: u16) -> CmdResult<()> {
    match state.attached.0.lock().map_err(err)?.get_mut(&id) {
        Some(conn) => conn.resize(cols, rows).map_err(err),
        None => Ok(()),
    }
}

/// Shows one macOS notification. The window decides when (a session started needing the person
/// while the app was in the background) and in which language.
#[tauri::command]
pub fn notify(app: tauri::AppHandle, title: String, body: String) -> CmdResult<()> {
    app.notification().builder().title(title).body(body).show().map_err(err)
}

/// Lets go of a terminal that left the screen. Its program keeps running.
#[tauri::command]
pub fn term_detach(state: State<AppState>, id: String) -> CmdResult<()> {
    if let Some(conn) = state.attached.0.lock().map_err(err)?.remove(&id) {
        conn.close();
    }
    Ok(())
}

/// Ends the program and forgets the terminal. A Claude conversation stays in Claude's own
/// history and can still be resumed from the project's session list.
#[tauri::command]
pub fn term_end(state: State<AppState>, id: String) -> CmdResult<()> {
    let sock = terms::sock_path(&id);
    if let Ok(mut conn) = Conn::attach(&sock) {
        let _ = conn.hangup();
    }
    term_detach(state, id.clone())?;
    session_state::forget(&session_state::dir(), &id);
    notes::forget(&notes::root(), &id);
    terms::remove(&terms::registry_path(), &id).map_err(err)
}

/// A session's notes as they are now. The window shows them and re-reads while they are open.
#[tauri::command]
pub fn notes_read(id: String) -> String {
    notes::read(&notes::root(), &id)
}

/// What in a session's folder is not committed or not pushed; `None` outside a git repo.
#[tauri::command(async)]
pub fn term_unsaved(id: String) -> CmdResult<Option<repo::Unsaved>> {
    Ok(repo::unsaved(Path::new(&find(&id)?.cwd)))
}

/// Saves an edit the person made to a session's notes.
#[tauri::command]
pub fn notes_write(id: String, text: String) -> CmdResult<()> {
    notes::write(&notes::root(), &id, &text).map_err(err)
}
