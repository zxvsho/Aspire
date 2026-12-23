#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf -- "$TMP"' EXIT
BIN="$TMP/bin"
KITTY_CALLED="$TMP/kitty-called"
export KITTY_CALLED
mkdir -p "$BIN"
printf '%s\n' '#!/usr/bin/env bash' 'if [[ ${1:-} == recolor && ${2:-} == --kitty ]]; then : >"$KITTY_CALLED"; exit 1; fi' 'exit 0' >"$BIN/aspire-shell"
chmod +x "$BIN/aspire-shell"

# shellcheck source=/dev/null
. "$ROOT/installer/desktop.sh"
restyle_json() { return 0; }
t_on() { [[ $1 == kitty ]]; }

if ! do_refresh; then
  printf 'do_refresh aborted on an optional Kitty recoloring error\n' >&2
  exit 1
fi
[[ -f $KITTY_CALLED ]] || { printf 'do_refresh did not try Kitty recoloring\n' >&2; exit 1; }

rm -f -- "$KITTY_CALLED"
t_on() { return 1; }
if ! do_refresh; then
  printf 'do_refresh aborted while Kitty recoloring was disabled\n' >&2
  exit 1
fi
[[ ! -e $KITTY_CALLED ]] || { printf 'do_refresh tried to recolor disabled Kitty\n' >&2; exit 1; }