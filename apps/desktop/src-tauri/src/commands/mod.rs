//! Commands the window calls. Each one is a thin translation to the core; errors become strings.

use std::collections::HashMap;
use std::sync::OnceLock;

use chrono::{DateTime, Duration, Utc};
use ow_core::cache::Cache;
use ow_core::claude_update::{self, ClaudeUpdate};
use ow_core::discover::{self, Candidate};
use ow_core::github::{self, GhUser};
use ow_core::presence::{self, Presence};
use ow_core::repo::{self, RepoInfo};
use ow_core::sessions::running_claudes;
use ow_core::update::{self, Update};
use ow_core::patch::split_envelopes;
use ow_core::write;
use ow_core::{derive_stage, sigil, Cell, Config, Envelope, Move, MoveState, Note, Plan, Preview, Project, Session, SessionScanner, Stage, StageInput, Store, SyncReport, NOW_WINDOW_DAYS};
use serde::Serialize;
use tauri::State;

use crate::AppState;

mod ask;
mod clipboard;
mod coach;
mod image;
mod link;
mod prs;
mod selftest;
mod sound;
mod status;
pub(crate) mod terminal;
mod today;
mod usage;

pub(crate) type CmdResult<T> = Result<T, String>;

pub(crate) fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// The name written on everything this Mac does: the GitHub login when known, else the config's.
/// It has to be the same string everywhere, or a person's moves would not add up to their XP.
pub(crate) fn my_login(cfg: &Config) -> String {
    Cache::load().get_stale::<GhUser>("me").map(|u| u.login).unwrap_or_else(|| cfg.user.clone())
}

/// Everyone a project can belong to on this Mac's screens: the login and the person's GitHub
/// organisations (asked twice a day, the last answer kept for when GitHub cannot be reached).
pub(crate) fn my_names(cfg: &Config) -> Vec<String> {
    let mut cache = Cache::load();
    let orgs: Vec<String> = cache
        .get("orgs", Duration::hours(12))
        .or_else(|| {
            let fresh = github::orgs()?;
            cache.put("orgs", &fresh);
            cache.save();
            Some(fresh)
        })
        .or_else(|| cache.get_stale("orgs"))
        .unwrap_or_default();
    std::iter::once(my_login(cfg)).chain(orgs).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    pub project: Project,
    pub stage: Stage,
    pub progress: f32,
    pub cells: Vec<Cell>,
    pub sessions: Vec<Session>,
    pub live: bool,
    pub last_session_at: Option<DateTime<Utc>>,
    pub repo: Option<RepoInfo>,
    /// Plan from GitHub (cached), else from docs/PLAN.md, else what the record says.
    pub plan: Option<Plan>,
    pub plan_source: Option<String>,
    /// Other people with a running session on this project right now.
    pub live_others: Vec<String>,
    /// The project's moves in list order, without removed ones.
    pub moves: Vec<Move>,
    /// The notebook, newest first, without removed entries.
    pub notes: Vec<Note>,
    /// What to do next: the move in hand, else the first open one, else the record's `next`.
    pub next: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub projects: Vec<ProjectView>,
    pub warnings: Vec<String>,
    pub config: Config,
    pub has_remote: bool,
    pub me: Option<GhUser>,
    pub people: Vec<GhUser>,
    pub candidates: Vec<Candidate>,
    pub presence: Vec<Presence>,
    pub today: today::Today,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub view: ProjectView,
    pub sync: SyncReport,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewItem {
    pub id: String,
    /// `stale-block`: waiting for two weeks or more. `no-next`: in Now without a next step.
    /// `slipped`: left Now in the last week without being shelved or blocked.
    pub kind: String,
    pub days: i64,
}

pub(crate) fn config(state: &State<AppState>) -> Config {
    state.config.lock().map(|c| c.clone()).unwrap_or_default()
}

pub(crate) fn store(state: &State<AppState>) -> Store {
    Store::open(config(state).data_dir)
}

pub(crate) fn slug_of(p: &Project, repo: Option<&RepoInfo>) -> Option<String> {
    p.repo.clone().or_else(|| repo.and_then(|r| r.slug.clone()))
}

struct Ctx<'a> {
    store: &'a Store,
    scanner: &'a SessionScanner,
    running: &'a [ow_core::sessions::RunningClaude],
    cache: &'a Cache,
    presence: &'a [Presence],
    me: Option<&'a str>,
}

/// Runs `f` over every item at once, one thread each, and keeps their order. For work that waits
/// on `git`: a dozen projects asked one after another is what made the window slow to fill.
fn together<T: Send, R: Send>(items: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    std::thread::scope(|scope| {
        let f = &f;
        let jobs: Vec<_> = items.into_iter().map(|item| scope.spawn(move || f(item))).collect();
        jobs.into_iter().map(|job| job.join().expect("a worker thread panicked")).collect()
    })
}

fn view(p: Project, ctx: &Ctx) -> ProjectView {
    let sessions: Vec<Session> = p.local_path.as_deref().map(|lp| ctx.scanner.sessions_for(lp, ctx.running)).unwrap_or_default();
    let last_session_at = sessions.first().map(|s| s.last_at);
    let live = sessions.iter().any(|s| s.running);
    let repo = p.local_path.as_deref().and_then(repo::inspect);
    let last_commit_at = repo.as_ref().and_then(|r| r.last_commit_at);
    let stage = derive_stage(&p, StageInput { last_session_at, last_commit_at, now: None });
    let gh_plan: Option<Plan> = slug_of(&p, repo.as_ref()).and_then(|s| ctx.cache.get_stale(&format!("plan:{s}")));
    // GitHub wins when it has issues; a repo with none falls through to PLAN.md checkboxes,
    // then to what the record says. PR counts from GitHub ride along either way.
    let plan_md = repo.as_ref().and_then(|r| r.plan_md);
    let with_prs = |mut plan: Plan| {
        if let Some(g) = gh_plan { plan.open_prs = g.open_prs; plan.merged_prs = g.merged_prs; }
        plan
    };
    let moves: Vec<Move> = ctx.store.load_moves(&p.id).into_iter().filter(|m| !m.dropped).collect();
    let notes: Vec<Note> = ctx.store.load_notes(&p.id).into_iter().filter(|n| !n.dropped).collect();
    let moves_plan = (!moves.is_empty()).then(|| Plan { done: moves.iter().filter(|m| m.state == MoveState::Done).count() as u32, total: moves.len() as u32, ..Plan::default() });
    // GitHub wins when it has issues, then PLAN.md checkboxes, then the project's own moves, then
    // what the record says. PR counts from GitHub ride along whichever source wins.
    let (plan, plan_source) = match (gh_plan.filter(|g| g.total > 0), plan_md, moves_plan, p.plan) {
        (Some(g), ..) => (Some(g), Some("github")),
        (None, Some(m), ..) => (Some(with_prs(m)), Some("plan.md")),
        (None, None, Some(m), _) => (Some(with_prs(m)), Some("moves")),
        (None, None, None, Some(r)) => (Some(with_prs(r)), Some("record")),
        (None, None, None, None) => (gh_plan, gh_plan.map(|_| "github")),
    };
    let plan_source = plan_source.map(str::to_owned);
    let in_hand = moves.iter().find(|m| m.state == MoveState::Doing).or_else(|| moves.iter().find(|m| m.open()));
    let next = in_hand.map(|m| m.text.clone()).or_else(|| p.next.clone());
    let live_others = ctx
        .presence
        .iter()
        .filter(|pr| pr.project.as_deref() == Some(p.id.as_str()) && Some(pr.login.as_str()) != ctx.me && Utc::now() - pr.at < Duration::hours(2))
        .map(|pr| pr.login.clone())
        .collect();
    ProjectView {
        progress: p.progress(plan),
        cells: sigil(&p.id, p.domain),
        sessions: sessions.into_iter().take(6).collect(),
        live,
        last_session_at,
        stage,
        repo,
        plan,
        plan_source,
        live_others,
        moves,
        notes,
        next,
        project: p,
    }
}

#[tauri::command(async)]
fn load_field(state: State<AppState>) -> CmdResult<Field> {
    // The file is the truth: the `ow` command or a second window may have changed it since.
    if let (Ok(fresh), Ok(mut held)) = (Config::load(), state.config.lock()) {
        *held = fresh;
    }
    let cfg = config(&state);
    let store = Store::open(&cfg.data_dir);
    store.init().map_err(err)?;
    let (mut projects, warnings) = store.load_all().map_err(err)?;
    let (candidates, repos_named) = link::link_folders(&store, &cfg, &my_login(&cfg), &my_names(&cfg), &mut projects);
    if repos_named {
        state.sync.request("outerwordy: name project repos");
    }
    let scanner = SessionScanner::default();
    let running = running_claudes();
    let mut cache = Cache::load();
    let me: Option<GhUser> = cache.get("me", Duration::hours(12)).or_else(|| {
        let u = github::me();
        if let Some(u) = &u { cache.put("me", u); }
        u
    });
    let presence_all = presence::read_all(store.root());
    let ctx = Ctx { store: &store, scanner: &scanner, running: &running, cache: &cache, presence: &presence_all, me: me.as_ref().map(|m| m.login.as_str()) };
    let views = together(projects.into_iter().filter(|p| !p.archived).collect(), |p| view(p, &ctx));

    // Everyone named on any project, with avatars when GitHub knows them.
    let mut logins: Vec<String> = views.iter().flat_map(|v| std::iter::once(v.project.owner.clone()).chain(v.project.collaborators.clone())).collect();
    logins.sort();
    logins.dedup();
    let people: Vec<GhUser> = logins
        .into_iter()
        .map(|login| {
            cache.get(&format!("user:{login}"), Duration::days(7)).unwrap_or_else(|| {
                let u = github::user(&login).unwrap_or(GhUser { login: login.clone(), avatar_url: String::new() });
                cache.put(&format!("user:{login}"), &u);
                u
            })
        })
        .collect();

    // My presence: the project with a live session, if any. Written only when it changes.
    let login = me.as_ref().map(|m| m.login.clone()).unwrap_or_else(|| cfg.user.clone());
    // A move in my hands says where I am better than a running session does.
    let mine_doing = views.iter().find_map(|v| v.moves.iter().find(|m| m.state == MoveState::Doing && m.by.as_deref() == Some(login.as_str())).map(|m| (v.project.id.clone(), m.text.clone())));
    let live_project = mine_doing.as_ref().map(|(id, _)| id.clone()).or_else(|| views.iter().find(|v| v.live).map(|v| v.project.id.clone()));
    let machine = std::env::var("HOSTNAME").ok().or_else(hostname).unwrap_or_default();
    if presence::write(store.root(), &Presence { login: login.clone(), at: Utc::now(), project: live_project, machine, doing: mine_doing.map(|(_, text)| text) }) {
        state.sync.request("presence");
    }
    cache.save();
    let logins: Vec<String> = people.iter().map(|u| u.login.clone()).collect();
    let names = my_names(&cfg);
    let today = today::build(&views, &login, &logins, &presence_all);
    Ok(Field {
        today,
        // The data repo holds everyone's projects; a person's screens show the ones they own
        // or collaborate on. Somebody else's own project is theirs to see.
        projects: views.into_iter().filter(|v| v.project.involves_any(&names)).collect(),
        warnings,
        has_remote: store.has_remote(),
        config: cfg,
        me,
        people,
        candidates,
        presence: presence_all.into_iter().filter(|p| p.login != login).collect(),
    })
}

fn hostname() -> Option<String> {
    let out = std::process::Command::new("hostname").arg("-s").output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Fetches plan progress from GitHub for every project with a repo. Slow; the window calls it
/// after first paint and again every few minutes. Async, so the window stays usable meanwhile:
/// a plain command runs on the main thread and froze everything until GitHub had answered.
#[tauri::command(async)]
fn refresh_github(state: State<AppState>) -> CmdResult<HashMap<String, Plan>> {
    let (projects, _) = store(&state).load_all().map_err(err)?;
    let cache = Cache::load();
    let mut fetched = Vec::new();
    let mut out = HashMap::new();
    for p in projects.iter().filter(|p| !p.archived) {
        let repo = p.local_path.as_deref().and_then(repo::inspect);
        let Some(slug) = slug_of(p, repo.as_ref()) else { continue };
        let key = format!("plan:{slug}");
        let plan = match cache.get::<Plan>(&key, Duration::minutes(10)) {
            Some(plan) => plan,
            None => match github::plan(&slug) {
                Some(plan) => { fetched.push((key, plan.clone())); plan }
                None => continue,
            },
        };
        out.insert(p.id.clone(), plan);
    }
    // The calls above take minutes, and the status refresh writes the same file meanwhile.
    let mut cache = Cache::load();
    for (key, plan) in &fetched {
        cache.put(key, plan);
    }
    cache.save();
    Ok(out)
}

/// One envelope out of pasted text, with what applying it would do.
#[derive(Serialize)]
pub struct PastePart {
    /// Hand this to `apply` unchanged.
    pub envelope: String,
    pub preview: Preview,
}

/// Previews pasted text that may hold several envelopes (a file listing many projects). Each
/// part is previewed against what is stored now; the window applies them one by one.
#[tauri::command]
fn preview_all(state: State<AppState>, text: String) -> CmdResult<Vec<PastePart>> {
    let cfg = config(&state);
    let store = store(&state);
    let login = my_login(&cfg);
    split_envelopes(&text)
        .map_err(err)?
        .into_iter()
        .map(|envelope| {
            let preview = write::plan_write(&store, &Envelope::parse(&envelope).map_err(err)?, &login, "app").map_err(err)?.preview;
            Ok(PastePart { envelope, preview })
        })
        .collect()
}

/// Applies an envelope and syncs. The window builds envelopes for its own edits too (pin,
/// ship, waiting on, next, the details form, the raw editor), so there is exactly one write path.
#[tauri::command]
fn apply(state: State<AppState>, text: String, via: Option<String>) -> CmdResult<ApplyResult> {
    let cfg = config(&state);
    let store = store(&state);
    let env = Envelope::parse(&text).map_err(err)?;
    let outcome = write::plan_write(&store, &env, &my_login(&cfg), via.as_deref().unwrap_or("app")).map_err(err)?;
    write::commit(&store, &outcome).map_err(err)?;
    // The write is on disk; git catches up in the background so the click returns at once.
    state.sync.request(write::describe(&outcome));
    let scanner = SessionScanner::default();
    let cache = Cache::load();
    let presence_all = presence::read_all(store.root());
    let ctx = Ctx { store: &store, scanner: &scanner, running: &running_claudes(), cache: &cache, presence: &presence_all, me: None };
    Ok(ApplyResult { view: view(outcome.preview.project, &ctx), sync: SyncReport::default() })
}

/// Creates a project from a discovered repo, filled from what the repo says about itself.
#[tauri::command]
fn add_candidate(state: State<AppState>, path: String) -> CmdResult<ApplyResult> {
    let info = repo::inspect(&path).ok_or("not a git repo")?;
    let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let text = serde_json::json!({ "schema": ow_core::SCHEMA, "op": "upsert", "project": {
        "id": discover::slugify(&name), "title": name, "domain": info.suggested_domain,
        "description": info.readme, "repo": info.slug, "localPath": path } })
    .to_string();
    apply(state, text, Some("app".into()))
}

#[tauri::command]
fn exclude_path(state: State<AppState>, path: String) -> CmdResult<Config> {
    let mut excluded = Config::load().map_err(err)?.excluded_paths;
    if !excluded.contains(&path) {
        excluded.push(path);
    }
    let mut patch = serde_json::Map::new();
    patch.insert("excludedPaths".into(), serde_json::json!(excluded));
    save_config(state, patch)
}

#[tauri::command]
fn sync(state: State<AppState>) -> CmdResult<SyncReport> {
    Ok(store(&state).sync("outerwordy: sync"))
}

#[tauri::command]
fn continue_in_terminal(state: State<AppState>, id: String, session: Option<String>) -> CmdResult<()> {
    let cfg = config(&state);
    let p = store(&state).load(&id).map_err(err)?.ok_or_else(|| format!("no project {id}"))?;
    let dir = p.local_path.ok_or("this project has no local path yet")?;
    let dir = repo::expand_home(&dir).to_string_lossy().into_owned();
    ow_core::terminal::open(cfg.terminal, &dir, &ow_core::terminal::claude_command(session.as_deref())).map_err(err)
}

/// Shows a local path in Finder.
#[tauri::command]
fn reveal(path: String) -> CmdResult<()> {
    let dir = repo::expand_home(&path);
    std::process::Command::new("open").arg(dir).status().map_err(err)?;
    Ok(())
}

#[tauri::command]
fn save_config(state: State<AppState>, patch: serde_json::Map<String, serde_json::Value>) -> CmdResult<Config> {
    let config = Config::update(&patch).map_err(err)?;
    *state.config.lock().map_err(err)? = config.clone();
    Ok(config)
}

#[tauri::command(async)]
fn review(state: State<AppState>) -> CmdResult<Vec<ReviewItem>> {
    let (projects, _) = store(&state).load_all().map_err(err)?;
    let scanner = SessionScanner::default();
    let now = Utc::now();
    let mut items = Vec::new();
    let names = my_names(&config(&state));
    for p in projects.into_iter().filter(|p| !p.archived && p.involves_any(&names)) {
        let last_session_at = p.local_path.as_deref().and_then(|lp| scanner.last_activity(lp));
        let last_commit_at = p.local_path.as_deref().and_then(repo::inspect).and_then(|r| r.last_commit_at);
        let stage = derive_stage(&p, StageInput { last_session_at, last_commit_at, now: None });
        match stage {
            Stage::Blocked => {
                let since = p.waiting_since.or(p.touched.as_ref().map(|t| t.at)).unwrap_or(now);
                let days = (now - since).num_days();
                if days >= 14 {
                    items.push(ReviewItem { id: p.id.clone(), kind: "stale-block".into(), days });
                }
            }
            Stage::Now if p.next.is_none() => items.push(ReviewItem { id: p.id.clone(), kind: "no-next".into(), days: 0 }),
            Stage::Ideas => {
                let last = [p.worked_at, last_session_at, last_commit_at].into_iter().flatten().max();
                if let Some(last) = last {
                    let days = (now - last).num_days();
                    if days > NOW_WINDOW_DAYS && days <= NOW_WINDOW_DAYS + 7 {
                        items.push(ReviewItem { id: p.id.clone(), kind: "slipped".into(), days });
                    }
                }
            }
            _ => {}
        }
    }
    Ok(items)
}

/// The version of the copy that is running: the bundle's stamped one, which an automatic publish
/// moves without rebuilding the number compiled in here. The updater compares releases against it.
/// Read once, at the first update check after launch: a bundle swapped under a copy that is still
/// running must not make the old copy call itself the new one.
fn running_version() -> &'static str {
    static AT_LAUNCH: OnceLock<String> = OnceLock::new();
    AT_LAUNCH.get_or_init(|| {
        let built = env!("CARGO_PKG_VERSION");
        match std::env::current_exe().and_then(|exe| exe.canonicalize()) {
            Ok(exe) => update::running_version(&exe, built),
            Err(_) => built.to_owned(),
        }
    })
}

/// The version this copy reports.
#[tauri::command]
fn app_version() -> String {
    running_version().to_owned()
}

/// Looks on GitHub for a newer release. Runs off the main thread: `gh` can take a second.
#[tauri::command(async)]
fn update_check(state: State<AppState>) -> CmdResult<Option<Update>> {
    update::check(&config(&state).update_repo, running_version()).map_err(err)
}

/// Asks whether Claude Code is behind, asking its source again when `refresh`. Off the main
/// thread: `brew update` takes seconds.
#[tauri::command(async)]
fn claude_update_check(refresh: bool) -> CmdResult<Option<ClaudeUpdate>> {
    claude_update::check(refresh).map_err(err)
}

/// Updates Claude Code the way it was installed; sessions started afterwards use the new version.
#[tauri::command(async)]
fn claude_update_apply() -> CmdResult<Option<String>> {
    claude_update::upgrade().map_err(err)
}

/// Restarts the quiet Claude agents still running an older Claude, so an upgrade shows in them.
/// Returns their names.
#[tauri::command(async)]
fn claude_agents_restart_outdated() -> Vec<String> {
    ow_core::agents::restart_outdated()
}

/// Hands the install of the latest release to Avocado Sync, which quits this app, swaps the
/// bundle and reopens it. Returns only when that failed (or nothing needed quitting).
#[tauri::command(async)]
fn update_apply() -> CmdResult<()> {
    let exe = std::env::current_exe().and_then(|e| e.canonicalize()).map_err(err)?;
    update::bundle_of(&exe).ok_or("updates install into the app in Applications, not a dev run")?;
    update::apply(&Config::path().with_file_name("update.log")).map_err(err)
}

pub fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![load_field, refresh_github, preview_all, apply, add_candidate, exclude_path, sync, continue_in_terminal, reveal, save_config, review, app_version, update_check, update_apply, claude_update_check, claude_update_apply, claude_agents_restart_outdated, terminal::term_list, terminal::term_start, terminal::agents_list, terminal::agent_open, terminal::agent_remove, terminal::agents_remove_ended, image::image_save, clipboard::clipboard_write, clipboard::clipboard_read, terminal::term_attach, terminal::term_write, terminal::term_resize, terminal::term_detach, terminal::term_end, terminal::term_reattach, terminal::notify, terminal::notes_read, terminal::term_unsaved, terminal::notes_write, coach::coach_scan, sound::play_sound, ask::ask, ask::digest, ask::last_answer, ask::conversation, selftest::selftest_wanted, selftest::selftest_report, usage::usage_read, usage::usage_refresh, prs::prs_open, prs::pr_merge, status::status_read, status::status_refresh]
}
