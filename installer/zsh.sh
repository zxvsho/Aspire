# Aspire's Zsh defaults, adapted from Aspire-dots.
# shellcheck shell=bash

plan_zsh() {
  ((!UPDATE && !APPLY)) || return 0
  on core || return 0
  add "$(t "Конфигурация Zsh" "Zsh configuration" "Configuração do Zsh")" do_zsh_config
  return 0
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

plan_zsh_login() {
  # La shell de inicio es decisión del usuario: solo con --zsh-login, nunca por defecto.
  # Al final del plan (plan_record): la configuración de Zsh ya está instalada cuando corre.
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
