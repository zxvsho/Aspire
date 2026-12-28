# The steps that put the desktop into the home folder: the fonts, compositor config, the palette and what is
# made from it (only the programs chosen to restyle, restyle.sh), the app theme, then the install
# record, the counter and the shell restarted in place. One root step: the system services the
# desktop needs (bluetooth, power profiles and the selected Wi-Fi service when no conflict is active).
# shellcheck shell=bash

plan_services() {
  on core && ((SUDO)) && add "$(t "службы: bluetooth, профили питания, Wi-Fi {}" "services: bluetooth, power profiles, {} Wi-Fi" "serviços: bluetooth, perfis de energia e Wi-Fi {}" "$NETWORK_SERVICE")" do_services
  return 0
}
# the home folder: a first install writes the settings it was given, an update only regenerates
plan_desktop() {
  if ((UPDATE || REPAIR)); then
    add "$(t "шрифты" "fonts" "fontes")" do_fonts
    add "$(t "темы Base16/Base24" "Base16/Base24 themes" "temas Base16/Base24")" do_base16_themes
    add "$(t "{}: конфиг" "{}: config" "{}: configuração" "$(wm_name)")" do_wm_config
    add "$(t "палитра: всё, что из неё выводится" "palette: everything derived from it" "paleta: tudo deriva dela")" do_refresh
    return 0
  fi
  add "$(t "шрифты: Tiny5, DotGothic16, Terminess" "fonts: Tiny5, DotGothic16, Terminess" "fontes: Tiny5, DotGothic16 e Terminess")" do_fonts
  add "$(t "темы Base16/Base24" "Base16/Base24 themes" "temas Base16/Base24")" do_base16_themes
  add "$(t "{}: конфиг" "{}: config" "{}: configuração" "$(wm_name)")" do_wm_config
  add "$(t "палитра «{}»: шелл, обои и выбранные программы" "palette «{}»: the shell, wallpaper and the chosen programs" "paleta «{}»: o shell, o papel de parede e os programas escolhidos" "$(pal_name "$pal")")" do_dotfiles
  on look && add "$(t "тема программ: Qt, KDE, GTK" "app theme: Qt, KDE, GTK" "tema dos aplicativos: Qt, KDE e GTK")" do_look
  return 0
}
# the first-run setup chose what to restyle: do_refresh writes it into the settings and repaints
plan_apply_look() {
  add "$(t "шрифты" "fonts" "fontes")" do_fonts
  add "$(t "темы Base16/Base24" "Base16/Base24 themes" "temas Base16/Base24")" do_base16_themes
  add "$(t "палитра: всё, что из неё выводится" "palette: everything derived from it" "paleta: tudo deriva dela")" do_refresh
  on look && add "$(t "тема программ: Qt, KDE, GTK" "app theme: Qt, KDE, GTK" "tema dos aplicativos: Qt, KDE e GTK")" do_look
  return 0
}

# last: what was installed, what the chosen components still miss (an update has no sudo: the
# shell offers one command for it), the counter, the running shell restarted
plan_record() {
  add "$(t "запись об установке (для aspire-shell update)" "install record (for aspire-shell update)" "registro de instalação (para aspire-shell update)")" do_stamp
  add "$(t "каких пакетов ещё не хватает" "packages still missing" "pacotes ainda ausentes")" do_need_pkgs
  count_wanted && add "$(t "счётчик установок (один анонимный запрос; --no-count — без него)" "install counter (one anonymous request; --no-count skips it)" "contador de instalações (uma requisição anônima; --no-count desativa)")" do_count
  ((RUNNING_WM && !APPLY)) && add "$(t "перезапуск шелла" "restart the shell" "reiniciar o shell")" do_restart_shell
  plan_zsh_login
  return 0
}

# ── fonts ───────────────────────────────────────────────────────────────────
do_base16_themes() {
  local src="$ROOT/assets/themes/base16" dir="${XDG_DATA_HOME:-$HOME/.local/share}/aspire-shell/themes/base16"
  [[ -d $src ]] || { echo "bundled Base16/Base24 themes are missing: $src" >&2; return 1; }
  mkdir -p "$dir" || return 1
  cp -an -- "$src/." "$dir/" || return 1
  install -Dm644 "$src/NOTICE" "$dir/NOTICE" || return 1
}

do_fonts() {
  local dir="${XDG_DATA_HOME:-$HOME/.local/share}/fonts/aspire-shell"
  install -Dm644 -t "$dir" "$ROOT"/fonts/*.ttf "$ROOT"/fonts/*.otf "$ROOT"/fonts/OFL-*.txt || return 1
  # Monocraft is 31 MB, the terminal's default font: --no-monocraft leaves it out (a marker keeps
  # updates from bringing it back), recolor then picks Terminess
  local mono="$dir/Monocraft-nerd-fonts-patched.ttc" skip="$STATE/no-monocraft"
  if [[ $MONO == 0 ]]; then mkdir -p "$STATE" && : >"$skip"; elif [[ $MONO == 1 ]]; then rm -f -- "$skip"; fi
  if ! t_on kitty && [[ $MONO != 1 ]]; then
    echo "Monocraft: kitty is not restyled, not downloaded"
  elif [[ -e $skip ]]; then
    rm -f -- "$mono"
    echo "Monocraft skipped (--no-monocraft): the terminal uses Terminess; --monocraft brings it back"
  elif [[ ! -s $mono ]]; then
    curl -fsSL --proto '=https' --proto-redir '=https' --retry 2 -o "$CACHE/monocraft.ttc" "$MONOCRAFT_URL" &&
      echo "$MONOCRAFT_SHA256  $CACHE/monocraft.ttc" | sha256sum -c - >/dev/null 2>&1 &&
      install -m644 "$CACHE/monocraft.ttc" "$mono" ||
      echo "Monocraft download failed or did not match its checksum, kitty falls back to Terminess"
    rm -f "$CACHE/monocraft.ttc"
  fi
  # crisp text in GTK and Qt apps (greyscale smoothing, pixel fonts at their own sizes): with them only
  if t_any gtk qt; then
    install -Dm644 "$ROOT/config/fontconfig/50-aspire-pixel.conf" "$CFG/fontconfig/conf.d/50-aspire-pixel.conf"
  else
    rm -f -- "$CFG/fontconfig/conf.d/50-aspire-pixel.conf"
  fi
  fc-cache -f "$dir"
}

# ── compositor config ──────────────────────────────────────────────────────
# Mango copies only missing files to ~/.config/mango, preserving existing settings.
do_wm_config() {
  local how=(); ((UPDATE || REPAIR)) && how=(--unless-off)
  # Añade ~/.local/bin al PATH de los servicios systemd del usuario (portales y activación D-Bus), con cualquier compositor.
  if ((SYSTEMD)); then
    mkdir -p "$CFG/environment.d"
    printf '# ASPIRE: the shell lives in ~/.local/bin\nPATH=${HOME}/.local/bin:${PATH}\n' >"$CFG/environment.d/60-aspire-path.conf"
  fi
  mkdir -p "$CFG/mango" || return 1
  cp -an -- "$ROOT/config/mango/." "$CFG/mango/" || return 1
  if [[ -f $ROOT/config/portal/mango-portals.conf ]]; then
    mkdir -p "$CFG/xdg-desktop-portal" || return 1
    [[ -e $CFG/xdg-desktop-portal/mango-portals.conf ]] || cp -- "$ROOT/config/portal/mango-portals.conf" "$CFG/xdg-desktop-portal/mango-portals.conf"
  fi
  ((SYSTEMD)) && systemctl --user daemon-reload 2>/dev/null
  return 0
}

do_dotfiles() {
  mkdir -p "$STATE" "$HOME/Pictures/Screenshots"
  # shell settings: palette, language and, when chosen, the panel look
  local lk=""
  ((LOOK_SET)) && lk="${LOOK_GLASS[$look]} ${LOOK_LIFT[$look]} ${LOOK_INNER[$look]} ${LOOK_DIM[$look]}"
  local th=""
  ((THEME_SET)) && th="${THEME_ID[$theme]}"
  "$BIN/aspire-shell" config seed palette="${PAL_ID[$pal]}" accent= lang="$L" networkBackend="$NETWORK_SERVICE" \
    fontUi="$([[ ${FONT_ID[$font]} == pixel ]] || echo sans)" \
    ${th:+light="$([[ $th == light ]] && echo true || echo false)"} ${lk:+look="$lk"} || return 1
  # what to restyle (themeApps, the cursor): recolor below and every later run keep to it
  restyle_json || return 1
  # capture original Qt/GTK configs and gsettings BEFORE the first recolor touches them
  local _keep
  for _keep in "$CFG/kdeglobals" "$CFG/qt6ct/qt6ct.conf" "$CFG/gtk-3.0/settings.ini" "$CFG/gtk-4.0/settings.ini"; do
    [[ -e $_keep && ! -e "$_keep.bak-aspire" ]] && cp -a -- "$_keep" "$_keep.bak-aspire" 2>/dev/null || true
  done
  "$BIN/aspire-shell" recolor --save-gsettings >/dev/null 2>&1 || true
  # wallpaper, MangoWM borders and what is chosen to restyle (terminals, Starship, GTK, Qt, cursor…)
  local lt=()
  ((theme == 1)) && lt=(--light)
  "$BIN/aspire-shell" recolor --accent "#${PAL_HEX[$pal]}" "${lt[@]}"
  # Use the same ownership check and include handling as the settings page.
  if t_on kitty; then recolor_kitty; fi
  # a weak or virtual machine (old laptop, VM, no GPU acceleration) starts in lite mode: no blur,
  # no animations; settings → look turns it off. A file that already says `lite` is left alone
  "$BIN/aspire-shell" config lite-auto
}

# the first Qt/GTK setup, only for the ones chosen to restyle
do_look() { ASPIRE_RESTYLE="$(t_list)" ASPIRE_BIN="$BIN/aspire-shell" "$ROOT/tools/apply-theme.sh"; }

# update: everything generated from the palette again (new recolor outputs), settings untouched
recolor_kitty() {
  "$BIN/aspire-shell" recolor --kitty || echo "Kitty recoloring skipped; existing configuration was left untouched."
  return 0
}
do_refresh() {
  # an older settings file (appThemes) gets themeApps; a --restyle flag lands here too
  restyle_json || return 1
  "$BIN/aspire-shell" recolor || return 1
  if t_on kitty; then recolor_kitty; fi
  return 0
}

# Optional release counter: no request is sent unless Aspire explicitly configures an endpoint and opts in.
COUNT_URL="${ASPIRE_COUNT_URL:-}"
count_wanted() { ((COUNT && !DRY)) && [[ -n $COUNT_URL && -z ${ASPIRE_NO_COUNT:-} && -z ${DO_NOT_TRACK:-} && -z ${CI:-} && ! -e $STATE/counted ]] && command -v curl >/dev/null; }
do_count() {
  count_wanted || return 99
  local mark="$STATE/counted"
  mkdir -p "$STATE"
  ( curl -fsSL --proto '=https' --proto-redir '=https' -A aspire-shell --connect-timeout 4 --max-time 8 -o /dev/null "$COUNT_URL" && : >"$mark" ) >/dev/null 2>&1 &
  return 0
}
# what is installed and from where: `aspire-shell update` compares against it
do_stamp() {
  local c="" i
  # the choice, not what this run could do: an update without sudo skips root components, the
  # choice itself stays (a component added in this version comes in at its default)
  for i in "${!C_ID[@]}"; do ((C_WANT[i])) && c+="${C_ID[$i]} "; done
  "$BIN/aspire-shell" update stamp "$ROOT" --components "${c% }" || return 1
  printf '%s\n' "${C_ID[*]}" >"$KNOWN_F"
  # Guarda el origen para instalar módulos más adelante; la primera sesión abrirá el asistente.
  printf '%s\n' "$ROOT" >"$STATE/source"
  ((UPDATE || APPLY || FULL || REPAIR)) || : >"$STATE/first-run"
}

# enable only the Wi-Fi service selected by the installer, without stopping an existing manager
do_services() {
  if ((SYSTEMD)); then
    local u
    for u in bluetooth power-profiles-daemon; do
      systemctl list-unit-files "$u.service" >/dev/null 2>&1 && $SU systemctl enable --now "$u.service" 2>/dev/null
    done
    local unit=NetworkManager.service conflict=iwd
    [[ $NETWORK_SERVICE == iwd ]] && { unit=iwd.service; conflict=NetworkManager; }
    if systemctl list-unit-files "$unit" >/dev/null 2>&1; then
      if systemctl is-active -q "$conflict" || systemctl is-active -q connman || systemctl is-active -q netctl 2>/dev/null; then
        echo "another Wi-Fi manager is active: $unit left unchanged"
      else
        $SU systemctl enable --now "$unit"
      fi
    fi
    return 0
  fi
  if [[ $FAM == alpine ]] && command -v rc-update >/dev/null 2>&1 && command -v rc-service >/dev/null 2>&1; then
    local service=$NETWORK_SERVICE conflict=networkmanager
    [[ $NETWORK_SERVICE == networkmanager ]] && conflict=iwd
    if rc-service "$conflict" status >/dev/null 2>&1 || rc-service connman status >/dev/null 2>&1; then
      echo "another Wi-Fi manager is active: $service left unchanged"
    else
      $SU rc-update add "$service" default && $SU rc-service "$service" start
    fi
    return 0
  fi
  return 99
}

# compositor selected for this session
wm_name() { echo MangoWM; }
# a game or any fullscreen window in focus: the restart would flash panels over it
game_focused() {
  local f
  f="$(mmsg get focusing-client 2>/dev/null)" || return 1
  grep -qiE '"appid":"(steam_app_[0-9]+|gamescope[^" ]*|org\.vinegarhq\.Sober|[^" ]*\.exe)"' <<<"$f" || grep -q '"is_fullscreen":true' <<<"$f"
}
# run a command line by the compositor (not as the installer's child)
wm_spawn() {
  ((RUNNING_MANGO)) || return 1
  mmsg dispatch "spawn,$1" >/dev/null
}
do_restart_shell() {
  if game_focused; then
    echo "a game has focus: the shell restarts at the next login (or: aspire-shell restart)"
    return 99
  fi
  # under a locked screen the restart takes the lock away for a moment
  if [[ -f ${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/aspire-locked ]]; then
    echo "the screen is locked: the shell restarts at the next login (or: aspire-shell restart)"
    return 99
  fi
  local me_uid
  me_uid="$(id -u)"
  pkill -u "$me_uid" -x qs 2>/dev/null
  # the shell is the polkit agent now: a running Qt/GTK agent would keep the session's slot
  pkill -u "$me_uid" -x polkit-kde-auth 2>/dev/null
  pkill -u "$me_uid" -x polkit-gnome-au 2>/dev/null
  # alive = answers on its socket. Not pgrep: `aspire-shell update apply` runs as a process named
  # aspire-shell too, and the shell would look alive while it is already gone
  if "$BIN/aspire-shell" msg ping >/dev/null 2>&1; then
    # exec of the new binary in place: same process, the compositor's autostart loop stays; the new one
    # binds its socket anew, so wait for another inode before trusting a ping
    local ino
    ino="$(shell_sock_ino)"
    "$BIN/aspire-shell" msg restart >/dev/null 2>&1
    shell_up "$ino" && return 0
  fi
  # no shell, or it did not come back: start one by the compositor (a second copy exits by itself).
  # The path goes into a line `sh` reads: quoted, so a home folder with a space or a quote still works
  local sh_bin="${BIN//\'/\'\\\'\'}"
  wm_spawn "until '$sh_bin/aspire-shell'; do sleep 1; done" || return 1
  shell_up || { echo "the shell did not start: run aspire-shell run in a terminal to see why"; return 1; }
}
shell_sock_ino() { stat -c %i "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/aspire-shell.sock" 2>/dev/null || echo none; }
# the shell answers on its socket within ~8 s (with an inode: a socket other than that one)
shell_up() {
  local i old=${1:-}
  for i in $(seq 1 80); do
    sleep 0.1
    [[ -n $old && $(shell_sock_ino) == "$old" ]] && continue
    "$BIN/aspire-shell" msg ping >/dev/null 2>&1 && return 0
  done
  return 1
}
