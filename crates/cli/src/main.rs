//! `ow`: the Outerwordy command line. Thin: parse arguments, call the core, print.

use std::io::Read;
use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};
use chrono::Utc;
use ow_core::{derive_stage, sigil, Config, Envelope, Project, SessionScanner, Stage, StageInput, Store};
use ow_core::ask::{self, AskMode};
use ow_core::digest::{self, DigestKind};
use ow_core::patch::split_envelopes;
use ow_core::{discover, github, repo, session_state, terms, update, usage, write};

const HELP: &str = "ow — outerwordy from the terminal

  ow init [--data DIR] [--user LOGIN] [--remote URL]   set up this machine and the data repo
  ow list [--stage now|blocked|ideas|shelf] [--json]   projects by stage
  ow show <id>                                         one project, with its creature
  ow paste [FILE] [--dry-run]                          apply an outerwordy/v1 block (stdin if no file)
  ow moves <id>                                        a project's moves, with their ids (`.` = this folder's app)
  ow move add <id> <text> [--size S|M|L] [--own]       add a move (--own: done by a person, not Claude)
  ow move start|done|back|todo|drop <id> <moveId>      change a move's state
                                                       (<id> `.` = the app whose folder holds this one)
  ow note <id> idea|link|doc <title> [--url URL]       save something in the project's notebook
  ow ask <id> <text> [--moves]                         ask Claude about a project; --moves asks for a change to its moves
  ow ask <id> --assess                                 Claude reads the project's folder and proposes its real status and moves
  ow digest <transcript> [--explain]                   a Claude conversation's latest message, summarized (or explained) short
  ow update [--apply]                                  look for a newer release of the app; --apply installs it
  ow touch <id> [--next TEXT]                          mark work happening now
  ow wait <id> <on what>                               block on something outside the code
  ow unwait <id>                                       clear the block
  ow ship <id>                                         move to the shelf
  ow pin <id> [--off]                                  keep in Now
  ow archive <id>                                      drop it from every screen
  ow sync                                              pull, commit, push the data repo
  ow discover                                          git repos under the scan roots that are not projects yet
  ow add <path>                                        make a project from a local repo
  ow exclude <path>                                    never offer this repo again
  ow refresh [id]                                      pull plan progress from GitHub into the cache
  ow config [--terminal terminal|iterm|ghostty] [--theme auto|dark|light]
";

fn main() {
    if let Err(e) = run() {
        eprintln!("ow: {e:#}");
        std::process::exit(1);
    }
}

struct Args {
    positional: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse(raw: Vec<String>) -> Args {
        let mut positional = Vec::new();
        let mut flags = Vec::new();
        let mut it = raw.into_iter().peekable();
        while let Some(a) = it.next() {
            if let Some(name) = a.strip_prefix("--") {
                let takes_value = !matches!(name, "json" | "dry-run" | "off" | "help" | "own" | "moves" | "apply" | "explain" | "assess");
                let value = if takes_value { it.next() } else { None };
                flags.push((name.to_owned(), value));
            } else {
                positional.push(a);
            }
        }
        Args { positional, flags }
    }
    fn flag(&self, name: &str) -> Option<&str> {
        self.flags.iter().find(|(n, _)| n == name).and_then(|(_, v)| v.as_deref())
    }
    fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(n, _)| n == name)
    }
    fn pos(&self, i: usize) -> Result<&str> {
        self.positional.get(i).map(String::as_str).ok_or_else(|| anyhow!("missing argument\n\n{HELP}"))
    }
}

/// `ow pty-host <socket> <cwd> <cols> <rows> -- <program> [args…]`: becomes the detached host
/// of one terminal session. Started by the app, not typed by hand, so it is not in the help.
fn pty_host(raw: &[String]) -> Result<()> {
    let split = raw.iter().position(|a| a == "--").ok_or_else(|| anyhow!("pty-host needs `--` before the program"))?;
    let [sock, cwd, cols, rows] = &raw[..split] else { bail!("pty-host needs a socket, a folder, columns and rows") };
    let spec = ow_pty::Spec { sock: sock.into(), cwd: cwd.into(), cols: cols.parse()?, rows: rows.parse()?, argv: raw[split + 1..].to_vec() };
    ow_pty::host::run(&spec).context("terminal host")
}

/// `ow hook <event> --term <id>`: called by Claude Code inside a session the app started, with
/// the event's JSON on stdin. It must be quick and must never fail the session it reports on.
fn hook(raw: &[String]) {
    let (Some(event), Some(term)) = (raw.first(), raw.iter().position(|a| a == "--term").and_then(|i| raw.get(i + 1))) else { return };
    let mut text = String::new();
    let _ = std::io::stdin().read_to_string(&mut text);
    let payload = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    let _ = session_state::record(&session_state::dir(), term, event, &payload);
}

/// `ow statusline --term <id>`: Claude Code's status line in a session the app started, with the
/// session's JSON on stdin. Saves the plan's limits and which conversation the terminal shows,
/// and prints the limits under the prompt.
fn statusline(raw: &[String]) {
    let mut text = String::new();
    let _ = std::io::stdin().read_to_string(&mut text);
    let payload = serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
    let term = raw.iter().position(|a| a == "--term").and_then(|i| raw.get(i + 1));
    if let Some(term) = term {
        let _ = session_state::record_shown(&session_state::dir(), term, &payload);
    }
    // A session started before the last account switch still reports the old account's limits.
    let started = term.and_then(|id| terms::load(&terms::registry_path()).into_iter().find(|t| &t.id == id)).map(|t| t.created_at);
    if !usage::current_login(started, usage::since(&usage::account_file())) {
        return;
    }
    if let Ok(line) = usage::record(&usage::file(), &payload) {
        println!("{line}");
    }
}

fn run() -> Result<()> {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    match raw.first().map(String::as_str) {
        Some("pty-host") => return pty_host(&raw[1..]),
        Some("hook") => {
            hook(&raw[1..]);
            return Ok(());
        }
        Some("statusline") => {
            statusline(&raw[1..]);
            return Ok(());
        }
        _ => {}
    }
    let args = Args::parse(raw);
    let cmd = args.positional.first().map(String::as_str).unwrap_or("help");
    if args.has("help") || cmd == "help" {
        print!("{HELP}");
        return Ok(());
    }
    let mut config = Config::load().context("reading config")?;
    match cmd {
        "init" => return init(&args, &mut config),
        "config" => return set_config(&args, &mut config),
        "update" => return update_cmd(&args, &config),
        _ => {}
    }
    let store = Store::open(&config.data_dir);
    if !store.root().join("projects").exists() {
        bail!("no data repo at {}; run `ow init` first", config.data_dir.display());
    }
    match cmd {
        "list" => list(&args, &store),
        "show" => show(args.pos(1)?, &store),
        "paste" => paste(&args, &store, &config),
        "moves" => moves_cmd(&project_arg(args.pos(1)?, &store)?, &store),
        "move" => move_cmd(&args, &store, &config),
        "note" => note_cmd(&args, &store, &config),
        "ask" => ask_cmd(&args, &store, &config),
        "digest" => digest_cmd(&args, &config),
        "touch" => edit(args.pos(1)?, &store, &config, "touch", |p| {
            p.worked_at = Some(Utc::now());
            p.waiting_on = None;
            p.waiting_since = None;
            if let Some(next) = args.flag("next") {
                p.next = Some(next.to_owned());
            }
        }),
        "wait" => {
            let on = args.positional.get(2..).filter(|s| !s.is_empty()).map(|s| s.join(" ")).ok_or_else(|| anyhow!("ow wait <id> <on what>"))?;
            edit(args.pos(1)?, &store, &config, "wait", |p| {
                p.waiting_on = Some(on.clone());
                p.waiting_since = Some(Utc::now());
            })
        }
        "unwait" => edit(args.pos(1)?, &store, &config, "unwait", |p| {
            p.waiting_on = None;
            p.waiting_since = None;
        }),
        "ship" => edit(args.pos(1)?, &store, &config, "ship", |p| {
            p.shelved_at = Some(Utc::now().date_naive());
            p.waiting_on = None;
            p.waiting_since = None;
            p.pinned = false;
        }),
        "pin" => edit(args.pos(1)?, &store, &config, "pin", |p| p.pinned = !args.has("off")),
        "archive" => edit(args.pos(1)?, &store, &config, "archive", |p| p.archived = true),
        "sync" => {
            report(store.sync("ow: sync"));
            Ok(())
        }
        "discover" => discover_cmd(&store, &config),
        "add" => add_cmd(args.pos(1)?, &store, &config),
        "exclude" => {
            let mut c = config.clone();
            c.excluded_paths.push(args.pos(1)?.to_owned());
            c.save()?;
            println!("excluded {}", args.pos(1)?);
            Ok(())
        }
        "refresh" => refresh_cmd(args.positional.get(1).map(String::as_str), &store),
        other => bail!("unknown command `{other}`\n\n{HELP}"),
    }
}

fn init(args: &Args, config: &mut Config) -> Result<()> {
    if let Some(d) = args.flag("data") {
        config.data_dir = expand(d);
    }
    if let Some(u) = args.flag("user") {
        config.user = u.to_owned();
    }
    config.save()?;
    let store = Store::open(&config.data_dir);
    store.init()?;
    if let Some(remote) = args.flag("remote") {
        let out = std::process::Command::new("git")
            .args(["-C", &config.data_dir.to_string_lossy(), "remote", "add", "origin", remote])
            .output()?;
        if !out.status.success() {
            eprintln!("remote not added: {}", String::from_utf8_lossy(&out.stderr).trim());
        }
    }
    println!("data repo: {}\nuser: {}\nconfig: {}", config.data_dir.display(), config.user, Config::path().display());
    Ok(())
}

/// `ow update [--apply]`: looks for a newer release than the app this `ow` lives in, and with
/// `--apply` hands the install to Avocado Sync (which quits and reopens a running app). The same
/// code the window's update button runs.
fn update_cmd(args: &Args, config: &Config) -> Result<()> {
    let exe = std::env::current_exe()?.canonicalize()?;
    let bundle = update::bundle_of(&exe).ok_or_else(|| anyhow!("this ow is not inside Outerwordy.app, so there is nothing to update"))?;
    let current = update::bundle_version(&bundle)?;
    let Some(found) = update::check(&config.update_repo, &current)? else {
        println!("{current} is the newest release");
        return Ok(());
    };
    println!("{current} → {} is available", found.version);
    if args.has("apply") {
        update::apply(&Config::path().with_file_name("update.log"))?;
        println!("Avocado Sync installed {} at {}", found.version, bundle.display());
    }
    Ok(())
}

/// `ow ask <id> <text> [--moves]`: one Tell Claude run from the terminal. Prints the answer, and
/// with `--moves` the change Claude proposes; nothing is written.
fn ask_cmd(args: &Args, store: &Store, config: &Config) -> Result<()> {
    let id = args.pos(1)?;
    let p = store.load(id)?.ok_or_else(|| anyhow!("no project `{id}`"))?;
    let mode = match (args.has("assess"), args.has("moves")) {
        (true, _) => AskMode::Assess,
        (false, true) => AskMode::Moves,
        (false, false) => AskMode::Ask,
    };
    let said = args.positional[2..].join(" ");
    let dir = p.local_path.as_deref().map(repo::expand_home).filter(|d| d.is_dir()).unwrap_or_else(|| store.root().join("projects").join(id));
    let answer = ask::run(&dir, &ask::build_prompt(&p, &store.load_moves(id), &store.load_notes(id), mode, &said, &config.lang), mode)?;
    println!("{}", answer.text);
    if let Some(envelope) = &answer.envelope {
        println!("\nproposed change (apply it with `ow paste`):\n{envelope}");
        let outcome = write::plan_write(store, &Envelope::parse(envelope)?, &config.user, "claude")?;
        for c in &outcome.preview.changes {
            println!("  {:<12} {} → {}", c.field, c.before.clone().unwrap_or_else(|| "—".into()), c.after.clone().unwrap_or_else(|| "—".into()));
        }
    }
    if let Some(session) = &answer.session_id {
        println!("\ncontinue with: claude --resume {session}");
    }
    Ok(())
}

/// `ow digest <transcript> [--explain]`: the latest message of a Claude Code conversation, retold
/// short in the configured language. The same run the window's Summarize and Explain buttons do.
fn digest_cmd(args: &Args, config: &Config) -> Result<()> {
    let kind = if args.has("explain") { DigestKind::Explain } else { DigestKind::Summarize };
    println!("{}", digest::run(Path::new(args.pos(1)?), kind, &config.lang)?);
    Ok(())
}

fn set_config(args: &Args, config: &mut Config) -> Result<()> {
    if let Some(t) = args.flag("terminal") {
        config.terminal = serde_json::from_value(serde_json::Value::String(t.to_owned())).context("terminal must be terminal, iterm or ghostty")?;
    }
    if let Some(t) = args.flag("theme") {
        if !matches!(t, "auto" | "dark" | "light") { bail!("theme must be auto, dark or light"); }
        config.theme = t.to_owned();
    }
    config.save()?;
    println!("{}", serde_json::to_string_pretty(config)?);
    Ok(())
}

fn expand(p: &str) -> std::path::PathBuf {
    match (p.strip_prefix("~/"), dirs_home()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => p.into(),
    }
}

fn dirs_home() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(Into::into)
}

fn stage_of(p: &Project, scanner: &SessionScanner) -> Stage {
    let last_session_at = p.local_path.as_deref().and_then(|lp| scanner.last_activity(lp));
    let last_commit_at = p.local_path.as_deref().and_then(repo::inspect).and_then(|r| r.last_commit_at);
    derive_stage(p, StageInput { last_session_at, last_commit_at, now: None })
}

fn discover_cmd(store: &Store, config: &Config) -> Result<()> {
    let (projects, _) = store.load_all()?;
    let known: Vec<String> = projects.iter().filter_map(|p| p.local_path.clone()).collect();
    for c in discover::scan(&config.roots_to_scan(),&known, &config.excluded_paths) {
        println!("{:<28} {:<12} {:>4} commits  {}", c.path, c.info.suggested_domain.as_str(), c.info.commits, c.info.readme.clone().unwrap_or_default().chars().take(60).collect::<String>());
    }
    Ok(())
}

fn add_cmd(path: &str, store: &Store, config: &Config) -> Result<()> {
    let info = repo::inspect(path).ok_or_else(|| anyhow!("{path} is not a git repo"))?;
    let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let id = discover::slugify(&name);
    let text = serde_json::json!({ "schema": ow_core::SCHEMA, "op": "upsert", "project": {
        "id": id, "title": name, "domain": info.suggested_domain, "description": info.readme,
        "repo": info.slug, "localPath": repo::contract_home(&repo::expand_home(path)) } }).to_string();
    let env = Envelope::parse(&text)?;
    let p = ow_core::apply_envelope(store.load(&id)?.as_ref(), &env, &config.user, "cli")?;
    store.save(&p)?;
    report(store.sync(&format!("{id}: added from local repo")));
    println!("added {id}");
    Ok(())
}

fn refresh_cmd(only: Option<&str>, store: &Store) -> Result<()> {
    let (projects, _) = store.load_all()?;
    let mut cache = ow_core::cache::Cache::load();
    for p in projects.iter().filter(|p| only.is_none_or(|o| o == p.id)) {
        let slug = p.repo.clone().or_else(|| p.local_path.as_deref().and_then(repo::inspect).and_then(|r| r.slug));
        let Some(slug) = slug else { continue };
        match github::plan(&slug) {
            Some(plan) => { cache.put(&format!("plan:{slug}"), &plan); println!("{:<22} {} / {} · {} open PRs", p.id, plan.done, plan.total, plan.open_prs); }
            None => println!("{:<22} (no GitHub access for {slug})", p.id),
        }
    }
    cache.save();
    Ok(())
}

fn list(args: &Args, store: &Store) -> Result<()> {
    let (projects, warnings) = store.load_all()?;
    for w in warnings { eprintln!("skipped: {w}"); }
    let scanner = SessionScanner::default();
    let want: Option<Stage> = match args.flag("stage") {
        Some(s) => Some(serde_json::from_value(serde_json::Value::String(s.to_owned())).context("stage must be now, blocked, ideas or shelf")?),
        None => None,
    };
    let rows: Vec<(Stage, &Project)> = projects
        .iter()
        .filter(|p| !p.archived)
        .map(|p| (stage_of(p, &scanner), p))
        .filter(|(s, _)| want.is_none_or(|w| w == *s))
        .collect();
    if args.has("json") {
        let v: Vec<serde_json::Value> = rows
            .iter()
            .map(|(s, p)| serde_json::json!({ "stage": s, "id": p.id, "title": p.title, "domain": p.domain, "next": p.next, "waitingOn": p.waiting_on }))
            .collect();
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(());
    }
    for stage in Stage::ALL {
        let here: Vec<_> = rows.iter().filter(|(s, _)| *s == stage).collect();
        if here.is_empty() { continue; }
        println!("{}", stage.as_str().to_uppercase());
        for (_, p) in here {
            let detail = match stage {
                Stage::Blocked => p.waiting_on.clone().map(|w| format!("on: {w}")),
                Stage::Shelf => p.shelved_at.map(|d| d.to_string()),
                _ => p.next.clone(),
            };
            println!("  {:<22} {:<12} {}", p.id, p.domain.as_str(), detail.unwrap_or_default());
        }
        println!();
    }
    Ok(())
}

fn show(id: &str, store: &Store) -> Result<()> {
    let p = store.load(id)?.ok_or_else(|| anyhow!("no project `{id}`"))?;
    let scanner = SessionScanner::default();
    let stage = stage_of(&p, &scanner);
    println!("{}", ow_core::sigil::ascii(&sigil(&p.id, p.domain), p.progress(None)));
    println!("\n{}  ·  {}  ·  {}", p.title.to_uppercase(), p.domain.as_str(), stage.as_str());
    if let Some(n) = &p.next { println!("next: {n}"); }
    if let Some(w) = &p.waiting_on { println!("waiting on: {w}"); }
    if let Some(lp) = &p.local_path {
        println!("path: {lp}");
        for s in scanner.sessions_for(lp, &ow_core::sessions::running_claudes()).iter().take(3) {
            println!("  {} {} {}", if s.running { "●" } else { " " }, s.last_at.format("%b %d %H:%M"), s.title.clone().unwrap_or_default());
        }
    }
    if let Some(d) = &p.description { println!("\n{d}"); }
    if let Some(r) = p.local_path.as_deref().and_then(repo::inspect) {
        println!("repo: {} · {} commits · {}", r.branch.unwrap_or_default(), r.commits, r.last_commit.unwrap_or_default());
    }
    if !p.decisions.is_empty() { println!("decisions:"); for d in &p.decisions { println!("  {} {} ({})", d.date, d.text, d.by); } }
    Ok(())
}

fn paste(args: &Args, store: &Store, config: &Config) -> Result<()> {
    let text = match args.positional.get(1) {
        Some(file) => std::fs::read_to_string(file).with_context(|| format!("reading {file}"))?,
        None => {
            let mut s = String::new();
            std::io::stdin().read_to_string(&mut s)?;
            s
        }
    };
    apply_text(&text, store, config, args.has("dry-run"))
}

/// The one write path, from the terminal: print what changes, write it, sync.
fn apply_text(text: &str, store: &Store, config: &Config, dry_run: bool) -> Result<()> {
    // A file can hold a list of envelopes: many projects brought in at once.
    let mut written = Vec::new();
    for part in split_envelopes(text)? {
        let outcome = write::plan_write(store, &Envelope::parse(&part)?, &config.user, "cli")?;
        let preview = &outcome.preview;
        println!("{} {}", if preview.creates { "create" } else { "update" }, preview.id);
        for c in &preview.changes {
            println!("  {:<12} {} → {}", c.field, c.before.clone().unwrap_or_else(|| "—".into()), c.after.clone().unwrap_or_else(|| "—".into()));
        }
        if !dry_run {
            write::commit(store, &outcome)?;
            written.push(write::describe(&outcome));
        }
    }
    if let Some(first) = written.first() {
        let message = if written.len() == 1 { first.clone() } else { format!("outerwordy: {} changes", written.len()) };
        report(store.sync(&message));
    }
    Ok(())
}

fn envelope(project: &str, key: &str, item: serde_json::Value) -> String {
    serde_json::json!({ "schema": ow_core::SCHEMA, "op": "upsert", "project": { "id": project, key: [item] } }).to_string()
}

/// `ow moves <project>`: the list, with ids to use in the other move commands.
fn moves_cmd(project: &str, store: &Store) -> Result<()> {
    for m in store.load_moves(project).iter().filter(|m| !m.dropped) {
        let state = serde_json::to_value(m.state)?.as_str().unwrap_or_default().to_owned();
        println!("{:<12} {:<6} {:?}  {}{}", m.id, state, m.size, m.text, m.by.as_ref().map(|b| format!("  ({b})")).unwrap_or_default());
    }
    Ok(())
}

/// `ow move add <project> <text>` or `ow move start|done|back|todo|drop <project> <moveId>`.
fn move_cmd(args: &Args, store: &Store, config: &Config) -> Result<()> {
    let verb = args.pos(1)?;
    let project = &project_arg(args.pos(2)?, store)?;
    let item = match verb {
        "add" => {
            let mut item = serde_json::json!({ "text": args.positional[3..].join(" "), "kind": if args.has("own") { "own" } else { "claude" } });
            if let Some(size) = args.flag("size") {
                item["size"] = size.to_uppercase().into();
            }
            item
        }
        "start" => serde_json::json!({ "id": args.pos(3)?, "state": "doing" }),
        "done" => serde_json::json!({ "id": args.pos(3)?, "state": "done" }),
        "back" => serde_json::json!({ "id": args.pos(3)?, "state": "back" }),
        "todo" => serde_json::json!({ "id": args.pos(3)?, "state": "todo" }),
        "drop" => serde_json::json!({ "id": args.pos(3)?, "dropped": true }),
        other => bail!("unknown move command `{other}`: use add, start, done, back, todo or drop"),
    };
    apply_text(&envelope(project, "moves", item), store, config, false)
}

/// `ow note <project> <idea|link|doc> <title> [--url URL]`.
fn note_cmd(args: &Args, store: &Store, config: &Config) -> Result<()> {
    let (project, kind) = (args.pos(1)?, args.pos(2)?);
    let mut item = serde_json::json!({ "kind": kind, "title": args.positional[3..].join(" ") });
    if let Some(url) = args.flag("url") {
        item["url"] = url.into();
    }
    apply_text(&envelope(project, "notes", item), store, config, false)
}

/// A project id as typed, where `.` means the app whose folder holds the working folder, so a
/// Claude session can file a finding without knowing its app's id.
fn project_arg(id: &str, store: &Store) -> Result<String> {
    if id != "." {
        return Ok(id.to_owned());
    }
    let cwd = std::env::current_dir()?;
    let (projects, _) = store.load_all()?;
    let folders: Vec<(String, std::path::PathBuf)> =
        projects.iter().filter_map(|p| Some((p.id.clone(), expand(p.local_path.as_deref()?)))).collect();
    ow_core::agents::project_for(&cwd.to_string_lossy(), folders.iter().map(|(id, f)| (id.as_str(), f.as_path())))
        .ok_or_else(|| anyhow!("no app's folder holds {}: give the app id instead of `.`", cwd.display()))
}

fn edit(id: &str, store: &Store, config: &Config, verb: &str, f: impl FnOnce(&mut Project)) -> Result<()> {
    let mut p = store.load(id)?.ok_or_else(|| anyhow!("no project `{id}`"))?;
    f(&mut p);
    p.touched = Some(ow_core::Touch { at: Utc::now(), by: config.user.clone(), via: "cli".into() });
    store.save(&p)?;
    report(store.sync(&format!("{id}: {verb}")));
    Ok(())
}

fn report(r: ow_core::SyncReport) {
    if let Some(m) = r.committed { println!("committed: {m}"); }
    if r.pushed { println!("pushed"); }
    for w in r.warnings { eprintln!("warning: {w}"); }
}
