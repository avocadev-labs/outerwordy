# outerwordy/v1

One envelope for ChatGPT, Claude and the `ow` CLI. Paste it in the app (⌘V) or pipe it to
`ow paste`. Only `schema`, `op` and `project.id` are required; everything else is a patch.

```json
{
  "schema": "outerwordy/v1",
  "op": "upsert",
  "project": {
    "id": "cv-expander",
    "title": "CV expander",
    "oneLiner": "8-channel CV/gate expander for the Deluge",
    "domain": "electronics",
    "owner": "dorefraim-dev",
    "collaborators": ["Alina-sul"],
    "description": "Why, what, how far. A few paragraphs are fine.",
    "next": "Order the DAC and op-amps from Mouser",
    "waitingOn": "parts order",
    "decisions": [{ "date": "2026-11-12", "text": "MCP4728 over SPI DAC", "by": "chatgpt" }],
    "repo": "dorefraim-dev/cv-expander",
    "localPath": "~/projects/cv-expander",
    "resources": [{ "label": "Schematic", "url": "https://…" }, { "label": "KiCad files", "path": "~/hw/cv-expander" }],
    "tags": ["kicad", "deluge"],
    "effort": "weeks"
  }
}
```

- `op`: `upsert` or `archive` (drop from every screen, keep in history).
- `category`: optional free text, the group the project sits in on the Apps screen ("Elektron", "Web"). `null` clears it.
- `triedVersion`: the release someone confirmed with "It works" on the Status layout; that version stops being listed. `parkedPrs`: pull request numbers left for later with "Park it for later"; new numbers are added to the list, never replace it. Both are written by the app.
- `domain`: software | music | electronics | web | hardware | design | learning. Decides the creature's species and colour.
- `stage` may be sent as a hint: `now` sets `workedAt` to now and clears the block; `blocked` needs `waitingOn`; `ideas` clears block and pin; `shelf` sets `shelvedAt` to today. It is never stored.
- `op`: `upsert` merges, `archive` drops, `replace` stores the record exactly as given (the raw editor).
- Merge rules: scalars replace, `null` clears; `tags`, `resources` and `parkedPrs` union by value (`links` is accepted as an alias); `decisions` append, duplicates by date and text ignored; unknown fields are kept.
- An unknown `id` creates a project only when `title` and `domain` are present.
- `localPath` is this machine's folder for the project. It is never written to the shared record; `repo` is what tells another machine which clone is the project's.
- `id` is a lowercase slug and seeds the creature, so renaming `title` never changes the picture.

## Moves and notes

`project.moves` and `project.notes` ride in the same envelope but are never stored inside
`project.json`: each move is `projects/<id>/moves/<moveId>.json`, each note
`projects/<id>/notes/<noteId>.md`.

```json
{
  "schema": "outerwordy/v1",
  "op": "upsert",
  "project": {
    "id": "dorcula",
    "moves": [
      { "text": "Watch the drag-soldering video", "size": "S", "kind": "own", "before": "mabc1" },
      { "id": "mabc1", "state": "done" }
    ],
    "notes": [{ "kind": "idea", "title": "Per-voice swing amount" }]
  }
}
```

- A move with a known `id` is changed; without one it is added and needs `text`.
- `state`: `todo`, `doing`, `back` (started, come back to it), `done`. The app stamps who and when.
- `size`: `S`, `M`, `L` (10, 25, 50 XP). `kind`: `claude`, `own` (a person does it), `answer`.
- `before: <moveId>` places the move ahead of another; without it a new move goes last.
- `dropped: true` removes a move or a note from every list. The file stays.
- A note has `kind` (`idea`, `link`, `doc`), `title`, and optionally `url` and `body`.
- Starting or finishing a move sets the project's `workedAt`, which is what keeps it in Now.
- From the terminal: `ow moves <id>`, `ow move add|start|done|back|todo|drop`, `ow note`.
- A new move sent with `state: "done"` is history being written down (a first import, an
  assessment): it shows as finished, earns nobody XP and does not count as work on the project.

## Many projects in one file

Pasted text, or a file chosen in the Paste sheet or given to `ow paste`, may be a JSON list of
envelopes. Each is previewed and applied in order. The first-run card on Today copies the prompt
that makes ChatGPT write such a file from everything it remembers (`docs/FIRST-RUN.md`).

## Instructions to give ChatGPT

```
When we finish discussing a project, end your reply with one fenced json block in the
"outerwordy/v1" format. Use op "upsert". Always include project.id (lowercase slug I gave you,
or ask if unsure). Include only fields that changed in this conversation, plus "next" (one
sentence, an action, max 90 chars). If the project is blocked on something outside the code,
set waitingOn; if it is being worked on, set stage "now"; if it shipped, set stage "shelf".
New decisions go in "decisions" with today's date and by:"chatgpt". Never invent repo or
localPath. No prose after the block.
```

Hebrew mode appends: write `next`, `questions` and `decisions` in Hebrew; keep ids and enums English.

## ChatGPT is optional

Most of a project is read from the machine, not typed: the local repo gives branch, last commit,
commit count, README summary and a domain guess; `docs/PLAN.md` checkboxes and GitHub issues give
plan progress; Claude sessions and commits decide Now. `ow discover` (or the Found screen) lists
repos that are not projects yet; `ow add <path>` turns one into a project.

## From Claude Code

Claude can edit the data repo directly or run the CLI, with the app closed:

```
ow touch <id> --next "..."     # work happening now
ow wait <id> parts order       # block on something outside the code
ow paste < block.json          # same envelope as above
```
