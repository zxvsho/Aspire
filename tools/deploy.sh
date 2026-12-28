#!/usr/bin/env bash
# Build aspire-shell and its services (aspire-agents) and swap them into the running session: ~/.local/bin,
# then restart the shell (the services move over as soon as they are idle).
# Refuses while a game (Steam/Proton, gamescope, Roblox through Sober, a .exe) or any fullscreen window has focus (the restart flashes the bar and
# panels); --force skips the game/fullscreen guard.
#   --modules       also build and install the modules next to this repository (modules/)
#   --modules-only  only the modules, the shell keeps running
# Usage: tools/deploy.sh [--force] [--modules | --modules-only]
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="$HOME/.local/bin/aspire-shell"
MODS="${ASPIRE_MODULES_DIR:-$ROOT/modules}"
FORCE=0 WITH_MODULES=0 ONLY_MODULES=0
for a in "$@"; do
  case $a in
    --force) FORCE=1 ;;
    --modules) WITH_MODULES=1 ;;
    --modules-only) WITH_MODULES=1 ONLY_MODULES=1 ;;
    *) echo "usage: tools/deploy.sh [--force] [--modules | --modules-only]" >&2; exit 2 ;;
  esac
done
# shellcheck source=/dev/null
[[ -f $MODS/env.sh ]] && . "$MODS/env.sh"

# a locked screen or focused game/fullscreen window: checked both before building and right before
# swapping binaries / restarting the shell (closes the TOCTOU window during cargo build)
check_busy() {
  ((ONLY_MODULES)) && return 0
  if [[ -e ${XDG_RUNTIME_DIR:-/run/user/$UID}/aspire-locked ]]; then
    echo "deploy: the screen is locked, not restarting the shell" >&2
    exit 3
  fi
  ((FORCE)) && return 0
  if [[ -n ${MANGO_INSTANCE_SIGNATURE:-} ]] && command -v mmsg >/dev/null; then
    local focus appid
    focus="$(mmsg get focusing-client 2>/dev/null || true)"
    appid="$(sed -nE 's/.*"appid":"([^"]*)".*/\1/p' <<<"$focus")"
    if grep -qiE '^(steam_app_[0-9]+|gamescope[^"]*|org\.vinegarhq\.Sober|.*\.exe)$' <<<"$appid" ||
      grep -qE '"is_(fake)?fullscreen":true' <<<"$focus"; then
      echo "deploy: a game / fullscreen window has focus, not restarting the shell (use --force)" >&2
      exit 3
    fi
  fi
}
check_busy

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
LOCK_ORIG="" LOCK_BAK=""
restore_lock() {
  if [[ -n $LOCK_ORIG && -f $LOCK_BAK ]]; then
    mv -f "$LOCK_BAK" "$LOCK_ORIG" 2>/dev/null || true
  fi
  rm -f "$LOCK_BAK"
}
trap restore_lock EXIT INT TERM
build_mod() {
  local d="$1"
  if [[ -f $d/Cargo.lock ]]; then
    LOCK_BAK="$(mktemp)"
    cp -p "$d/Cargo.lock" "$LOCK_BAK"
    LOCK_ORIG="$d/Cargo.lock"
  fi
  (cd "$d" && cargo build --release)
  if [[ -n $LOCK_ORIG ]]; then mv -f "$LOCK_BAK" "$LOCK_ORIG"; LOCK_ORIG=""; LOCK_BAK=""; fi
}

# a copy next to the target, then a rename: a running program keeps its old file, a full disk
# leaves the old binary in place instead of a cut one
put() {
  local name=$1 stage
  mkdir -p -- "$HOME/.local/bin"
  stage="$(mktemp "$HOME/.local/bin/.$name.new.XXXXXXXX")" || return 1
  if ! install -m755 -- "$ROOT/shell/target/release/$name" "$stage" || ! mv -fT -- "$stage" "$HOME/.local/bin/$name"; then
    rm -f -- "$stage"
    return 1
  fi
}
if ((WITH_MODULES)); then
  for m in aspire-files aspire-view aspire-play aspire-shot; do
    [[ -f $MODS/$m/Cargo.toml ]] || { echo "deploy: no $MODS/$m" >&2; exit 1; }
    build_mod "$MODS/$m"
    "$MODS/$m/target/release/$m" install --yes --all
  done
  # a running file dialog keeps its binary until it closes; D-Bus learns about new service files
  "$HOME/.local/bin/aspire-files" --portal-reload || true
  busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus ReloadConfig >/dev/null 2>&1 || true
fi
if ((ONLY_MODULES)); then
  echo "deploy: modules installed"
  exit 0
fi
cargo build --release --locked --workspace --manifest-path "$ROOT/shell/Cargo.toml"
# re-check right before swapping binaries and restarting: the screen could have locked or a game started during build
check_busy
put aspire-shell
ln -sfn aspire-shell "$HOME/.local/bin/aspire"
# the shell's services: the binary, its portal and D-Bus files (`install --yes --all` puts both)
"$ROOT/shell/target/release/aspire-agents" install --yes --all >/dev/null
# what runs now (`aspire update` compares against it); a dirty tree is marked as such
# Sin env.sh: de lo contrario, el registro guardaría una URL local en lugar de la URL real.
env -u GIT_CONFIG_COUNT -u GIT_CONFIG_KEY_0 -u GIT_CONFIG_VALUE_0 "$BIN" update stamp "$ROOT" || true
# alive = answers on its socket (not pgrep: `aspire update apply` is an aspire-shell process too)
# the new shell binds its socket anew: with an inode given, a ping counts only from another one
ino() { stat -c %i "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/aspire-shell.sock" 2>/dev/null || echo none; }
up() {
  local i old=${1:-}
  for i in $(seq 1 80); do
    sleep 0.1
    [[ -n $old && $(ino) == "$old" ]] && continue
    "$BIN" msg ping >/dev/null 2>&1 && return 0
  done
  return 1
}
started=0
check_busy
if "$BIN" msg ping >/dev/null 2>&1; then
  # exec of the new binary in place: same process, MangoWM's autostart loop stays
  old="$(ino)"
  "$BIN" msg restart >/dev/null 2>&1 || true
  up "$old" && started=1
fi
if ((!started)); then
  check_busy
fi
if ((!started)) && [[ -n ${MANGO_INSTANCE_SIGNATURE:-} ]] && command -v mmsg >/dev/null; then
  sh_bin="${BIN//\'/\'\\\'\'}"
  mmsg dispatch "spawn_shell,until '$sh_bin'; do sleep 1; done" >/dev/null || true
  up && started=1
fi
# after the shell: the old one held the polkit agent's place until it was replaced. A running service
# moves to the new binary as soon as no password window or screen share is open
"$HOME/.local/bin/aspire-agents" --reload || true
# these binaries did not come from the installer: the next update must not take them for its own
rm -rf "${XDG_STATE_HOME:-$HOME/.local/state}/aspire-shell/built"
# the shell itself: aspire-shell without arguments (CLI commands like `update apply` have them)
pid=""
for p in $(pgrep -u "$(id -u)" -x aspire-shell 2>/dev/null || true); do
  if [[ -r /proc/$p/cmdline ]]; then
    argv="$(tr '\0' '\n' <"/proc/$p/cmdline" 2>/dev/null || true)"
    [[ $argv == "$BIN" || $argv == "$BIN"$'\n'run ]] || continue
    pid=$p
    break
  fi
done
if ((started)) && [[ -n $pid ]]; then
  mem="$(awk '/^Pss:/{printf "%.1f MB PSS", $2/1024}' "/proc/$pid/smaps_rollup" 2>/dev/null || true)"
  if [[ -z $mem ]]; then
    rss="$(awk '/^VmRSS:/{print $2}' "/proc/$pid/status" 2>/dev/null || true)"
    mem="${rss:+$((rss / 1024)) MB RSS}"
  fi
  echo "deploy: aspire-shell $("$BIN" --version | cut -d' ' -f2) running, pid $pid${mem:+, $mem}"
else
  echo "deploy: installed to $BIN (no Wayland session, not started)"
fi
