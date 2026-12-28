# Our integrated modules, each one only when chosen: Aspire Files (folders and file portal), Aspire View
# (pictures), Aspire Play (audio/video) and Aspire Shot (screenshots). Their .desktop files
# and the defaults for their MIME types; unchecked over an earlier install, an app goes again with
# its defaults (mimeapps.list keeps every other entry), Aspire Files with its portal and D-Bus files.
# The binaries themselves come from build.sh.
# shellcheck shell=bash

plan_apps() {
  if ! on shot && may_drop && app_here aspire-shot; then add "$(t "скриншоты: убрать Aspire Shot (не выбран)" "screenshots: remove Aspire Shot (not chosen)" "capturas: remover o Aspire Shot (não escolhido)")" drop_app aspire-shot; fi
  # Aspire Agents are part of the shell: their portal and D-Bus files go with it.
  on core && add "$(t "службы шелла: пароли, показ экрана, флешки" "the shell's services: passwords, screen sharing, drives" "serviços do shell: senhas, compartilhar a tela, pendrives")" do_agents
  if on files; then add "$(t "файлы: Aspire Files и диалог файлов" "files: Aspire Files and file dialogs" "arquivos: Aspire Files e diálogos")" do_files
  elif may_drop && app_here aspire-files; then add "$(t "файлы: убрать Aspire Files (не выбран)" "files: remove Aspire Files (not chosen)" "arquivos: remover Aspire Files (não escolhido)")" drop_files; fi
  if on view; then add "$(t "картинки: Aspire View" "images: Aspire View" "imagens: Aspire View")" do_view
  elif may_drop && app_here aspire-view; then add "$(t "картинки: убрать Aspire View (не выбран)" "images: remove Aspire View (not chosen)" "imagens: remover Aspire View (não escolhido)")" drop_app aspire-view; fi
  if on play; then add "$(t "плеер: Aspire Play" "player: Aspire Play" "player: Aspire Play")" do_play
  elif may_drop && app_here aspire-play; then add "$(t "плеер: убрать Aspire Play (не выбран)" "player: remove Aspire Play (not chosen)" "player: remover Aspire Play (não escolhido)")" drop_app aspire-play; fi
  if on loom; then add "$(t "LOOM: редактор палитры" "LOOM: palette editor" "LOOM: editor de paleta")" do_loom
  elif may_drop && app_here loom; then add "$(t "LOOM: убрать (не выбран)" "LOOM: remove (not chosen)" "LOOM: remover (não escolhido)")" drop_loom; fi
  return 0
}

# unticked modules go only when someone chose: a base install over an old one removes nothing
may_drop() { ((UPDATE || FULL || APPLY)); }
app_here() { [[ -e $BIN/$1 || -e ${XDG_DATA_HOME:-$HOME/.local/share}/applications/$1.desktop ]]; }
# the .desktop file and the default for its MimeType list
app_desktop() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}"
  # En una instalación limpia, ~/.config todavía no existe y xdg-mime no lo crea.
  mkdir -p "$CFG" "$data/applications"
  local src
  src="$(m_src "$1")" || return 1
  install -Dm644 "$src/config/$1.desktop" "$data/applications/$1.desktop" || return 1
  command -v xdg-mime >/dev/null || return 0
  local mimes=()
  IFS=';' read -ra mimes <<<"$(sed -n 's/^MimeType=//p' "$src/config/$1.desktop" | tr '\n' ';')"
  local clean=() m
  for m in "${mimes[@]}"; do [[ -n $m ]] && clean+=("$m"); done
  ((${#clean[@]})) && xdg-mime default "$1.desktop" "${clean[@]}"
}
# pictures open in Aspire View, video and music in Aspire Play
do_view() { app_desktop aspire-view; }
do_play() { app_desktop aspire-play; }
do_loom() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}" src
  src="$(m_src loom)" || return 1
  install -Dm755 "$src/scripts/install.sh" "$CACHE/install-loom.sh" 2>/dev/null || true
  install -Dm644 "$src/assets/loom.desktop" "$data/applications/loom.desktop" || return 1
  install -Dm755 "$src/assets/loom.svg" "$data/icons/hicolor/scalable/apps/loom.svg" 2>/dev/null || true
  install -Dm755 "$src/assets/loom-symbolic.svg" "$data/icons/hicolor/scalable/apps/loom-symbolic.svg" 2>/dev/null || true
  command -v update-desktop-database >/dev/null && update-desktop-database -q "$data/applications" 2>/dev/null || true
}
drop_loom() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}"
  rm -f -- "$BIN/loom" "$BIN/loom-gui" "$data/applications/loom.desktop" \
    "$data/icons/hicolor/scalable/apps/loom.svg" "$data/icons/hicolor/scalable/apps/loom-symbolic.svg"
  command -v update-desktop-database >/dev/null && update-desktop-database -q "$data/applications" 2>/dev/null || true
}
# an app that is no longer chosen: its binary, .desktop and the defaults pointing at it
drop_app() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}"
  rm -f -- "$BIN/$1" "$data/applications/$1.desktop" "$data/icons/hicolor/scalable/apps/$1.svg"
  mime_forget "$1.desktop"
}
# mimeapps.list without the given .desktop (xdg-mime default wrote it); other entries stay as they are
mime_forget() {
  local f="$CFG/mimeapps.list" tmp
  [[ -f $f ]] || return 0
  tmp="$f.aspire-new"
  awk -v app="$1" '
    /^\[/ || /^#/ || index($0, "=") == 0 { print; next }
    {
      eq = index($0, "=")
      n = split(substr($0, eq + 1), a, ";")
      out = ""; hit = 0
      for (i = 1; i <= n; i++) {
        if (a[i] == app) hit = 1
        else if (a[i] != "") out = out a[i] ";"
      }
      if (!hit) { print; next }
      if (out != "") print substr($0, 1, eq) out
    }
  ' "$f" >"$tmp" && { cmp -s "$tmp" "$f" && rm -f -- "$tmp" || mv -f -- "$tmp" "$f"; }
}

# MangoWM portal configuration follows the installed Aspire backends. User-owned files are not changed:
# the shell writes only files carrying its own header. Screen sharing and screenshots go to
# xdg-desktop-portal-wlr; only the file chooser follows Aspire Files.
portal_sync() {
  local before="" after=""
  before="$(cat "$CFG/xdg-desktop-portal/mango-portals.conf" 2>/dev/null)"
  [[ -x $BIN/aspire-shell ]] && "$BIN/aspire-shell" config portals
  after="$(cat "$CFG/xdg-desktop-portal/mango-portals.conf" 2>/dev/null)"
  [[ "$before" == "$after" ]] && return 0
  if ((SYSTEMD)) && systemctl --user is-active -q xdg-desktop-portal 2>/dev/null; then
    busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus ReloadConfig >/dev/null 2>&1
    systemctl --user restart xdg-desktop-portal
  fi
  return 0
}

# substitute @BIN@ safely without sed or bash 5.2+ patsub_replacement (&) hazards; quote for D-Bus Exec= if needed
put_service() { # src dst bin_path
  local content bin=$3
  shopt -u patsub_replacement 2>/dev/null || true
  if [[ $bin == *[' 	"\\']* ]]; then
    bin="${bin//\\/\\\\}"
    bin="\"${bin//\"/\\\"}\""
  fi
  content="$(<"$1")"
  mkdir -p "${2%/*}"
  printf '%s\n' "${content//@BIN@/$bin}" >"$2.new" && mv -f -- "$2.new" "$2"
}

# ── services: the polkit agent and automount process ────────────────────────
# Older builds also shipped a screen-share/global-shortcuts portal backend; MangoWM uses
# xdg-desktop-portal-wlr, so those legacy files are only cleaned up here.
do_agents() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}"
  if grep -q 'org.freedesktop.impl.portal.desktop.aspireagents' "$data/xdg-desktop-portal/portals/aspire-agents.portal" 2>/dev/null; then
    rm -f -- "$data/xdg-desktop-portal/portals/aspire-agents.portal"
  fi
  if grep -qF "$BIN/aspire-agents" "$data/dbus-1/services/org.freedesktop.impl.portal.desktop.aspireagents.service" 2>/dev/null; then
    rm -f -- "$data/dbus-1/services/org.freedesktop.impl.portal.desktop.aspireagents.service"
  fi
  # El servicio activo cambia al binario nuevo cuando queda libre; si está detenido, se inicia.
  ((RUNNING_WM)) && "$BIN/aspire-agents" --reload </dev/null >/dev/null 2>&1
  portal_sync
}
# ── files: Aspire Files as the folder handler and file chooser ───────────────
do_files() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}" src
  src="$(m_src aspire-files)" || return 1
  app_desktop aspire-files || return 1
  install -Dm644 "$src/config/aspire.portal" "$data/xdg-desktop-portal/portals/aspire.portal"
  put_service "$src/config/org.freedesktop.impl.portal.desktop.aspire.service" \
    "$data/dbus-1/services/org.freedesktop.impl.portal.desktop.aspire.service" "$BIN/aspire-files" || return 1
  # Acción «mostrar en la carpeta» de navegadores y otras aplicaciones: org.freedesktop.FileManager1.
  put_service "$src/config/org.freedesktop.FileManager1.service" \
    "$data/dbus-1/services/org.freedesktop.FileManager1.service" "$BIN/aspire-files" || return 1
  # Firefox and its forks pick the portal dialog only with this pref
  # profiles from profiles.ini too (they may live outside the browser folder)
  local prof
  while IFS= read -r prof; do
    [[ -f $prof/prefs.js ]] || continue
    grep -qs 'use-xdg-desktop-portal.file-picker' "$prof/user.js" ||
      printf '// Aspire: file dialogs through the Aspire Files portal\nuser_pref("widget.use-xdg-desktop-portal.file-picker", 1);\n' >>"$prof/user.js"
  done < <("$BIN/aspire-shell" recolor --profiles 2>/dev/null)
  # the backend left from the previous build moves to the new binary as soon as no screencast or
  # file dialog is open (a running stream is not cut), and is started when it is not running:
  # xdg-desktop-portal takes ScreenCast's source types from the live backend, without it OBS and
  # browsers see nothing to capture. Only in a live session or over a running backend: installed
  # from another desktop, it would take «show in folder» (FileManager1) there until logout
  if ((RUNNING_WM)) || pgrep -u "$(id -u)" -f 'aspire-files --portal$' >/dev/null; then
    "$BIN/aspire-files" --portal-reload </dev/null >/dev/null 2>&1
  fi
  portal_sync
}
# Aspire Files unchecked: its portal backend and D-Bus activation are removed.
drop_files() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}"
  pkill -u "$(id -u)" -f 'aspire-files --portal$' 2>/dev/null
  drop_app aspire-files
  rm -f -- "$data/xdg-desktop-portal/portals/aspire.portal" "$data/dbus-1/services/org.freedesktop.impl.portal.desktop.aspire.service" \
    "$data/dbus-1/services/org.freedesktop.FileManager1.service"
  portal_sync
}
