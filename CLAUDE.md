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
| Format | `cd apps/desktop && pnpm format` |
| Run the app | `cd apps/desktop && pnpm tauri dev` |
| Build the .app and .dmg | `cd apps/desktop && pnpm tauri build` |
| Publish a release | `scripts/release.sh <version> "notes"` from a clean commit that is already on main |

## Releases and updates

`scripts/release.sh` builds the `.app`, puts the `ow` CLI inside it, uploads
`Outerwordy-macos-arm64.tar.gz` to a GitHub Release and tags `v<version>`. Installed copies check
the latest release through `gh` (`crates/core/src/update.rs`) at launch, every 10 minutes and
whenever the window comes to the front (at most once a minute), and show a green update button;
clicking it swaps the bundle in place and reopens. A yellow
"update Claude" button beside it appears when Homebrew has a newer `claude-code` (`brew.rs`, checked
hourly with `brew update`, and from disk on window focus); it runs `brew upgrade claude-code` without
brew's auto-update, one brew call at a time, and re-checks afterwards. `scripts/install-outerwordy.sh` is the one file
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

Sessions is home: a rail of sessions grouped by what each needs (creature = the app, its mood =
the session's state), the real Claude terminal, a Notes tab, Compact and Fresh start beside the
memory meter, and three reading buttons under the terminal. ⌘A in the terminal copies Claude's
latest answer word for word, read from the transcript (`digest::last_answer`). The rail opens with the signed-in
account, the plan's 5-hour and weekly limits and "what uses the most" (open sessions by memory);
each rail section has Select for deleting several sessions at once, folds from its header
(remembered) and draws 8 rows at a time with "Show N more" (`stores/rail.svelte.ts`); a row in Needs you can go to a collapsed "Not today" under it (no alerts until tomorrow or until it works again, `stores/notToday.svelte.ts`), and a search box filters them all (older ended conversations too while it holds text). « or ⌘\ hides the rail. The top bar holds Sessions, Daily
moves (Today: pick projects, Claude drafts their moves), Apps (category chips on top filter the lanes, from each project's free-text `category`; Analyze apps and Add idea
from chat), Optimize Claude (the Coach) and Hatchery, the bell and New session; Review, Discover,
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
  Notes tab all rely on that shape. Change them together.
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
- **The session panel on the right** (`components/sessions/SessionSide.svelte`, logic in
  `sessionSide.ts`) follows the selected session: one glowing pink next-step button, then what
  we're on (Handover) and where it stands (plan steps). The step is, first match wins: Claude
  waiting (hooks), the notes' "Next for you" line, uncommitted then unpushed work
  (`repo::unsaved`), the first "Only a person can test" item, else Daily moves. » or « hides or shows it at any width,
  and it starts hidden under 1100 px (narrower columns there).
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
  last account switch. The top bar's chip (`shell/UsageChip.svelte`) shows both limits on every
  screen and opens the same card.
- **Hidden sidebars leave one line each.** With the rail hidden (⌘\), `SessionStrip.svelte` lists
  the sessions that need you or are working above the terminal, and its last button lays the
  whole rail over the terminal. With the session panel hidden, `NextStepBar.svelte` holds the
  next step, the handover line and the plan count under the terminal; its last button opens the
  panel above it. Both panels and the line share `sideWatch.svelte.ts`.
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
- Tests live beside the Rust modules (`#[cfg(test)]`). Keep them.

## Contract for assistants

`outerwordy/v1`, documented in `docs/CONTRACT.md`. Give ChatGPT the instruction block there.
