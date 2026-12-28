#!/usr/bin/env bash
# Reproducción completa de los colores de Aspire Shell con HOME temporal:
# crea un HOME aislado, escribe shell.json (preset aspire), copia opcionalmente
# una palette.json (ruta como primer argumento) y ejecuta `aspire-shell recolor`.
# Luego imprime los artefactos generados: htoprc, kitty, foot, alacritty,
# ghostty, Oh My Posh y yazi. No lee ni toca el ~/.config real.
# Uso: tools/repro-colors.sh [ruta-palette.json]
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${ASPIRE_SHELL_BIN:-}"
if [[ -z $BIN ]]; then
  for c in "$ROOT/shell/target/debug/aspire-shell" "$HOME/.local/bin/aspire-shell"; do
    if [[ -x $c ]]; then BIN="$c"; break; fi
  done
fi
if [[ -z $BIN ]]; then
  echo "repro-colors: falta el binario aspire-shell (o define ASPIRE_SHELL_BIN)" >&2
  exit 1
fi
T="$(mktemp -d "${TMPDIR:-/tmp/opencode}/repro-colors.XXXXXX")"
HOME_DIR="$T/home"
mkdir -p "$HOME_DIR/.config/aspire-shell" "$HOME_DIR/.local/state/aspire-shell"
printf '{"preset":"aspire"}\n' >"$HOME_DIR/.config/aspire-shell/shell.json"
if (($# >= 1)); then
  cp -- "$1" "$HOME_DIR/.local/state/aspire-shell/palette.json"
fi
HOME="$HOME_DIR" \
XDG_CONFIG_HOME="$HOME_DIR/.config" \
XDG_STATE_HOME="$HOME_DIR/.local/state" \
XDG_DATA_HOME="$HOME_DIR/.local/share" \
XDG_CACHE_HOME="$HOME_DIR/.cache" \
"$BIN" recolor >"$T/recolor.log" 2>&1
if [[ -s $T/recolor.log ]]; then
  sed 's/^/recolor: /' "$T/recolor.log"
fi
printf 'HOME temporal: %s\n' "$HOME_DIR"
show() {
  local path="$1"
  if [[ -f $path ]]; then
    printf '\n── %s ──\n' "$path"
    sed 's/^/  /' "$path"
  else
    printf '\n── %s (no existe) ──\n' "$path"
  fi
}
show "$HOME_DIR/.config/htop/htoprc"
show "$HOME_DIR/.config/kitty/aspire-colors.conf"
show "$HOME_DIR/.config/foot/aspire-colors.ini"
show "$HOME_DIR/.config/alacritty/aspire-shell.toml"
show "$HOME_DIR/.config/ghostty/themes/aspire-shell"
show "$HOME_DIR/.config/ohmyposh/aspire-dinamico.omp.json"
show "$HOME_DIR/.config/yazi/theme.toml"
