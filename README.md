# Outerwordy

A quiet field of small creatures. Each one is a project. You stand in front of one at a time,
see the next move, and step into the terminal.

- **Now · Blocked · Ideas · Shelf**, one screen each. Now and Ideas sort themselves from your
  Claude sessions and touches; you only ever set "waiting on" and "shipped".
- **Creatures** grow from the project id, species by domain, revealed one block per closed issue.
- **Paste** an `outerwordy/v1` block from ChatGPT or Claude, see the diff, apply. See
  `docs/CONTRACT.md`.
- **Continue in terminal** reopens the latest Claude Code session for the project.
- English, dark and light.

## Install

On an Apple Silicon Mac with the GitHub CLI logged in (`brew install gh && gh auth login`):

```sh
bash ~/Downloads/install-outerwordy.sh
```

`install-outerwordy.sh` lives in `scripts/`. It accepts the invitations to the two private repos,
installs the newest release into Applications, links the `ow` command, clones the shared data to
`~/outerwordy-data` and opens the app. Updates after that come through Avocado Sync. It downloads
the old `Outerwordy-macos-arm64.tar.gz` asset, so it works only while v0.8.40 is the latest
release; after that, install the app with Avocado Sync and run the script's data steps by hand.

Sessions inside the app need [Claude Code](https://claude.com/claude-code) installed and logged in.

## Work on it

```sh
cargo build -p ow                                  # the helper the app starts terminals with
cd apps/desktop && pnpm install && pnpm tauri dev  # the app, against your real data
cd apps/desktop && pnpm dev                        # the interface alone in a browser, on sample data
```

Outerwordy is released and updated only through Avocado Sync: `avosync release . --version X.Y.Z`
builds it with `scripts/avocado-build.sh` (see `avocado.json`).
The plan and what is left are in `docs/PLAN.md`.
