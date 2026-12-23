# The login screen, greetd + aspire-greet. greetd (a small daemon in Rust, every
# distro has it) does PAM and starts the session; aspire-greet draws the login screen inside MangoWM with
# the lock screen's look. The root half is the module's install-system.sh --system. An update (no sudo) only
# offers it: now from a terminal, else one button in settings → updates. --uninstall takes it out and
# brings back the login manager it replaced.
# shellcheck shell=bash

# Ubicación del script que ejecuta la parte privilegiada: fuentes del módulo o su clon al desinstalar.
greet_script() {
  local d
  if d="$(m_src aspire-greet 2>/dev/null)" && [[ -x $d/install-system.sh ]]; then
    printf '%s/install-system.sh\n' "$d"
  else
    printf '%s/install-system.sh\n' "${XDG_DATA_HOME:-$HOME/.local/share}/aspire-shell/modules/aspire-greet"
  fi
}

# This step uses sudo/doas after the shared root shell has closed and the module has been fetched.
plan_login() {
  ((REPAIR)) && return 0
  if on login; then
    add "$(t "Aspire Greeter: greetd и тема входа" "Aspire Greeter: greetd and login theme" "Aspire Greeter: greetd e tema de login")" do_greet
  elif ((APPLY)) && login_installed; then
    add "$(t "Aspire Greeter: удалить и восстановить прежний вход" "Aspire Greeter: remove and restore the previous login" "Aspire Greeter: remover e restaurar o login anterior")" do_uninstall_login
  fi
  return 0
}
login_installed() { [[ -x /usr/local/bin/aspire-greet ]]; }
do_uninstall_login() { uninstall_login; }
# after the steps: the binary (an update only offers it, login_offer)
login_after() {
  if ((UPDATE || REPAIR)); then
    login_offer
    return 0
  fi
  if wants login && ! on login && ((!SUDO)); then
    login_offer
    return 0
  fi
  on login && ((SUDO && !DRY && !BUILD_FAILED)) || return 0
  say "$(t "экран входа: ставлю aspire-greet (пароль администратора ещё раз)" "login screen: installing aspire-greet (the administrator password once more)" "tela de login: instalando o aspire-greet (a senha de administrador mais uma vez)")"
  greet_bin || { FAILED+=("aspire-greet"); warn "$(t "aspire-greet не встал: до него вход будет текстовым; поставить потом:" "aspire-greet is not installed: the login is text until then; install it later:" "o aspire-greet não foi instalado: até lá o login será em texto; instale depois:") $(greet_script)"; }
}

# the installed Aspire Greeter is older than this build
greet_stale() {
  [[ -x /usr/local/bin/aspire-greet ]] || return 1
  { [[ -x $CACHE/target/release/aspire-greet ]] && ! cmp -s "$CACHE/target/release/aspire-greet" /usr/local/bin/aspire-greet; } ||
    ! cmp -s "$(m_src aspire-greet)/greet-session" /usr/local/lib/aspire/greet-session
}

# the root half before the build (greetd, folders, greet-session, fonts, cursor); aspire-greet itself is
# installed after it (greet_bin), greet-session meanwhile falls back to greetd's text greeter, so a
# failed build never leaves the machine without a login
do_greet() {
  command -v greetd >/dev/null || return 1
  if ((SYSTEMD)) && [[ -n $OTHER_DM && ! -s $STATE/login-dm ]]; then
    # the login manager it replaces, from the next boot (this session is untouched); --uninstall brings it back
    mkdir -p "$STATE" && printf '%s\n' "$OTHER_DM" >"$STATE/login-dm"
  fi
  $SU "$(greet_script)" --system "$(id -un)" || return 1
}
greet_mark_installed() {
  [[ -f $CACHE/built-aspire-greet ]] || return 0
  local rev
  rev="$(cat "$CACHE/built-aspire-greet")"
  mkdir -p "$STATE/built"
  if [[ $rev == - ]]; then rm -f "$STATE/built/aspire-greet"; else printf '%s\n' "$rev" >"$STATE/built/aspire-greet"; fi
  rm -f "$CACHE/built-aspire-greet"
}
# after the build: the binary, root-owned in /usr/local/bin (the root shell is closed by then: the
# password is asked once more), and the shell's look for it
greet_bin() {
  if [[ ! -x $CACHE/target/release/aspire-greet && -x /usr/local/bin/aspire-greet && ! -f $CACHE/built-aspire-greet ]]; then
    "$BIN/aspire-shell" login sync >/dev/null 2>&1 || true
    return 0
  fi
  [[ -x $CACHE/target/release/aspire-greet ]] || return 1
  # the pixel cursor on the login screen too: the compositor there reads /usr/share/icons only; the shell draws
  # it, so it comes after the build
  local acc=(--accent "#${PAL_HEX[$pal]}") cur=()
  ((theme == 1)) && acc+=(--light)
  rm -rf -- "$CACHE/aspire-cursor"
  if "$BIN/aspire-shell" recolor --cursor-to "$CACHE/aspire-cursor" "${acc[@]}"; then cur=(--cursor "$CACHE/aspire-cursor"); fi
  local rc=0
  $SU "$(greet_script)" --system "$(id -un)" --bin "$CACHE/target/release/aspire-greet" "${cur[@]}" --bin-only || rc=$?
  root_forget_ticket "$SU"
  ((rc == 0)) || return 1
  rm -rf -- "$CACHE/aspire-cursor"
  greet_mark_installed
  "$BIN/aspire-shell" login sync >/dev/null 2>&1 || true
}


# update: the login screen is root's (greetd, /usr/local/bin), an update has no sudo. From a terminal
# it asks now; from the shell (no terminal) settings → updates gets a button for the same command
# (packages-needed: «login PATH», need.rs). SDDM is turned off, never removed. `wants`, not `on`:
# without sudo every root component is off in C_ON
login_offer() {
  local msg a f="$STATE/packages-needed"
  wants login && ((!DRY && !BUILD_FAILED)) || return 0
  if login_installed && ! greet_stale; then return 0; fi
  mkdir -p "$STATE" && printf 'login %s\n' "$(greet_script)" >>"$f"
  if login_installed; then
    msg="$(t "Aspire Greeter обновился; прежний менеджер входа останется для отката" "Aspire Greeter changed; the previous login manager remains available for rollback" "Aspire Greeter foi atualizado; o gerenciador anterior permanece disponível para reversão")"
  else
    msg="$(t "Aspire Greeter выбран, но для установки экрана входа нужен root" "Aspire Greeter is selected, but installing the login screen needs root" "Aspire Greeter foi selecionado, mas instalar a tela de login requer root")"
  fi
  if [[ -t 0 && -t 1 && -n $SU ]]; then
    printf '\n  %s%s%s\n  %s %s[%s]%s ' "$T" "$msg" "$R" "$(t "поставить сейчас?" "install it now?" "instalar agora?")" "$F" "$(t "enter — да, n — потом" "enter yes, n later" "enter sim, n depois")" "$R"
    read -r a || a=n
    if [[ ! $a =~ ^[nNнН] ]] && "$(greet_script)" --yes; then
      greet_mark_installed
      sed -i '/^login /d' "$f"
      grep -q '^pkgs ' "$f" || rm -f "$f"
    else
      note "$(t "потом: настройки → обновления, или {}" "later: settings → updates, or {}" "depois: configurações → atualizações, ou {}" "$(greet_script)")"
    fi
  else
    note "$msg: $(t "настройки → обновления, одна кнопка (или {}, нужен sudo)" "settings → updates, one button (or {}, needs sudo)" "configurações → atualizações, um botão (ou {}, requer sudo)" "$(greet_script)")"
  fi
}

# the login screen: aspire-greet, its files, cursor and greetd config go (greetd gets its own config
# back), the login manager it replaced (do_greet wrote it down) comes back from the next boot;
# greetd itself stays.
uninstall_login() {
  local dm="" f files=() now
  [[ -r $STATE/login-dm ]] && dm="$(head -n1 "$STATE/login-dm")"
  [[ $dm =~ ^[A-Za-z0-9_.@-]+$ ]] || dm=""
  # the manager comes back only while greetd is still the one: another chosen since then stays
  now="$(basename "$(readlink /etc/systemd/system/display-manager.service 2>/dev/null || true)" .service 2>/dev/null || true)"
  if [[ -n $dm && $now != greetd ]]; then
    dm=""
    rm -f "$STATE/login-dm"
  fi
  for f in /usr/local/bin/aspire-greet /usr/local/lib/aspire/greet-session /usr/local/share/aspire-greet /var/lib/aspire-greet /usr/share/icons/aspire-cursor; do
    [[ -e $f || -L $f ]] && files+=("$f")
  done
  local ours=0
  grep -qs '^# aspire-greet:' /etc/greetd/config.toml && ours=1
  ((${#files[@]} || ours)) || [[ -n $dm ]] || return 0
  local cmd="" gsc_q guser
  if ((ours)); then
    guser="$(awk -F'"' '/^user/ { print $2; exit }' /etc/greetd/config.toml 2>/dev/null)"
    [[ $guser =~ ^[a-z_][a-z0-9_-]*$ ]] || guser=greeter
    if [[ -f /etc/greetd/config.toml.aspire-orig ]]; then
      cmd="mv -f /etc/greetd/config.toml.aspire-orig /etc/greetd/config.toml"
    else
      cmd="umask 022 && temp=\$(mktemp /etc/greetd/.aspire-uninstall.XXXXXX) &&
        printf '%s\n' '[terminal]' 'vt = 1' '' '[default_session]' 'command = \"agreety --cmd /bin/sh\"' 'user = \"$guser\"' >\"\$temp\" &&
        chmod 644 \"\$temp\" && mv -f \"\$temp\" /etc/greetd/config.toml"
    fi
  fi
  # OpenRC, runit: greetd off and the managers it replaced back on (install-system.sh wrote them down)
  if ((!SYSTEMD)) && [[ -e /var/lib/aspire-greet ]]; then
    local gsc
    gsc="$(greet_script)"
    if [[ -x $gsc ]]; then
      printf -v gsc_q '%q' "$gsc"
      cmd="${cmd:+$cmd && }$gsc_q --uninit"
    fi
  fi
  ((${#files[@]})) && cmd="${cmd:+$cmd && }rm -rf -- ${files[*]}"
  if ((!SUDO)) || { ((EUID != 0)) && { [[ -z $SU ]] || ! root_start; }; }; then
    local cmd_q
    [[ -n $dm ]] && ((SYSTEMD)) && cmd="${cmd:+$cmd && }systemctl enable -f -- $dm.service"
    printf -v cmd_q '%q' "$cmd"
    warn "$(t "экран входа не убран, нужен root:" "the login screen is not removed, root is needed:" "a tela de login não foi removida; root é necessário:") sudo bash -c $cmd_q"
    return 0
  fi
  if [[ -n $cmd ]] && ! $SU bash -c "$cmd"; then
    root_end
    warn "$(t "не удалось удалить экран входа" "could not remove the login screen" "não foi possível remover a tela de login")"
    return 1
  fi
  say "$(t "экран входа aspire убран" "the aspire-shell login screen is removed" "a tela de login do aspire foi removida")"
  if [[ -n $dm ]] && ((SYSTEMD)); then
    if $SU systemctl enable -f -- "$dm.service"; then
      say "$(t "менеджер входа: снова {} со следующей загрузки" "login manager: {} again from the next boot" "gerenciador de login: {} novamente a partir da próxima inicialização" "$dm")"
      rm -f "$STATE/login-dm"
    else
      warn "$(t "не включился {}: sudo systemctl enable -f {}.service" "{} did not enable: sudo systemctl enable -f {}.service" "{} não foi ativado: sudo systemctl enable -f {}.service" "$dm" "$dm")"
    fi
  elif ((SYSTEMD)) && [[ $now == greetd ]]; then
    # installed before the replaced manager was written down: name the ones on this system
    local u others=()
    for u in sddm gdm lightdm lxdm ly cosmic-greeter plasmalogin; do
      [[ -f /usr/lib/systemd/system/$u.service || -f /etc/systemd/system/$u.service ]] && others+=("$u")
    done
    ((${#others[@]})) && note "$(t "greetd остаётся менеджером входа (текстовый вход); вернуть прежний:" "greetd stays the login manager (text login); to switch back:" "o greetd continua sendo o gerenciador de login (login em texto); para voltar:") sudo systemctl enable -f ${others[0]}.service$( ((${#others[@]} > 1)) && printf ' (%s)' "${others[*]}")"
  fi
  root_end
}
