//! Today: the suggestion, each person's run and what their moves add up to.

use std::collections::HashSet;

use chrono::{Local, NaiveDate, Utc};
use ow_core::presence::Presence;
use ow_core::session_state::{self, Activity};
use ow_core::terms;
use ow_core::progress::{self, Standing};
use ow_core::suggest::{self, Signals, Suggestion};
use ow_core::{Budget, DayRun, Move, MoveRef, Stage, Store};
use serde::Serialize;
use tauri::State;

use super::{config, err, my_login, CmdResult, ProjectView};
use crate::AppState;

/// One person's day: their run, their standing and what they have in hand right now.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonDay {
    pub login: String,
    pub run: Option<DayRun>,
    pub standing: Standing,
    /// The project and move text they are on, from their presence file.
    pub on_project: Option<String>,
    pub doing: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Today {
    pub date: NaiveDate,
    pub me: PersonDay,
    pub others: Vec<PersonDay>,
    pub suggestions: Vec<Suggestion>,
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// Projects with a Claude session stopped on a question, as the session hooks last reported.
fn waiting_projects() -> HashSet<String> {
    let states = session_state::dir();
    terms::load(&terms::registry_path())
        .into_iter()
        .filter(|t| session_state::load(&states, &t.id).is_some_and(|s| s.activity == Activity::Needs))
        .map(|t| t.project)
        .collect()
}

fn signals(v: &ProjectView, waiting: &HashSet<String>) -> Signals {
    let last = [v.last_session_at, v.project.worked_at, v.repo.as_ref().and_then(|r| r.last_commit_at)].into_iter().flatten().max();
    Signals {
        id: v.project.id.clone(),
        stage: v.stage,
        open_moves: v.moves.iter().filter(|m| m.open()).count(),
        progress: v.progress,
        live: v.live,
        session_waiting: waiting.contains(&v.project.id),
        open_prs: v.plan.map(|p| p.open_prs).unwrap_or(0),
        quiet_days: last.map(|at| (Utc::now() - at).num_days()),
    }
}

fn person(store: &Store, all_moves: &[Move], login: &str, presence: Option<&Presence>) -> PersonDay {
    PersonDay {
        login: login.to_owned(),
        run: store.load_day(login, today()),
        standing: progress::standing(all_moves, login, today(), progress::local_day),
        on_project: presence.and_then(|p| p.project.clone()),
        doing: presence.and_then(|p| p.doing.clone()),
    }
}

/// Built as part of the field load, from views that are already in hand.
pub fn build(store: &Store, views: &[ProjectView], me: &str, my_names: &[String], logins: &[String], presence: &[Presence]) -> Today {
    let all_moves: Vec<Move> = views.iter().flat_map(|v| v.moves.iter().cloned()).collect();
    let waiting = waiting_projects();
    // Everyone's moves count toward everyone's standing, but a day is only ever suggested from
    // the projects the person is part of.
    let workable: Vec<Signals> = views.iter().filter(|v| v.project.involves_any(my_names) && matches!(v.stage, Stage::Now | Stage::Ideas)).map(|v| signals(v, &waiting)).collect();
    Today {
        date: today(),
        me: person(store, &all_moves, me, None),
        others: logins.iter().filter(|l| l.as_str() != me).map(|l| person(store, &all_moves, l, presence.iter().find(|p| &p.login == l))).collect(),
        suggestions: suggest::suggest(&workable),
    }
}

fn save(state: &State<AppState>, store: &Store, run: DayRun) -> CmdResult<DayRun> {
    store.save_day(&run).map_err(err)?;
    state.sync.request(format!("{}: day", run.login));
    Ok(run)
}

/// Builds and stores today's run from the projects picked, in the order given.
#[tauri::command]
pub fn plan_day(state: State<AppState>, budget: Budget, projects: Vec<String>) -> CmdResult<DayRun> {
    let cfg = config(&state);
    let store = Store::open(&cfg.data_dir);
    let login = my_login(&cfg);
    let picked: Vec<(String, Vec<Move>)> = projects.iter().map(|id| (id.clone(), store.load_moves(id))).collect();
    let moves = suggest::build_run(&picked, &login, budget.cap());
    save(&state, &store, DayRun { login, date: today(), budget, projects, moves, updated_at: Utc::now() })
}

/// Replaces the list of moves in today's run: taking one out, adding a bonus one.
#[tauri::command]
pub fn set_run(state: State<AppState>, moves: Vec<MoveRef>) -> CmdResult<DayRun> {
    let cfg = config(&state);
    let store = Store::open(&cfg.data_dir);
    let login = my_login(&cfg);
    let mut run = store.load_day(&login, today()).ok_or("there is no run for today yet")?;
    run.moves = moves;
    run.updated_at = Utc::now();
    save(&state, &store, run)
}

/// Forgets today's run so the day can be planned again.
#[tauri::command]
pub fn clear_day(state: State<AppState>) -> CmdResult<()> {
    let cfg = config(&state);
    let store = Store::open(&cfg.data_dir);
    let login = my_login(&cfg);
    if let Some(mut run) = store.load_day(&login, today()) {
        run.moves.clear();
        run.projects.clear();
        run.updated_at = Utc::now();
        save(&state, &store, run)?;
    }
    Ok(())
}
