#!/usr/bin/env bash
# One command before every commit: clippy (-D warnings), release build, crate versions, i18n
# (static + every panel rendered in all 8 languages + MangoWM mode), English docs, unit tests,
# shell syntax/shellcheck, MangoWM config validation, CLI smoke tests, installer dry runs.
# Touches nothing outside the repo and a temp dir. Usage: tools/check.sh [--fast]
#   --fast  skip the installer dry run matrix
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
FAST=0
[[ ${1:-} == --fast ]] && FAST=1
fail=0
step() { printf '\e[1m── %s\e[0m\n' "$1"; }
bad() { printf '\e[31m✗ %s\e[0m\n' "$1"; fail=1; }
ok() { printf '\e[32m✓ %s\e[0m\n' "$1"; }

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

step "clippy (-D warnings)"
if cargo clippy --locked --workspace --all-targets --manifest-path "$ROOT/shell/Cargo.toml" -- -D warnings >"$TMP/clippy.log" 2>&1; then
  ok "clippy"
else
  grep -E '^(error|warning|  -->)' "$TMP/clippy.log" | head -30
  bad "clippy failed"
fi

step "build (release, warnings are errors)"
out="$(cargo build --release --locked --workspace --message-format short --manifest-path "$ROOT/shell/Cargo.toml" 2>&1)"
if [[ $? -ne 0 ]]; then
  printf '%s\n' "$out" | grep -E '^(error|.*: error)' | head -20
  bad "build failed"
elif grep -q 'warning:' <<<"$out"; then
  grep 'warning:' <<<"$out" | grep -v 'generated [0-9]* warning' | head -20
  bad "build has warnings"
else
  ok "build"
fi
BIN="$ROOT/shell/target/release/aspire-shell"

step "versions"
want="$(cat "$ROOT/VERSION")"
vbad=0
for f in "$ROOT"/shell/Cargo.toml "$ROOT"/shell/*/Cargo.toml; do
  [[ -f $f ]] || continue
  # aspire-px keeps its own version so the shared drawing crate can evolve (see shell/px/Cargo.toml)
  [[ $f == */shell/px/Cargo.toml ]] && continue
  v="$(sed -n '0,/^version = "\(.*\)"/s//\1/p' "$f")"
  [[ $v == "$want" ]] || { echo "${f#"$ROOT"/}: $v, VERSION: $want"; vbad=1; }
done
((vbad)) && bad "crate versions differ from VERSION (bump every crate together)" || ok "every crate is $want"

step "i18n & offscreen renders"
DEV="$ROOT/shell/target/release/aspire-dev"
"$DEV" check-i18n || bad "static i18n"
# Public Markdown files: English prose, links, anchors
"$DEV" check-docs && ok "docs: English and local links" || bad "docs (aspire-dev check-docs)"
# every language in parallel: --fit checks layout overflow, and --lang en / pt-BR also fail on untranslated text
langs=(ru en pt-BR es de fr uk pl)
if [[ -x $BIN ]]; then
  pids=()
  for lang in "${langs[@]}"; do
    "$BIN" shot --defaults --fit --lang "$lang" -o "$TMP/$lang" >"$TMP/fit-$lang.log" 2>&1 &
    pids+=("$!")
  done
  # also verify the compositor-specific interface in the supported MangoWM session
  env MANGO_INSTANCE_SIGNATURE=/tmp/mango-qa.sock WAYLAND_DISPLAY=wayland-qa "$BIN" shot --defaults --fit --lang en -o "$TMP/mango-en" >"$TMP/fit-mango.log" 2>&1 &
  mango_pid=$!
  fit=0
  for i in "${!langs[@]}"; do
    lang="${langs[$i]}"
    if ! wait "${pids[$i]}"; then
      echo "[$lang]"
      grep -E "layout:|untranslated" "$TMP/fit-$lang.log" | head -10
      fit=1
    fi
  done
  if ! wait "$mango_pid"; then
    echo "[mango-en]"
    grep -E "layout:|untranslated" "$TMP/fit-mango.log" | head -10
    fit=1
  fi
  ((fit)) && bad "aspire-shell shot --fit (untranslated text or layout overflow)" || ok "aspire-shell shot --fit: all 8 languages + MangoWM UI"
else
  bad "aspire-shell binary missing"
fi
# the services' windows (aspire-agents): both looks, all eight languages in parallel
AG="$ROOT/shell/target/release/aspire-agents"
printf '{"preset":"plain"}\n' >"$TMP/plain.json"
printf '{"preset":"aspire","palette":"ash"}\n' >"$TMP/pixel.json"
ag=0
if [[ -x $AG ]]; then
  ag_pids=() ag_tags=()
  for look in plain pixel; do
    for lang in "${langs[@]}"; do
      ASPIRE_STYLE="$TMP/$look.json" "$AG" shot --lang "$lang" -o "$TMP/ag-$look-$lang" >"$TMP/ag-$look-$lang.log" 2>&1 &
      ag_pids+=("$!")
      ag_tags+=("$look-$lang")
    done
  done
  for i in "${!ag_pids[@]}"; do
    if ! wait "${ag_pids[$i]}"; then
      tail -5 "$TMP/ag-${ag_tags[$i]}.log"
      ag=1
    fi
  done
  ((ag)) && bad "aspire-agents shot" || ok "aspire-agents shot: plain and pixel, every language"
else
  bad "aspire-agents binary missing"
fi

step "unit tests"
cargo test --release --locked --workspace --quiet --manifest-path "$ROOT/shell/Cargo.toml" >"$TMP/test.log" 2>&1 && ok "cargo test" || { tail -20 "$TMP/test.log"; bad "cargo test"; }
cargo test --release --locked --quiet --manifest-path "$ROOT/modules/aspire-greet/Cargo.toml" >"$TMP/greet-test.log" 2>&1 && ok "aspire-greet tests" || { tail -20 "$TMP/greet-test.log"; bad "aspire-greet tests"; }
# a package manager's build (Nix, distro packages): the updater is off (docs/PACKAGING.md)
cargo test --release --locked -p aspire-shell --features package-managed --quiet --manifest-path "$ROOT/shell/Cargo.toml" package_manager_owns_updates >"$TMP/managed.log" 2>&1 && ok "cargo test (package-managed)" || { tail -20 "$TMP/managed.log"; bad "cargo test --features package-managed"; }

step "installer: optional Kitty recoloring"
bash "$ROOT/tools/test-installer-refresh.sh" && ok "app installation survives Kitty recoloring errors" || bad "installer failed on optional Kitty recoloring"

step "scripts"
shopt -s nullglob
scripts=("$ROOT"/install.sh "$ROOT"/installer/*.sh "$ROOT"/installer/lang/*.sh "$ROOT"/tools/*.sh "$ROOT"/packaging/*.sh)
shopt -u nullglob
for f in "${scripts[@]}"; do
  bash -n "$f" || bad "syntax: ${f#"$ROOT"/}"
done
if command -v shellcheck >/dev/null; then
  shellcheck -S error -x "${scripts[@]}" || bad "shellcheck"
  ok "scripts parsed + shellcheck"
else
  ok "scripts parsed (shellcheck not installed)"
fi

# checks of a local checkout that are not part of the repository
if [[ -x $ROOT/tools/check.local.sh ]]; then
  step "local"
  "$ROOT/tools/check.local.sh" || bad "tools/check.local.sh"
fi

step "compositor configs & CLI smoke"
box_base=(env -u DBUS_SESSION_BUS_ADDRESS MANGO_INSTANCE_SIGNATURE= XDG_CONFIG_HOME= XDG_STATE_HOME= XDG_CACHE_HOME= XDG_DATA_HOME= WAYLAND_DISPLAY=)
# CLI smoke checks in a clean home
ch="$TMP/cli-home"
mkdir -p "$ch"
if "${box_base[@]}" HOME="$ch" XDG_RUNTIME_DIR="$ch" "$BIN" --version >/dev/null \
  && "${box_base[@]}" HOME="$ch" XDG_RUNTIME_DIR="$ch" "$BIN" help >/dev/null \
  && "${box_base[@]}" HOME="$ch" XDG_RUNTIME_DIR="$ch" "$BIN" config check >/dev/null \
  && "${box_base[@]}" HOME="$ch" XDG_RUNTIME_DIR="$ch" "$BIN" binds print >/dev/null; then
  ok "CLI smoke (version, help, config check, binds print)"
else
  bad "CLI smoke tests failed"
fi

# MangoWM config validation
if command -v mango >/dev/null; then
  if mango -p -c "$ROOT/config/mango/config.toml" >/dev/null 2>&1; then
    ok "MangoWM: repository config validates"
  else
    bad "MangoWM: repository config does not validate"
  fi
else
  echo "mango not installed, skipped"
fi

if ((!FAST)); then
  step "installer dry run (throwaway HOME)"
  mkdir -p "$TMP/home"
  dry_run() {
    local label="$1"; shift
    if env -u DBUS_SESSION_BUS_ADDRESS HOME="$TMP/home" MANGO_INSTANCE_SIGNATURE='' \
      XDG_CONFIG_HOME='' XDG_CACHE_HOME='' XDG_STATE_HOME='' XDG_DATA_HOME='' \
      timeout 60 "$ROOT/install.sh" --yes --dry-run --no-anim --lang en "$@" >"$TMP/dry.log" 2>&1; then
      ok "install.sh --dry-run $label"
    else
      tail -20 "$TMP/dry.log"
      bad "install.sh --dry-run $label"
    fi
  }
  dry_run "--no-sudo" --no-sudo
  dry_run "default"
  dry_run "--update" --update
  dry_run "--full" --full
  dry_run "--apply files shot" --apply "files shot"
  dry_run "--apply extras" --apply extras
  dry_run "--extras" --extras
  dry_run "--apply all modules" --apply "files view play shot login"
  dry_run "--lang pt-BR --no-sudo" --lang pt-BR --no-sudo
  dry_run "--lang de --full" --lang de --full
fi

echo
if ((fail)); then
  printf '\e[31mcheck: FAILED\e[0m\n'
  exit 1
fi
printf '\e[32mcheck: all good\e[0m\n'
