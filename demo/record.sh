#!/usr/bin/env bash
# Records the README's screenshots (docs/images/{dark,light}/) and demo GIF (docs/images/demo.gif)
# with VHS, against a stand-in Domino's that replays the responses in tests/fixtures/dominos/, so
# the recordings are the same every time and nothing can be ordered. pizza has no colour themes of
# its own: it draws in the terminal's colours, so each set is recorded in a VHS terminal with a
# dark or a light scheme. Needs vhs and ffmpeg; see demo/README.md.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
out="$root/docs/images"
tmp=$(mktemp -d)
address=127.0.0.1:8765

cargo build --release --locked --quiet
cargo build --release --locked --quiet --example demo_server
"$root/target/release/examples/demo_server" "$address" > "$tmp/server.log" &
server=$!
trap 'kill "$server" 2>/dev/null; wait "$server" 2>/dev/null; rm -rf "$tmp"' EXIT
for _ in $(seq 50); do
  [ -s "$tmp/server.log" ] && break
  kill -0 "$server" 2>/dev/null || { echo "the stand-in server didn't start" >&2; exit 1; }
  sleep 0.1
done
[ -s "$tmp/server.log" ] || { echo "the stand-in server didn't start" >&2; exit 1; }

# Only the stand-in and the demo config: nothing from the recording machine's own settings.
while IFS= read -r name; do unset "$name"; done < <(env | sed -n 's/^\(PIZZA_[A-Z_]*\)=.*/\1/p')
export PATH="$root/target/release:$PATH"
export PIZZA_API_URL="http://$address" PIZZA_CONFIG="$root/demo/config.toml"

# record TAPE SET TERMINAL_SCHEME: SET is dark or light, the folder the screenshots go in;
# TERMINAL_SCHEME is the VHS terminal's colour scheme.
record() {
  local tape="$tmp/$1-$2.tape"
  sed -e "s|@OUT@|$out|g" -e "s|@TMP@|$tmp|g" -e "s|@SET@|$2|g" -e "s|@SCHEME@|$3|g" \
    "demo/$1.tape" > "$tape"
  mkdir -p "$out/$2"
  echo "recording $1 ($2)"
  vhs --quiet "$tape"
}

record screenshots dark "Catppuccin Mocha"
record screenshots light "Catppuccin Latte"
record cart dark "Catppuccin Mocha"
record cart light "Catppuccin Latte"
record demo dark "Catppuccin Mocha"
