# Outerwordy

Where Alina and Dor work with Claude: real Claude Code terminals for every app they build, with
alerts, session notes and a Coach around them. A Mac app (Tauri 2, Rust core, Svelte 5) plus the
`ow` CLI, sharing one core crate. The data is a separate private git repo
(`outerwordy-data`, default `~/outerwordy-data`): one folder per project with `project.json`.

## Commands

| What | Command |
| --- | --- |
| Core tests | `cargo test -q -p ow-core` |
| CLI | `cargo run -q -p ow -- <args>` or `target/debug/ow` (`list`, `show`, `paste`, `touch`, `wait`, `ship`, `discover`, `add`, `refresh`) |
| Front-end types + lint | `cd apps/desktop && pnpm check` |
| Front-end tests | `cd apps/desktop && pnpm test` |
| Format | `cd apps/desktop && pnpm format` |
| Run the app | `cd apps/desktop && pnpm tauri dev` |
| Build the .app and .dmg | `cd apps/desktop && pnpm tauri build` |
| Build what Avocado Sync releases | `scripts/avocado-build.sh` (leaves `target/release/bundle/macos/Outerwordy.app`, `ow` inside) |
| Publish a release | `avosync release . --version X.Y.Z --notes "…"` from a commit on main (or the release Mac's automatic publish) |

## Releases and updates

Released only through Avocado Sync, like every other app of ours: `avocado.json` `build` runs
`scripts/avocado-build.sh` (`ow` + the Tauri `.app`, `ow` copied inside, ad-hoc signed) and
Avocado Sync versions, signs, publishes and installs it on every Mac. Bump `version` in
`Cargo.toml`, `apps/desktop/src-tauri/tauri.conf.json` and `apps/desktop/package.json` together
before a hand release: `avosync release` refuses a bundle whose version differs. An automatic
publish only stamps the bundle's Info.plist, so the number compiled in stays one behind; the app
and `ow update` therefore read their version from the bundle they run in
(`update::running_version`; the app falls back to `CARGO_PKG_VERSION` only in a dev run outside a
bundle), or the update button would offer the release that is already installed. The old
`scripts/release.sh` and its `Outerwordy-macos-arm64.tar.gz` asset are retired (last: v0.8.40).

The in-app green "update to {v}" button and `ow update [--apply]` (`crates/core/src/update.rs`)
work on top of Avocado Sync: the check accepts the latest stable `vX.Y.Z` release carrying
`avocado-manifest.json`, and installing runs `avosync install outerwordy --restart` (found on
`PATH`, else inside `/Applications/AVOCADO SYNC.app`) in its own process group, logging to
`update.log` beside the config; Avocado Sync verifies, quits and reopens the app. A yellow
"update Claude" button beside it appears when a newer Claude Code is out (`claude_update/`, checked
hourly and, without asking the source again, on window focus). How depends on the `claude` on the `PATH`:
one from Claude's own installer (`native.rs`, under `~/.local/share/claude/versions/`) is compared with the
release channel in Claude's settings and updated with `claude update`; otherwise Homebrew (`brew.rs`) is
asked with `brew update` and it runs `brew upgrade claude-code` without brew's auto-update, one brew call
at a time. Either way it re-checks afterwards. `scripts/install-outerwordy.sh` is the one file
to send someone: it accepts the repo invitations, installs the newest release, links `ow`, clones
the data repo and runs `ow init`. Builds are ad-hoc signed, Apple Silicon only.

No CI and no pull requests in this repo: commit to main and push (Alina's call, 2026-11-21).

## Structure

```
crates/core      ow-core: model, derived stage, sigil (creature) generator, patch merge, git store,
                 Claude session scanner, terminal launcher, session notes, Coach scan, config
crates/cli       ow: thin argument parsing over the core
apps/desktop     Svelte front end (src/) + Tauri shell (src-tauri/, commands over the core)
docs/            PLAN.md (next version), DECISIONS.md, CONTRACT.md, FIRST-RUN.md (Add idea
                 from chat, Assess, working outside the day's run), the design page exports
```

## Screens

Sessions is home: a rail with the account panel, a search (matching sessions list only while it
holds text; switching happens in Claude's own agents view) and "PRs waiting for merge" (folded at
first; a card per app, every open PR via `gh pr list`, both people's and drafts marked draft;
↻ reads again; Merge only when approved and after asking; Resolve conflicts starts a session
and Combine & resolve (one session merges an app's PRs into one PR and closes the ones it holds; a
`combine/` PR's "Includes #N" lines also make each PR read close any still open, `github::drop_superseded`;
team repo invitations are accepted on each read, and each app folder here drops the worktrees and
local branches whose work landed, `tidy.rs`, never one with changes or a session in it,
and both sessions fetch first) start bounded sessions from
`prPrompts.ts` that clean up their worktree or temporary clone, one per job; the other person's
apps show too (cards come from the PR read, team repos only); `commands/prs.rs`, `stores/prs.svelte.ts`), the real Claude terminal whose title
follows the conversation on screen (`terminal/agentScreen.ts`; "Claude's agents" on the list;
creature = the app, a grey stray for no app, its mood = the session's state), a Notes tab that follows
the same conversation (`terms.notesOwner`; title, app, notes, rail row and memory all start from
one answer, `conversation()` in `stores/terms.svelte.ts`; never work out the shown session elsewhere), Compact and Fresh start beside the
memory meter, and three reading buttons under the terminal. ⌘A in the terminal copies the whole
conversation, prompts and answers without progress notes (`digest::conversation`); ⌘⇧A only
Claude's latest answer (`digest::last_answer`). Both read the transcript, not the screen. The rail opens with the signed-in
account, the plan's 5-hour and weekly limits and "what uses the most" (open sessions by memory);
a waiting session found by search can go to "Not today" (no alerts until tomorrow or until it
works again, `stores/notToday.svelte.ts`). With no session open, the empty screen lists Claude's
agents by section (Select, fold, "Show N more": `stores/rail.svelte.ts`). « or ⌘\ hides the rail. The top bar holds Sessions, Apps (category chips on top filter the lanes, from each project's free-text `category`; Analyze apps and Add idea
from chat; the Lanes | Status switch swaps the lanes for three plain lists, Ready to try, Stuck and
Next: rules in `status.ts`, releases in one GitHub request by `github::latest_releases`, approved
look in `docs/design/status.html`), Optimize Claude (the Coach) and Hatchery, the bell and New session; Review, Discover,
List and Settings are behind ≡. × on a session deletes it (stops a background agent too); "no
for good" choices live in the config's `dismissed` list.
The redesign and its evidence: `docs/DECISIONS.md` (2026-11-25) and
https://claude.ai/artifact/VVGKNCFUoYfJjGe7z2Esqx.

## Conventions

- **Stage is derived, never stored.** `shelvedAt` → shelf, `waitingOn` → blocked, pinned or work in
  the last 7 days (`workedAt`, or a Claude session for `localPath`) → now, else ideas. Changing
  this lives in `crates/core/src/stage.rs` only.
- **Stage inputs come from the machine.** Claude sessions (`sessions.rs`), the local repo
  (`repo.rs`: commits, README, PLAN.md) and GitHub through `gh` (`github.rs`, cached in
  `cache.rs`). ChatGPT input is optional.
- **One write path.** Every change, from a ChatGPT paste to a pin toggle in the window, is an
  `outerwordy/v1` envelope merged by `crates/core/src/patch.rs`. Do not write project files
  any other way.
- **The sigil is a contract.** `sigil.rs`, `apps/desktop/src/lib/species.ts` and the design page
  share one algorithm; a test pins the Partgeist creature. Change all three together or none.
- **English only** (Alina, 2026-11-25). Every UI string still goes through `t("key")` and lives in
  `en.ts`. Keep logical CSS (`inset-inline-start`, `margin-inline`) and `dir="auto"` on user
  content, which may be Hebrew.
- **Session notes are a contract with Claude.** `crates/core/src/notes.rs` holds the file's shape
  and the instruction appended to every session's system prompt; Compact, Fresh start and the
  Notes tab all rely on that shape. Change them together. A session the Coach starts also gets a
  "Coach task" section at the end: each task's id and title, then the whole prompt.
- **Text size is the webview's zoom** (`setZoom` in `lib/api.ts`), never CSS `zoom`: ⌘+ / ⌘− / ⌘0
  and the Settings presets all write `textScale`. The top bar must stay one row at any zoom.
- **Claude's agents show too.** Everything `claude agents --json --all` reports (`agents.rs`, read
  every few seconds; never capped) sits in the rail section its state belongs to, after the
  sessions open here: a stuck one in Needs you, a working one in Working, a resting one in
  Resting (`components/sessions/outsideRows.ts`). A background agent opens in the pane through
  `claude attach <id>` (term kind `agent`: no notes, no memory buttons, and closing it leaves the
  agent running). One sitting in another terminal is shown but cannot be opened twice. Finished
  agents (state `ended`) and ended conversations from `~/.claude/projects` go to "Completed"
  (folded at first), resumed in their own folder when opened and deleted in bulk (`claude rm`,
  one config write). ⌘A and Summarize find a transcript the hooks never reported by its
  conversation id (`transcript_for` in `commands/ask.rs`).
  When Claude moves a session started here into a background agent, the agent's job file still
  names the terminal (`--term`, read by `agents::term_of`); that pane then shows the agent's
  conversation and state, and the agent gets no row of its own (`terms.movedTo`).
  New Claude sessions start as Claude's background agents (`claude --bg`, same settings; `Term.agent`)
  and their pane only runs `claude attach`, so a row keeps its identity: after ← inside Claude took
  the pane elsewhere, clicking the row attaches it back (`term_reattach`). A folder Claude has not
  trusted starts the old way. Plan for the rest: `docs/DECISIONS.md` 2026-12-05.
  At app start (once, not on a window reload) and after the in-app Claude upgrade, idle background
  agents whose process still runs an older Claude binary than the one on `PATH` are restarted with
  `claude respawn` (`agents::restart_outdated`; conversation kept). Working or blocked ones are not.
- **No session panel on the right** (Dor, 2026-12-11): the Sessions screen is the rail and the
  terminal. The notes' "Next for you" line is read in the Notes tab.
- **Only reading buttons under the terminal.** The terminal is the real Claude Code; anything the
  person can type there does not get a button. Compact and Fresh start are the exception because
  the app knows when they are due (`advice` in `lib/terminal/describe.ts`).
- **Usage comes from the status line.** Sessions started here carry a `statusLine` in their
  `--settings` that runs `ow statusline`, which saves `rate_limits` to `~/.outerwordy/usage.json`
  (`usage.rs`); the account is `claude auth status --json`. Claude Code reports no per-model
  (Fable) limit, so the rail says so instead of guessing. The user's own settings stay untouched.
  The same status line (`--term <id>`) records which conversation a terminal shows, so a
  switch inside Claude (resume, agents view) retitles that rail row (`terms.shownSession`).
  Switch account / Sign out / Sign in type `claude auth …` into a shell on screen; limits saved
  under a previous account are dropped (`usage-account.json`).
  A reading shows its age and goes amber past 10 minutes; Refresh (`usage::probe`, also on window
  focus when the reading is old) asks with one tiny `claude -p` request on haiku and tags the
  reading with the account. `ow statusline` drops readings from a session started before the
  last account switch.
- **The Coach makes no model call.** `coach.rs` counts phrases in `~/.claude/history.jsonl`, looks
  for `CLAUDE.md` files and offers a supervisor session when an app has 3+ sessions open. A
  retyped role becomes subagents: general ones go to alina-infra by PR, app ones stay in the app. An accepted habit leaves `<!-- outerwordy:<id> -->` in the global
  rules, which is how the Coach knows not to offer it again. The text a suggestion sends to
  Claude is in `apps/desktop/src/lib/coach/prompts.ts`. An accepted suggestion sits under "In
  progress" until the scan stops reporting it, so a session closed before the fix landed is not
  lost (`ow.coach.started` in local storage). "Analyze with Claude" is the one way past the
  counts: a headless read-only run in the shared config (`terminal.ask(…, "coach", …)`, ask mode
  `Coach`: no terminal, no rail row, no session left behind), told every suggestion and where it
  stands (`analysisPrompt`). Its report (what never landed, what to improve next, a top 3 naming
  each step's app) shows on the Coach screen with when it ran and "Analyze again", and is kept in
  local storage (`ow.coach.report`); it files no moves, since the run cannot write.
  "Scan again" rescans.
- **Leftover findings become moves.** The session instruction (`notes.rs`) tells Claude to file
  each finding it leaves unfixed with `ow move add . "<line>"`; `.` is the app whose folder
  holds the working folder. A session outside the app (Warp) can be told the same.
- **No `any`.** Front-end types in `src/lib/types.ts` mirror the Rust structs by hand.
- Tests live beside the Rust modules (`#[cfg(test)]`) and, for the front end, in
  `apps/desktop/tests/` (Vitest). Keep them.

## Contract for assistants

`outerwordy/v1`, documented in `docs/CONTRACT.md`. Give ChatGPT the instruction block there.
