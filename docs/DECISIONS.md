# Decisions

## 2026-11-17 — Four stages, two of them derived

Waiting, Parked and Ideas overlapped: three kinds of "not moving". Now there are four states and
the user only ever sets two. **Now** is automatic (pinned, or work in the last 7 days: `workedAt`
or a Claude session for the folder). **Blocked** is set with `waitingOn` and clears itself when
you work. **Ideas** is everything else that is not shipped, fresh and paused alike; the creature's
frame edge shows which. **Shelf** is set on ship. Dropped projects are archived, not a stage.

## 2026-11-17 — Data is a git repo, login is GitHub only

One JSON file per project means two people rarely collide; history is free; it works offline;
ChatGPT output can be committed from a phone. No server to run. Owner and collaborators are
GitHub logins. The app pulls on focus and commits and pushes after every change through the
`git` CLI, so any failure is a warning and the local write always survives.

## 2026-11-17 — The creature is a contract, and it reveals with progress

Each project's 8×8 sprite is generated from its id, with the species decided by the domain.
Cells come in reveal order: body from the centre out, eyes last, so a project only looks back
at you once it ships. Progress comes from `plan` (closed / total issues) when known. The same
algorithm exists in Rust, in the design page and in `species.ts`; a test pins one output.

## 2026-11-17 — Hebrew like Partgeist

One setting drives UI strings, direction and the language the assistants write in. Dictionaries
with identical keys enforced by TypeScript. Logical CSS only. Hebrew glyphs from Miriam Libre;
the pixel face is used only for Latin labels. Fonts are bundled as woff2 because the Tauri CSP
allows no external hosts.

## 2026-11-21 — Shared data stays on GitHub; one small file per thing

Alina decided that for the two of us sync at the GitHub level is enough: no server, no live
channel. The next version adds moves, notes and daily runs, which change far more often than a
project record, so each gets its own file (`projects/<id>/moves/`, `projects/<id>/notes/`,
`days/<login>/`). Files owned by one person cannot conflict; for the rest the local change is
re-applied over the pulled one and the newer `updatedAt` wins. Accepted latency is about a minute.
Terminal sessions and their state never leave the Mac. Full plan in `docs/PLAN.md`.

## 2026-11-21 — A terminal is a detached host; session state comes from per-session hooks

Each terminal is its own small process (`ow pty-host`, crate `ow-pty`) holding the pseudo-terminal,
reached over a unix socket under `~/.outerwordy/term/`. The window attaches and gets the last
2 MB replayed, so a session survives closing the window, an app update and a crash. Tested end to
end against a real shell (`crates/cli/tests/pty_host.rs`).

Session state does not need the user's Claude settings: the app starts Claude with
`--session-id <uuid> --settings <hooks>` and the hooks run `ow hook <event> --term <id>`, which
folds each event into `~/Library/Application Support/outerwordy/sessions/<id>.json`. Sessions
started outside the app simply have no state. The terminal id is the Claude session id, so
reopening is `claude --resume <id>`.

Spikes run on 2026-11-21, Claude Code 2.1.323:
- Hooks passed through `--settings` fire and reach `ow hook` (checked with a headless run).
- Context size is `input_tokens + cache_creation_input_tokens + cache_read_input_tokens` of the
  last main-thread `assistant` entry in the transcript the hook payload names.
- `claude -p --output-format json` returns `result`, `is_error` and `session_id`; that id resumes.
- Checked by the window's self-test (`OUTERWORDY_SELFTEST=<file>`, `lib/terminal/selftest.ts`): a
  real shell's output crosses the pty host and the Tauri channel and is drawn by the xterm pane.
- Checked for real: self-update on a scratch copy (0.2.0 to 0.3.0 with `ow update --apply`), and a
  Tell Claude run in Moves mode (`ow ask <id> … --moves`) returning an envelope that previews.
- Not yet checked by hand: Claude Code's full-screen interface inside the pane, `/compact` typed
  through the socket, and the macOS notification. crdash does the first two in a WebKit window.

## 2026-11-21 — A project's folder is per machine

`localPath` used to sit in the shared record, so one person's path reached everyone and no
terminal could start on the other Mac. It now lives in `<data>/.local/paths.json`, which git
ignores (`crates/core/src/local_paths.rs`); `Store` puts it on the project when loading and takes
it off when saving, so the rest of the code still reads `project.local_path`. A record that still
carries a path is cleaned on first load: kept for this machine when the folder exists here,
dropped otherwise. What is shared is `repo`: on every load the window gives a project without a
folder the found repo with that remote (or the same name), and writes `repo` into the record of a
project that has a folder but no repo yet (`commands/link.rs`). Envelopes still accept
`localPath`; it sets this machine's folder.

## 2026-11-21 — You see the projects you are part of

The data repo is one shared clone holding everyone's projects, and the first version showed all of
them to everyone: Dor's first screen was Alina's personal projects. `Project::involves(login)`
(owner or collaborator) now decides: `load_field` returns only those, the day is suggested only
from those, review and folder linking look only at those. Everyone's moves still count toward
everyone's standing, so the other person's level is right. The files of the other person's own
projects are still in the clone; hiding is on screen, not on disk. The default scan folder was
Alina's `~/private-projects`, which found nothing on another Mac: the default is now the home
folder (minus the places macOS guards, `discover::HOME_SKIP`), and configured folders that do not
exist fall back to it (`Config::roots_to_scan`).

## 2026-11-21 — Summarize and Explain read the transcript, not the screen

Long end-of-task messages get skipped, so each Claude session has two buttons that retell its
latest message in a few lines in the app's language. The text comes from the session's transcript
(the hooks record its path), never from the terminal's screen. One headless run rewrites it:
`claude -p --model haiku --tools "" --no-session-persistence`, started outside any project so it
lists nowhere and loads no project instructions. The working session is never typed into, so
asking for a summary costs it no context. The last line of a retelling starts with `→` and says
what the person has to do; the card sets it apart. A finished turn marks its move "Claude is done,
take a look" but never ticks it: whether the result is good is the person's call.

## 2026-11-21 — Releases through `gh`, no Tauri updater

The repo is private, so the Tauri updater's public endpoint and signing keys do not fit. The app
asks `gh api repos/<repo>/releases/latest`, downloads the asset with `gh release download`, swaps
its own bundle, re-signs ad hoc and reopens (`crates/core/src/update.rs`). Builds are ad-hoc
signed and Apple Silicon only. `scripts/release.sh` publishes (retired 2026-12-12: Avocado Sync releases now); `scripts/install-outerwordy.sh` is
the one file to send a new person.

## 2026-11-25 — Sessions are home; the app does the housekeeping Dor cannot

A read-only study of 30 days on Dor's Mac (601 Claude sessions) showed what the 0.5 app missed.
He runs a median of 19 sessions a day, 3 to 6 at once, all started from Warp; 243 sessions passed
150k tokens and 7 were ever compacted; he misses which session waits for him; and he retyped the
same rules in up to 136 sessions. Outerwordy was opened on one evening. So 0.6 is built around the
real terminal instead of around planning:

- **Sessions is the first screen.** Today, Review and List moved behind ≡. Shell sessions are no
  longer offered (the type stays, because the self-test and older sessions use it).
- **Notes per session** (`notes.rs`), given to Claude with `--add-dir` and a standing instruction
  via `--append-system-prompt`. Checked with a real run: Claude filled Goal, Done when, Plan,
  Decisions and Handover unprompted. `--add-dir` takes several folders, so it must be followed by
  an option, never by the prompt.
- **Compact and Fresh start beside the memory meter**, lit amber when due: 150k and paused →
  Compact, 300k → Fresh start, which starts a new session that inherits the notes. The bands are
  the study's and are starting values.
- **Only Summarize, Explain simply and "What do you need?" under the terminal.** Alina cut the
  rest: the terminal is where Dor types.
- **A bell in the top bar** instead of a side list, and seven FM-bell sounds built into the binary
  and played with `afplay` (no permission needed; banners still need Notifications allowed).
  Four are in use: permission, question, ready to try, getting long. `hands`, `stuck` and `alina`
  wait for the features that would trigger them.
- **The creature is the status light**: it hops when its session needs the person, bobs while it
  works, and sleeps otherwise.
- **Coach** (`coach.rs`): retyped instructions and apps with no `CLAUDE.md`, each with a button
  that starts the Claude session that writes it. No model call in the scan.
- **English only.** A config saved in Hebrew loads as English.

Not built yet, in the order planned: the virtual dev team in claude-infra (Checker and Saver
first), attaching to sessions started outside the app, the hardware and stuck alerts, the Coach's
card under the terminal, and Alina's merge queue.

## 2026-12-01 — "Needs you" sounds are the ready bell reversed

Dor asked for a distinctive sound when a session needs something: the regular "ready" phrase
played backwards. Permission and question both use it (`sounds/synth.py`, `REVERSED`); each still
has its own switch in Settings.

## 2026-12-05 — One terminal over Claude's agents; the rail is a view of `claude agents`

Each rail row was its own terminal, so a switch inside Claude (← in the agents view) left the
rail pointing at the wrong row, and screen-reading patches (v0.8.19, v0.8.20) only chase it.
Dor's call: the rail is a visual wrapper over Claude's own agents and the way to move between
them. Plan, as its own task:

1. **Start as agents.** New session = `claude --bg` with the same `--settings` (hooks, status
   line) and `--append-system-prompt`; Claude keeps them in the job's `respawnFlags`.
2. **Rail from `claude agents --json --all` only.** Rows keyed by `sessionId`; mood from the
   agent's state; app from its `cwd` (`agents.rs` already does both). Hooks stay for alerts.
3. **One pane.** It runs `claude attach <id>`; a row click ends that attach and starts the next
   (detaching never stops the agent). The status line's `--term` reports which conversation
   is shown, so ← inside Claude moves the selected row with no screen reading.
4. **Key everything by conversation**, not terminal: notes, Compact, Fresh start, memory meter,
   ⌘A, Summarize, Not today, unseen turns (`stores/terms.svelte.ts` becomes an agents store).
5. **Then** the session sidebar on top (design: https://claude.ai/artifact/QH1gCoUv4dveJDUFT5mM5U).

Sessions already open in their own terminals show as agents running elsewhere until restarted.

**2026-12-06 finding, after step 1 (v0.8.24):** a pane's `claude attach` reports to nobody which
agent it shows. It execs into `claude agents`, writes no `~/.claude/sessions/<pid>.json`, talks
only to the daemon's `control.sock`, and `claude agents --json` has no attached/viewer field.
A status line runs inside the agent with that agent's own `--term`, so it cannot name the pane
either. Step 3's "no screen reading" does not hold: ← inside Claude stays visible only on the
screen (`agentScreen.ts`). Step 1 already covers most of step 2: the rows for sessions started here
are their agents (mood from the agent through `terms.movedTo`, one row each). An agents-only
rail would drop shells and sessions that were open before 0.8.24.
Dor's call (2026-12-06): pause the rebuild; test 0.8.24 first and fix what it shows.

## 2026-12-06 — "Analyze with Claude" runs in the background and reports on the Coach screen

Alina: the analysis should happen in the background and post to the Optimize Claude tab, not open
as a chat. It now runs as a headless ask (`AskMode::Coach` in `crates/core/src/ask.rs`) in the
same shared-config folder: the window sends the whole prompt, the run may only read (plus `tail`,
`wc` and `gh pr list`) and leaves no session behind. The Coach store holds "Analyzing…" so it
survives a change of screen, and keeps the last report across restarts. Because the run cannot
execute `ow move add`, the report no longer files moves; its Top 3 names the app each step belongs
to instead, and the prompt no longer ends with a question.

## 2026-12-12 — Daily moves (the Today day-run) is gone

Alina's call: nobody planned days with it. The Today screen, the run (`days/<login>/` files,
`DayRun`, `suggest.rs`) and the "Whose day" switch are deleted. Project moves, presence and the
Hatchery standing stay; `Field.today` now carries only standing and who is on what. Old day files
stay in the data repo, unread.

## 2026-12-12 — Released only through Avocado Sync

Team rule: every installable app ships through Avocado Sync. `scripts/release.sh` (tar.gz on a
GitHub Release) is gone; `avocado.json` `build` runs `scripts/avocado-build.sh`. Avocado releases
carry no tar.gz, so the in-app updater stops finding updates; removing its green button waits for
an approved design. Next version must be above 0.8.40.

## 2026-12-12 — The update button stays and hands the install to Avocado Sync

Keep both (Alina): the green button finds Avocado releases (manifest asset) and runs `avosync
install outerwordy --restart`; Outerwordy no longer downloads or swaps its own bundle.
When GitHub's API is rate-limited the tag fallback still shows the button without checking the
manifest: old tags are never newer than the running app, so only a release still being
published can slip through, and then avosync's error shows in the usual toast.

## 2027-01-01 — Status layout on the Apps screen

Alina approved it next to the lanes, which stay as they are (`docs/design/status.html`). It answers
what both people kept asking in chat: what is new to try, what is stuck, what comes next. "What is
new" is the sentence in the release notes, so a merge message should say it in plain words. The
Alina/Dor filter goes by owner only: a project owned by the organisation shows under Both.
Reading what is on this Mac (`status_read`) is separate from asking GitHub (`status_refresh`), so the
layout can read again after every save, sync and focus without waiting for the network.
