# Aspire's Zsh defaults, adapted from Aspire-dots.
# shellcheck shell=bash

plan_zsh() {
  on core || return 0
  if [[ ${ZSH_CONFIG:-auto} == 0 ]]; then
    return 0
  fi
  if [[ ${ZSH_CONFIG:-auto} == auto ]] && ((UPDATE || APPLY)); then
    # En actualización/aplicación solo sincroniza si el usuario ya usa la configuración de Aspire o responde sí.
    if [[ -f $HOME/.zshrc ]] && grep -q '^# ASPIRE: managed shell defaults' "$HOME/.zshrc" 2>/dev/null; then
      add "$(t "Конфигурация Zsh" "Zsh configuration" "Configuração do Zsh")" do_zsh_config
      return 0
    fi
    return 0
  fi
  add "$(t "Конфигурация Zsh" "Zsh configuration" "Configuração do Zsh")" do_zsh_config
  return 0
}

omp_shell() {
  local login shell
  if ((ZSH_LOGIN)); then
    printf '%s\n' zsh
    return 0
  fi
  login="$(getent passwd "$(id -un)" 2>/dev/null | awk -F: '{print $7; exit}')"
  shell="${login:-${SHELL:-}}"
  case "${shell##*/}" in
    bash | zsh) printf '%s\n' "${shell##*/}" ;;
    *) return 1 ;;
  esac
}

plan_omp() {
  on core || return 0
  local shell
  if ! shell="$(omp_shell)"; then
    note "Oh My Posh setup skipped: the detected login shell is not Bash or Zsh"
    return 0
  fi
  add "Oh My Posh: install and configure the Aspire prompt for $shell" do_oh_my_posh "$shell"
}

do_oh_my_posh() {
  local shell=$1 install_script="$CACHE/oh-my-posh-install.sh" theme="$CFG/ohmyposh/aspire-dinamico.omp.json" rc init current saved
  mkdir -p "$BIN" "$CFG/ohmyposh" "$STATE" || return 1
  if ! command -v oh-my-posh >/dev/null 2>&1 && [[ ! -x $BIN/oh-my-posh ]]; then
    # Script oficial de instalación de Oh My Posh para Linux: https://ohmyposh.dev/install.sh
    say "$(t "Установка Oh My Posh (официальный скрипт Linux)" "Installing Oh My Posh (official Linux script)" "Instalando Oh My Posh (script oficial para Linux)")"
    curl --proto '=https' --proto-redir '=https' --tlsv1.2 -fLsS https://ohmyposh.dev/install.sh -o "$install_script" || { rm -f -- "$install_script"; return 1; }
    bash "$install_script" -d "$BIN" || { rm -f -- "$install_script"; return 1; }
    rm -f -- "$install_script"
  fi
  if [[ ! -e $theme ]]; then
    install -Dm644 "$ROOT/config/zsh/tema_dinamico.omp.json" "$theme" || return 1
    sha256sum "$theme" | cut -d' ' -f1 >"$STATE/ohmyposh-theme.sha256" || return 1
  elif [[ -f $STATE/ohmyposh-theme.sha256 ]]; then
    saved="$(<"$STATE/ohmyposh-theme.sha256")"
    current="$(sha256sum "$theme" | cut -d' ' -f1)"
    if [[ -n $saved && $saved == "$current" ]]; then
      install -Dm644 "$ROOT/config/zsh/tema_dinamico.omp.json" "$theme" || return 1
      sha256sum "$theme" | cut -d' ' -f1 >"$STATE/ohmyposh-theme.sha256" || return 1
    else
      note "Keeping your edited Oh My Posh theme at $theme"
    fi
  else
    note "Keeping your existing Oh My Posh theme at $theme"
  fi

  rc="$HOME/.${shell}rc"
  if [[ $shell == zsh ]] && grep -Fq 'oh-my-posh init zsh' "$rc" 2>/dev/null; then
    return 0
  fi
  if [[ $shell == bash ]] && grep -Fq 'oh-my-posh init bash' "$rc" 2>/dev/null; then
    return 0
  fi
  init="$(printf 'eval "$(oh-my-posh init %s --strict --config "${XDG_CONFIG_HOME:-$HOME/.config}/ohmyposh/aspire-dinamico.omp.json")"' "$shell")"
  if ! grep -Fq '# ASPIRE: Oh My Posh prompt' "$rc" 2>/dev/null; then
    printf '\n# ASPIRE: Oh My Posh prompt\nif command -v oh-my-posh >/dev/null 2>&1; then\n  %s\nfi\n# END ASPIRE: Oh My Posh prompt\n' "$init" >>"$rc" || return 1
  fi
  if [[ $shell == zsh ]]; then zsh -n "$rc"; else bash -n "$rc"; fi
}

zsh_save_original() {
  local file=$1 backup=$2 missing=$3
  [[ -e $backup || -e $missing ]] && return 0
  if [[ -e $file || -L $file ]]; then
    cp -a -- "$file" "$backup"
  else
    : >"$missing"
  fi
}

do_zsh_config() {
  local source="$ROOT/config/zsh/.zshrc" target="$HOME/.zshrc" marker_line
  mkdir -p "$STATE" || return 1
  command -v zsh >/dev/null 2>&1 || { warn "zsh is not installed; the Zsh configuration was not activated"; return 1; }
  zsh_save_original "$target" "$STATE/zshrc.before-aspire" "$STATE/zshrc.was-missing" || return 1
  marker_line="$(head -n1 "$target" 2>/dev/null || true)"
  if [[ ! -e $target || $marker_line == "# ASPIRE: managed shell defaults, adapted from Aspire-dots." ]]; then
    if [[ -e $target ]] && ! cmp -s "$target" "$source"; then
      note "Keeping your edited Zsh configuration at $target"
    else
      install -Dm644 "$source" "$target" || return 1
    fi
  else
    if ! cmp -s <(tail -n +2 "$source") "$target"; then
      cp -a -- "$target" "$target.bak-$STAMP" || return 1
      note "Saved the previous Zsh configuration as $target.bak-$STAMP"
    fi
    install -Dm644 "$source" "$target" || return 1
  fi

  zsh -n "$target" || { echo "Zsh configuration syntax check failed: $target"; return 1; }
  if cmp -s "$target" "$source"; then sha256sum "$target" | cut -d' ' -f1 >"$STATE/zshrc.sha256"; fi
  return 0
}

do_zsh_login() {
  local shell user current old command
  shell="$(command -v zsh)" || return 1
  user="$(id -un)"
  current="$(getent passwd "$user" | awk -F: '{print $7; exit}')"
  [[ -n $current ]] || { warn "Could not read the current login shell for $user"; return 1; }
  [[ $current == "$shell" ]] && return 0
  [[ -f $HOME/.zshrc ]] && grep -q '^# ASPIRE: managed shell defaults' "$HOME/.zshrc" || { warn "Zsh configuration is not installed; keeping the current login shell"; return 1; }

  if command -v chsh >/dev/null 2>&1; then
    command=chsh
  elif command -v usermod >/dev/null 2>&1; then
    command=usermod
  else
    warn "Install chsh or usermod to make Zsh the login shell"
    return 1
  fi

  mkdir -p "$STATE" || return 1
  local created=0
  if [[ ! -s $STATE/zsh-shell-before-aspire ]]; then
    printf '%s\n' "$current" >"$STATE/zsh-shell-before-aspire" || return 1
    printf '%s\n' "$shell" >"$STATE/zsh-shell-managed-by-aspire" || return 1
    created=1
  fi
  if [[ $command == chsh ]]; then
    if ((SUDO)) && [[ -n $SU ]]; then
      "$SU" chsh -s "$shell" "$user" || { ((created)) && rm -f -- "$STATE/zsh-shell-before-aspire" "$STATE/zsh-shell-managed-by-aspire"; return 1; }
    else
      chsh -s "$shell" "$user" || { ((created)) && rm -f -- "$STATE/zsh-shell-before-aspire" "$STATE/zsh-shell-managed-by-aspire"; return 1; }
    fi
  elif ((SUDO)) && [[ -n $SU ]]; then
    "$SU" usermod --shell "$shell" "$user" || { ((created)) && rm -f -- "$STATE/zsh-shell-before-aspire" "$STATE/zsh-shell-managed-by-aspire"; return 1; }
  else
    warn "usermod requires system privileges; set the login shell to $shell manually"
    ((created)) && rm -f -- "$STATE/zsh-shell-before-aspire" "$STATE/zsh-shell-managed-by-aspire"
    return 1
  fi
  say "$(t "Zsh выбран основной shell; прежний shell сохранён для отката" "Zsh is now the login shell; the previous shell was saved for rollback" "Zsh agora é o shell de login; o shell anterior foi salvo para restauração")"
}

# Pregunta interactiva opcional por la configuración de Zsh (y convertirlo en shell de inicio) si no se indicó por bandera.
ask_zsh_choices() {
  on core || return 0
  ((!YES && !DRY)) || return 0
  [[ -t 0 && -t 1 ]] || return 0
  if [[ ${ZSH_CONFIG:-auto} == auto ]]; then
    local ans=""
    printf '\n%s [Y/n]: ' "$(t "Использовать конфигурацию Zsh от Aspire?" "Use Aspire's Zsh configuration?" "Usar a configuração Zsh do Aspire?")"
    read -r ans || ans=""
    case "${ans,,}" in
      n|no|н|нет) ZSH_CONFIG=0 ;;
      *) ZSH_CONFIG=1 ;;
    esac
  fi
  if [[ ${ZSH_CONFIG:-0} == 1 && $ZSH_LOGIN == 0 ]] && command -v zsh >/dev/null 2>&1; then
    local cur_sh
    cur_sh="$(getent passwd "$(id -un)" 2>/dev/null | awk -F: '{print $7; exit}')"
    if [[ ${cur_sh##*/} != zsh ]]; then
      local ans=""
      printf '%s [y/N]: ' "$(t "Сделать Zsh основным shell (chsh)?" "Set Zsh as your login shell (chsh)?" "Definir Zsh como shell de login (chsh)?")"
      read -r ans || ans=""
      case "${ans,,}" in
        y|yes|s|si|sí|д|да) ZSH_LOGIN=1 ;;
      esac
    fi
  fi
}

plan_zsh_login() {
  # La shell de inicio es decisión del usuario: solo con --zsh-login o respuesta interactiva, nunca por defecto.
  ((ZSH_LOGIN)) || return 0
  ((!UPDATE && !APPLY)) || return 0
  on core || return 0
  add "$(t "Zsh выбран основной shell" "Zsh as the login shell" "Zsh como shell de login")" do_zsh_login
  return 0
}

restore_zsh_login() {
  local before managed current user
  [[ -s $STATE/zsh-shell-before-aspire && -s $STATE/zsh-shell-managed-by-aspire ]] || return 0
  before="$(head -n1 "$STATE/zsh-shell-before-aspire")"
  managed="$(head -n1 "$STATE/zsh-shell-managed-by-aspire")"
  user="$(id -un)"
  current="$(getent passwd "$user" | awk -F: '{print $7; exit}')"
  if [[ $current != "$managed" ]]; then
    note "The login shell changed since Aspire installed Zsh; leaving it unchanged"
    return 0
  fi
  if command -v chsh >/dev/null 2>&1; then
    if [[ -n $SU ]]; then "$SU" chsh -s "$before" "$user" || return 1; else chsh -s "$before" "$user" || return 1; fi
  elif command -v usermod >/dev/null 2>&1 && [[ -n $SU ]]; then
    "$SU" usermod --shell "$before" "$user" || return 1
  else
    warn "Restore the previous login shell manually: $before"
    return 1
  fi
  rm -f -- "$STATE/zsh-shell-before-aspire" "$STATE/zsh-shell-managed-by-aspire"
}

restore_zsh_config() {
  local target="$HOME/.zshrc" marker_line current
  if [[ -f $target ]] && grep -q '^# ASPIRE: managed shell defaults' "$target"; then
    marker_line="$(cat "$STATE/zshrc.sha256" 2>/dev/null || true)"
    current="$(sha256sum "$target" 2>/dev/null | cut -d' ' -f1)"
    if [[ -n $marker_line && $current == "$marker_line" ]]; then
      if [[ -f $STATE/zshrc.before-aspire ]]; then cp -a -- "$STATE/zshrc.before-aspire" "$target"
      elif [[ -e $STATE/zshrc.was-missing ]]; then rm -f -- "$target"
      fi
    else
      note "Keeping your edited Zsh configuration at $target"
    fi
  fi
}

restore_omp() {
  local file
  for file in "$HOME/.bashrc" "$HOME/.zshrc"; do
    [[ -f $file ]] || continue
    _edit_safe "$file" awk '
      $0 == "# ASPIRE: Oh My Posh prompt" { skip = 1; next }
      $0 == "# END ASPIRE: Oh My Posh prompt" { skip = 0; next }
      !skip { print }
      END { if (skip) exit 2 }
    '
  done
}
