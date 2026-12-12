#!/bin/bash
# Builds Outerwordy.app with the `ow` CLI inside it, for `avosync release` (avocado.json `build`).
# Avocado Sync runs this with `zsh -lc` from the repo root, so a login shell's PATH is all we can
# count on: nvm and cargo are loaded here rather than assumed. Versioning, packaging and
# publishing are Avocado Sync's job; this only leaves target/release/bundle/macos/Outerwordy.app.

# nvm.sh trips over `set -u`, so it is loaded before strict mode.
export NVM_DIR="${NVM_DIR:-$HOME/.nvm}"
[ -s "$NVM_DIR/nvm.sh" ] && . "$NVM_DIR/nvm.sh"
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
set -euo pipefail
cd "$(dirname "$0")/.."

fail() { echo "avocado-build: $1" >&2; exit 1; }
command -v cargo >/dev/null || fail "cargo is missing. Install Rust with rustup."
command -v pnpm >/dev/null || fail "pnpm is missing. Run: corepack enable (or brew install pnpm)."

APP="target/release/bundle/macos/Outerwordy.app"
# A bundle left from an earlier build must not pass for this one.
rm -rf "$APP"

cargo build --release -q -p ow
(cd apps/desktop && pnpm install --frozen-lockfile --silent && pnpm tauri build --bundles app)

[ -d "$APP" ] || fail "the build did not produce $APP."
# The app starts terminals through `ow`; it ships inside the bundle, then the bundle is re-sealed.
cp target/release/ow "$APP/Contents/MacOS/ow"
codesign --force --deep --sign - "$APP"
echo "built $APP"
