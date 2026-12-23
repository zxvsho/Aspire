#!/usr/bin/env bash
# Every module next to this repository, the way check.sh checks the shell: no warnings, unit tests,
# i18n, every state rendered in both looks and every language, scripts parse.
# Usage: tools/check-modules.sh [aspire-files …]    the modules live in modules/ (or ASPIRE_MODULES_DIR)
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MODS="${ASPIRE_MODULES_DIR:-$ROOT/modules}"
# shellcheck source=/dev/null
[[ -f $MODS/env.sh ]] && . "$MODS/env.sh"
TMP="$(mktemp -d)"
LOCK_ORIG=""
cleanup() {
  if [[ -n $LOCK_ORIG && -f $TMP/Cargo.lock.bak ]]; then
    mv -f "$TMP/Cargo.lock.bak" "$LOCK_ORIG" 2>/dev/null || true
  fi
  rm -rf "$TMP"
}
trap cleanup EXIT INT TERM
fail=0
bad() { printf '\e[31m  ✗ %s\e[0m\n' "$1"; fail=1; }
ok() { printf '\e[32m  ✓ %s\e[0m\n' "$1"; }
# fast linker when available (mold → lld)
if [[ -z ${CARGO_ENCODED_RUSTFLAGS:-} ]]; then
  for _ld in mold lld; do
    if command -v "ld.$_ld" >/dev/null 2>&1 || command -v "$_ld" >/dev/null 2>&1; then
      if "${CC:-cc}" "-fuse-ld=$_ld" -Wl,--version -o /dev/null >/dev/null 2>&1; then
        export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-C link-arg=-fuse-ld=$_ld"
        break
      fi
    fi
  done
fi
[[ -z ${RUSTC_WRAPPER:-} ]] && command -v sccache >/dev/null 2>&1 && export RUSTC_WRAPPER=sccache
DEV="$ROOT/shell/target/release/aspire-dev"
[[ -x $DEV ]] || cargo build --release --locked -p aspire-dev --manifest-path "$ROOT/shell/Cargo.toml" || exit 1
printf '{"preset":"plain"}\n' >"$TMP/plain.json"
printf '{"preset":"aspire","palette":"ash"}\n' >"$TMP/pixel.json"
list=("$@")
# aspire-px and aspire-agents are checked with the shell (tools/check.sh): they live in shell/px and shell/agents
((${#list[@]})) || list=(aspire-files aspire-view aspire-play aspire-shot aspire-greet)
for m in "${list[@]}"; do
  d="$MODS/$m"
  [[ -d $d ]] || { bad "$m: no $d"; continue; }
  printf '\e[1m── %s\e[0m\n' "$m"
  LOCK_ORIG=""
  if [[ -f $d/Cargo.lock ]]; then
    cp -p "$d/Cargo.lock" "$TMP/Cargo.lock.bak"
    LOCK_ORIG="$d/Cargo.lock"
  fi
  if out="$(cd "$d" && cargo build --release --message-format short 2>&1)"; then
    if grep -q 'warning:' <<<"$out"; then
      grep 'warning:' <<<"$out" | grep -v 'generated [0-9]* warning' | head
      bad "warnings"
    else
      ok "build"
    fi
  else
    grep -E '^(error|.*: error)' <<<"$out" | head
    bad "build"
    if [[ -n $LOCK_ORIG ]]; then mv -f "$TMP/Cargo.lock.bak" "$LOCK_ORIG"; LOCK_ORIG=""; fi
    continue
  fi
  (cd "$d" && cargo test --release --quiet >"$TMP/test.log" 2>&1) && ok "tests" || { tail -20 "$TMP/test.log"; bad "tests"; }
  if [[ -n $LOCK_ORIG ]]; then mv -f "$TMP/Cargo.lock.bak" "$LOCK_ORIG"; LOCK_ORIG=""; fi
  for f in "$d"/*.sh; do
    [[ -f $f ]] || continue
    bash -n "$f" || bad "syntax: $f"
    if command -v shellcheck >/dev/null 2>&1; then
      shellcheck -S error "$f" || bad "shellcheck: $f"
    fi
  done
  "$DEV" check-i18n "$d/src" >/dev/null && ok "i18n" || { "$DEV" check-i18n "$d/src" | head; bad "i18n"; }
  exe="$d/target/release/$m"
  if true; then
    langs=(en ru pt-BR es de fr uk pl)
    s_pids=() s_tags=() s_fail=0
    for look in plain pixel; do
      for lang in "${langs[@]}"; do
        ASPIRE_STYLE="$TMP/$look.json" "$exe" shot --fit --lang "$lang" -o "$TMP/$m-$look-$lang" >"$TMP/shot-$m-$look-$lang.log" 2>&1 &
        s_pids+=("$!")
        s_tags+=("$look,$lang")
      done
    done
    for i in "${!s_pids[@]}"; do
      if ! wait "${s_pids[$i]}"; then
        tag="${s_tags[$i]}"
        tail -5 "$TMP/shot-$m-${tag/,/-}.log"
        bad "shot: ${tag/,/, }"
        s_fail=1
      fi
    done
    ((s_fail)) || ok "renders: plain and pixel, every language, every text fits"
  fi
  if [[ $m == aspire-greet ]]; then
    if "$exe" --version >/dev/null && "$exe" mango >"$TMP/$m-mango.conf"; then
      if command -v mango >/dev/null 2>&1; then
        mango -p -c "$TMP/$m-mango.conf" >/dev/null 2>&1 && ok "MangoWM config" || bad "MangoWM config"
      else
        ok "MangoWM config generated (parser unavailable)"
      fi
    else
      bad "CLI smoke"
    fi
  else
    h="$TMP/home-$m"
    mkdir -p "$h"
    box=(env -u XDG_DATA_HOME -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u ASPIRE_STYLE -u PREFIX HOME="$h")
    if "${box[@]}" "$exe" install </dev/null >/dev/null 2>&1 || [[ -e $h/.local/bin/$m ]]; then bad "install without a yes"; fi
    if "${box[@]}" "$exe" install --yes --all >/dev/null 2>&1 && [[ -x $h/.local/bin/$m ]] && "${box[@]}" "$exe" uninstall --yes >/dev/null 2>&1 && [[ ! -e $h/.local/bin/$m ]]; then ok "install, uninstall"; else bad "install, uninstall"; fi
  fi
done
echo
if ((fail)); then
  printf '\e[31mcheck-modules: FAILED\e[0m\n'
  exit 1
fi
printf '\e[32mcheck-modules: all good\e[0m\n'
