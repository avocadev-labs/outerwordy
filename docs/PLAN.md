# Plan: Outerwordy, next version

Written 2026-11-21. Design reference: `docs/design-next.html` (open it in a browser; the same page
is published at https://claude.ai/artifact/RtGWBptiSGP4gGU9Rz9H2t). The prototype is the source of
truth for layout, wording and colour; this file is the source of truth for order and scope.

## Goal

Outerwordy becomes the place the day starts and the place work happens: a short daily run of
**moves** (to-dos) across a few picked projects, a real terminal for Claude sessions inside the
app, and progress that is visible and rewarding. It has to hold attention without becoming a list.

## What ships

1. **Moves.** A project has moves with a state (to do, doing, come back to, done), a size (S/M/L)
   and who took them. `next` becomes the first open move.
2. **Today.** Pick time and projects, get a run of 3, 5 or 7 moves. Start really starts: a Claude
   move opens its session and hands the move over; a move done by hand is only marked in progress
   and later answered with Finished or Not finished, come back.
3. **Project popup.** From any card: computed status, moves, and a notebook of ideas, links and docs.
4. **Project page.** Moves is the main tab. Session is the terminal with a collapsible moves sidebar.
5. **Switching projects.** From anywhere, without stopping any session (section below).
6. **Embedded terminal.** The real terminal, one or more per project. No chat interface is built.
7. **Session sync.** Needs you, working, idle, context size and a Compact button per session.
8. **Together.** Dor's presence on shared projects and a read-only view of each other's day.
9. **Hebrew by default,** and colour that means one thing everywhere (key in the design page).
10. **Tell Claude.** One line in the project popup and under the moves: an idea comes back as a
    proposed change to the moves that is applied or discarded, a question comes back as a short
    answer that can be saved to the notebook, and either can continue as a session (section below).

Out of scope here: a multi-turn chat window, a server or realtime channel, a phone app, the Tauri updater and
signing (already on the backlog, unchanged).

## Shared data: GitHub is the only transport

Decision: everything the two of us share is a file in the data repo (`outerwordy-data`), moved by
`git pull` and `git push` against GitHub. There is no server and no live connection. This is what
the app already does (`store.rs`: `pull --rebase --autostash`, then `push`); the work is making it
safe for two people editing at the same time and quiet in the history.

**Layout.** One small file per thing, so two people almost never touch the same file:

| What | Where in the data repo | Written by |
| --- | --- | --- |
| Project record | `projects/<id>/project.json` (unchanged) | either |
| A move | `projects/<id>/moves/<moveId>.json` | whoever adds or changes it |
| A note (idea, link) or doc | `projects/<id>/notes/<noteId>.md` with a small front matter | whoever saves it |
| Someone's run for a day | `days/<login>/<date>.json` | only that person |
| Presence | `presence/<login>.json` (exists; gains the move in progress) | only that person |

**Conflict rule.** Files owned by one person cannot conflict. For a move or `project.json` changed
by both between syncs: the app re-applies the local change on top of the pulled version through
the existing envelope merge (scalars replace, lists union), and for a single move the newer
`updatedAt` wins. A failed merge never loses the local write; it shows as a sync warning, as today.

**Timing.** Pull on window focus and every 60 seconds while focused. Commit and push are debounced
(one commit per burst of changes, about 5 seconds after the last one). So Dor sees a change of mine
within about a minute when both apps are open. That is the accepted latency.

**Derived, never stored.** Level, streak and XP per person come from `doneBy` and `doneAt` on
moves. Project stage stays derived as today.

**Stays on each Mac.** Terminal sessions, their output, context size, the link between a move and
a session id, and window state live in `~/Library/Application Support/outerwordy/`. Dor sees that
I am in a project and which move I am on, never my terminal.

## Switching between projects

Sessions run in detached host processes, so leaving a project never stops its terminal. Three ways
to switch, cheapest first:

- **Recent strip.** The project page header shows the last five projects as small creatures with a
  state dot (needs you, working). One click switches; the tab you were on in each is remembered.
- **Jump (⌘K).** The existing Jump, upgraded: recent first, then projects with a session that needs
  you, then the rest; shows stage and session state; Enter opens, ⌥Enter opens the popup.
- **Keys.** ⌃Tab and ⌃⇧Tab cycle recent projects; ⌘[ and ⌘] go back and forward through where you
  have been (Today, a project, Sessions), so a detour always has a way back.

The Sessions screen is the fourth way: it lists every open terminal and opens its project.

## Tell Claude

One input, one result card; not a chat. The bar sits at the end of each popup tab and under the
moves on the project page, because an idea or a question shows up while reading those.

- **Update the moves.** The app runs Claude once, headless, in the project folder, with the plan,
  the moves and the notebook as context, and asks for an `outerwordy/v1` envelope. The answer is
  shown with the existing preview (`preview_envelope`, as the paste sheet does): what is added,
  changed or reordered. Nothing is written until Apply.
- **Ask.** Same run, plain text back. The card offers Save to notebook (a doc under
  `projects/<id>/notes/`), Continue in a session, or Dismiss.
- **Continue in a session.** Resumes that same run in the terminal (`claude --resume`), so a quick
  question can grow into an investigation without retyping. Before milestone 2 it opens the
  external terminal.
- A run is local to the Mac and uses the Claude Code login already there. One run at a time per
  project; the bar shows it working and the app stays usable.

## Milestones and tasks

Each task is one focused change (roughly 150 to 400 lines) with its tests. Order inside a milestone
matters; milestones 1 and 2 can overlap once milestone 0 is done.

### 0 · Data and sync

- [x] 0.1 Split `model.rs` into a `model/` folder and add `Move`, `Note`, `DayRun` with serde tests
- [x] 0.2 Store: read and write moves, notes and day files in the layout above
- [x] 0.3 Envelope ops for moves and notes in `patch.rs`, so the one write path still holds; document them in `CONTRACT.md`
- [x] 0.4 `next` derives from the first open move; a project with only the old `next` string keeps working and converts on first edit
- [x] 0.5 Sync: debounce commit and push, pull on a 60 second timer while focused
- [x] 0.6 Sync: conflict handling (re-apply local envelope, newer `updatedAt` wins per move), tested with two clones of one bare repo
- [x] 0.7 `progress.rs`: XP, level and streak per login derived from moves, with half credit for come back to
- [x] 0.8 CLI: `ow move add|start|done|back` and `ow note add`, so Claude Code can write moves

### 1 · Today and moves (works with the external terminal)

- [x] 1.1 Tokens and primitives from the design page: colour-by-meaning tokens, tinted panel, pill, button variants, move row
- [x] 1.2 i18n keys for every new string in `en.ts` and `he.ts`; Hebrew is the default language for a new install
- [x] 1.3 `suggest.rs`: rank projects for today and give each its one-line reason (session waiting, close to done, gone quiet, PR waiting); pure, tested, no model call
- [x] 1.4 Today, planning: time presets, project cards with a pick tick, build the run, write the day file
- [x] 1.5 Today, the run: now card, trail, Start, Finished, come back, Not today, park an idea, today's creature
- [x] 1.6 Field: one board with four lanes replaces the four stage screens; rail becomes Today, Field, Sessions, Hatchery
- [x] 1.7 Project popup: overview (computed status), moves, notebook; an idea becomes a move in one click
- [x] 1.8 Project page: split `OpenProject.svelte` into a folder; Moves is the main tab; today's drawers move under Details
- [x] 1.9 Switching: recent strip, upgraded Jump, ⌃Tab and ⌘[ ⌘] history

### 1b · Tell Claude (after milestone 1; does not need the embedded terminal)

- [x] 1b.0 Spike: one headless Claude run from Rust in a project folder; confirm the flags for a single prompt, structured output and the session id needed to resume
- [x] 1b.1 `ask.rs`: build the context (plan, moves, notebook), run Claude once, return text or a parsed envelope; one run per project; tested against a fake binary
- [x] 1b.2 Tell Claude bar and result card: working state, proposal through the existing envelope preview with Apply and Discard, answer with Save to notebook
- [x] 1b.3 Place the bar in the popup tabs and under the moves; Continue in a session resumes the run in a terminal

### 2 · Embedded terminal

- [x] 2.0a The window tests itself: `OUTERWORDY_SELFTEST=<file>` starts a real shell, types a sum and finds the answer first in the channel's bytes and then drawn in the terminal pane (passed on the 0.4.0 build)
- [ ] 2.0 Try it by hand in the installed app: Claude Code inside the terminal pane (keys, resize, colours, the Hebrew window around it) and `/compact` from the Compact button. The self-test proves a shell end to end; nobody has yet watched Claude Code itself in the pane
- [x] 2.1 `crates/pty`: detached host process per session, unix socket, scrollback ring, attach, input, resize, hang up
- [x] 2.2 Tauri bridge: open, attach, write, resize, close, streaming output over a channel; local session registry
- [x] 2.3 `Terminal.svelte` (xterm.js and the fit addon, bundled) and the Session tab: session tabs, new shell, start panel, collapsible moves sidebar
- [x] 2.4 Start on a Claude move: start or resume `claude` in the project folder and write the move into it; keep the external terminal as a Settings fallback
- [x] 2.5 Sessions screen: every open terminal grouped by state, opens its project

### 3 · Session sync

- [x] 3.0 Spike: confirm the hook events and payloads, where context size can be read in the session transcript, and that writing `/compact` into the pty works
- [x] 3.1 `ow hook <event>`: read the hook payload, write the local session state; `ow hooks install` and `uninstall` add marked entries to Claude Code settings after showing the change
- [x] 3.2 State watcher to window event: needs you, working, idle on tabs, the Sessions screen, Today and the top bar
- [x] 3.2b One macOS notification when a session starts needing you while the window is in the background, and the session's state on Field cards and the recent strip (the notification itself has not been seen firing yet)
- [x] 3.3 Context number and Compact button per session; the buttons under the terminal that type a command, listed in config
- [x] 3.4 Claude's own to-do list beside the moves
- [x] 3.4b A move in hand says "Claude is done, take a look" when the session it was handed to ends its turn. It does not tick itself: only the person knows whether the result is good
- [x] 3.6 First run (`docs/FIRST-RUN.md`): a file of many envelopes imports in one go (Paste sheet file picker, `ow paste`), Assess makes Claude read a project's folder and propose its real status, Work on it now opens any project's session outside the day's run
- [x] 3.8 A person sees only the projects they own or collaborate on; scanning works on any Mac (home folder fallback, scan folders editable in Settings); first-run card on Today (found repos, ChatGPT prompt and import, assess all)
- [x] 3.7 A project's folder is per machine (`.local/paths.json`, git-ignored); each Mac links its own clones by repo or folder name
- [x] 3.5 Summarize and Explain under every Claude session: its latest message retold in a few lines in the app's language, with the one thing asked of the person set apart (`crates/core/src/digest.rs`, `ow digest`)

### 4 · Together

- [x] 4.1 Presence carries the move in progress; avatars and the here-now pill on cards, popup and project page
- [x] 4.2 The Me and Dor switch and the read-only day view, read from `days/<login>/`
- [x] 4.3 Hatchery: level, streak, the week as creatures, closest to hatching, the two of us
- [x] 4.4 Dor's first run: `ow init` checks, a short section in the README, a build he can install

### 5 · Leaner (Alina, 2026-12-12)

- [x] 5.1 Sessions rail keeps only the account panel and search; the title follows the conversation
  on screen, says "Claude's agents" on the list; no-app sessions get a grey stray creature
- [x] 5.2 Remove Daily moves entirely (the Today screen and day-run; project moves stay)
- [x] 5.3 Optimize Claude › Analyze turns findings into cards like the scan's, so "Optimize all"
  covers them; the full analysis moves under "More details"
- [x] 5.4 Sessions rail: a collapsible "PRs waiting for merge" section under the search, a card
  per project, Open and (approved only, asks first) Merge per PR
- [x] 5.5 The Notes tab follows the conversation on screen like the title (another session
  started here shows its notes; the agents list or an outside agent says there are none)

## Risks

- **Claude Code inside xterm in the Tauri webview.** crdash already runs this way in a WebKit
  window, which is the reason to believe it works. Spike 2.0 comes before any terminal code.
- **Context size and Compact.** Nothing reads context today, and both the transcript field and the
  `/compact` write are assumptions until spike 3.0.
- **Editing Claude Code settings for hooks.** It is the user's global config. Install shows the
  exact change first and removal is one command.
- **Commit noise in the data repo.** Debounce and the existing presence heartbeat rule keep it down;
  if the history still gets loud, squash presence commits on push.

## Defaults I chose; change any before its task starts

- Come back to gives half the XP now and the rest on Finished; the project's plan bar moves only on Finished.
- Progress source order becomes GitHub issues, then `docs/PLAN.md`, then moves, then the record.
- A day counts toward the streak with one finished move.
- Scanlines are dropped; pixel type stays for Latin labels and creatures.
- Reference for the pty host and hooks is crdash (`src/pty.rs`, `src/work.rs`), read for the
  pattern and written fresh here.
