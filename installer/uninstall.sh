# ./install.sh --uninstall removes Aspire-owned binaries and integrations; user settings remain.
# shellcheck shell=bash

# symlink-safe filter: write transformed content without replacing a symlink with a regular file
_edit_safe() { # file awk_or_sed_args...
  local f=$1 tmp
  shift
  [[ -f $f ]] || return 0
  tmp="$(mktemp "${f%/*}/.aspire-edit.XXXXXX")" || return 1
  if "$@" "$f" >"$tmp"; then
    if cmp -s "$tmp" "$f"; then
      rm -f -- "$tmp"
    elif [[ -L $f ]]; then
      cat "$tmp" >"$f" && rm -f -- "$tmp"
    else
      mv -f -- "$tmp" "$f"
    fi
  else
    rm -f -- "$tmp"
    return 1
  fi
}

_has_header() { # file exact_header [old_header...]
  local file=$1 first marker
  shift
  [[ -f $file && ! -L $file ]] || return 1
  IFS= read -r first <"$file" || [[ -n $first ]] || return 1
  for marker do
    [[ ${first%$'\r'} == "$marker" ]] && return 0
  done
  return 1
}

_drop_owned() {
  if _has_header "$@"; then rm -f -- "$1"; fi
}

uninstall() {
  printf '\e[H\e[J'
  banner 1
  say "$(t "удаляю Aspire Shell" "removing Aspire Shell" "removendo Aspire Shell")"
  if ((DRY)); then
    note "$(t "--dry-run: отключение интеграций Aspire, откат её тем, удаление бинарей и кэша; пользовательские настройки остаются" "--dry-run: disconnect Aspire integrations, revert its themes, remove its binaries and cache; user settings remain" "--dry-run: desconectar integrações Aspire, reverter seus temas e remover binários e cache; configurações do usuário ficam")"
    exit 0
  fi
  # refuse while the lock screen is active
  if ((!FORCE)) && [[ -f ${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/aspire-locked ]]; then
    warn "$(t "экран заблокирован — не удаляю (используй --force)" "the screen is locked: refusing to uninstall (use --force)" "a tela está bloqueada: não vou desinstalar (use --force)")"
    exit 3
  fi
  if ((!YES)); then
    printf '  %s%s%s %s[%s]%s ' "$T" "$(t "Удалить Aspire Shell? Настройки и конфигурация Mango останутся." "Remove Aspire Shell? User settings and MangoWM configuration will remain." "Remover o Aspire Shell? As configurações do usuário e do MangoWM serão preservadas.")" "$R" "$F" "$(t "y — да, enter — нет" "y yes, enter no" "y sim, enter não")" "$R"
    local a
    read -r a || a=n
    [[ $a =~ ^[yYдД] ]] || bye
  fi
  # acquire the same update.lock as Aspire Shell so uninstall and update never race
  mkdir -p "$CACHE"
  local lock_fd=""
  if command -v flock >/dev/null 2>&1; then
    exec {lock_fd}>"$CACHE/update.lock"
    if ! flock -n "$lock_fd"; then
      warn "$(t "сейчас идёт обновление Aspire Shell — дождись его и повтори" "an Aspire Shell update is running: wait for it to finish and try again" "uma atualização do Aspire Shell está em andamento: aguarde terminar e tente de novo")"
      exit 1
    fi
  fi
  local aspire_bin=""
  if [[ -x $BIN/aspire-shell ]]; then
    aspire_bin="$BIN/aspire-shell"
  else
    aspire_bin="$(command -v aspire-shell 2>/dev/null || true)"
  fi
  restore_zsh_login || warn "Could not restore the previous login shell; see the installer state before removing it"
  restore_zsh_config
  restore_omp
  uninstall_login || warn "Could not restore the previous login manager; check the system login configuration"
  # Remove only Aspire-owned compositor snippets; never delete the user's compositor configuration.
  if [[ -n $aspire_bin ]]; then
    # Revierte los cambios de recoloración correspondientes (gsettings, cursores, KDE/Qt, GTK, Kitty, Foot, btop, cava, Starship, MangoHud y Firefox).
    "$aspire_bin" recolor --revert
  fi
  # Quita los fragmentos que Aspire añade a MangoWM, sin tocar el resto del usuario.
  if [[ -f $CFG/mango/config.toml ]]; then
    _edit_safe "$CFG/mango/config.toml" sed -E '/\.\/aspire-(shell|rule)\.toml/d'
  fi
  rm -f -- "$CFG/mango/aspire-shell.toml" "$CFG/mango/aspire-rule.toml"
  local me_uid
  me_uid="$(id -u)"
  if pgrep -u "$me_uid" -x aspire-shell >/dev/null 2>&1 && [[ -n $aspire_bin ]]; then
    "$aspire_bin" msg quit 2>/dev/null
  fi
  rm -f -- "$BIN/aspire-shell" "$BIN/aspire" "$STATE/install.json" "$STATE/no-monocraft" "$STATE/update.json" "$STATE/update-keys" \
    "$CFG/environment.d/60-aspire-path.conf" "$CFG/fontconfig/conf.d/50-aspire-pixel.conf"
  if [[ -f $BIN/aspire-fastfetch ]] && grep -q '^# ASPIRE: user-config Fastfetch launcher$' "$BIN/aspire-fastfetch"; then rm -f -- "$BIN/aspire-fastfetch"; fi
  local data="${XDG_DATA_HOME:-$HOME/.local/share}"
  pkill -u "$me_uid" -f 'aspire-files --portal' 2>/dev/null
  pkill -u "$me_uid" -x aspire-agents 2>/dev/null
  rm -f -- "$BIN/aspire-shot" "$BIN/aspire-agents" \
    "$data/xdg-desktop-portal/portals/aspire-agents.portal" "$data/dbus-1/services/org.freedesktop.impl.portal.desktop.aspireagents.service" \
    "$STATE/first-run" "$STATE/source"
  # Aspire's separate update checkout is not user data; leave all Yami and compositor configurations alone.
  rm -rf -- "$data/aspire-shell/src" "$HOME/.local/lib/aspire-shell/prev"
  rm -f -- "$BIN/aspire-files" "$BIN/aspire-view" "$BIN/aspire-play" "$data/applications/aspire-files.desktop" "$data/applications/aspire-view.desktop" "$data/applications/aspire-play.desktop" \
    "$data/xdg-desktop-portal/portals/aspire.portal" "$data/dbus-1/services/org.freedesktop.impl.portal.desktop.aspire.service"
  if [[ -f $data/dbus-1/services/org.freedesktop.FileManager1.service ]] && grep -qF "$BIN/aspire-files" "$data/dbus-1/services/org.freedesktop.FileManager1.service"; then
    rm -f -- "$data/dbus-1/services/org.freedesktop.FileManager1.service"
  fi
  # remove Aspire runtime state; preserve all Yami data and MangoWM configuration.
  rm -f -- "$STATE/packages-needed" "$STATE/components-known" "$STATE/settings-newer.json" "$STATE/theme.py" "$STATE/restyle.json" "$STATE/templates.json" \
    "$STATE/palette.json" "$STATE/wallpaper.png" "$STATE/wallpaper.tmp.png" "$STATE/session.json" "$STATE/stacking" "$STATE/login-wall.key" "$STATE/gsettings.orig"
  rm -rf -- "$STATE/built" "$STATE/snapshots" "$STATE/pam"
  mime_forget aspire-files.desktop
  mime_forget aspire-view.desktop
  mime_forget aspire-play.desktop
  # the build cache (gigabytes); don't remove source checkouts or work owned by another compositor
  rm -rf -- "$CACHE/target" "$CACHE/update.log" "$CACHE/prebuilt" "$CACHE/prebuilt-dl" "$CACHE/missing-packages" "$CACHE/packages-stale" "$CACHE/step-tail.pid" "$CACHE/snapshot-now"
  fc-cache -f >/dev/null 2>&1
  command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q "$data/applications" 2>/dev/null || true
  command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f "$data/icons/hicolor" 2>/dev/null || true
  # reload D-Bus session config on both systemd and non-systemd distros
  busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus ReloadConfig >/dev/null 2>&1 || true
  if ((SYSTEMD)); then
    systemctl --user daemon-reload 2>/dev/null
    if systemctl --user is-active -q xdg-desktop-portal 2>/dev/null; then
      systemctl --user restart xdg-desktop-portal 2>/dev/null
    fi
  fi
  rm -f -- "$LOG" "$MISSING_F"
  # Keep the lock file: unlinking it would let a later update lock a different inode.
  [[ -n $lock_fd ]] && exec {lock_fd}>&-
  rmdir "$CACHE" 2>/dev/null || true
  say "$(t "готово. пользовательские настройки Aspire остались в" "done. user settings are kept in" "concluído. as configurações do usuário foram preservadas em") $CFG/aspire-shell"
  exit 0
}
