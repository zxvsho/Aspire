# ASPIRE: managed shell defaults, adapted from Aspire-dots.

# PATH (siempre primero)
typeset -U path
path=(
  $HOME/.local/bin
  $HOME/.cargo/bin
  $path
)

# Historial
HISTFILE=~/.zsh_history
HISTSIZE=10000
SAVEHIST=10000
setopt SHARE_HISTORY HIST_IGNORE_DUPS HIST_IGNORE_SPACE HIST_REDUCE_BLANKS

# Comportamiento tipo fish
setopt AUTO_CD
setopt INTERACTIVE_COMMENTS
setopt NO_BEEP

# Completado (un solo compinit, con caché)
[[ -d ~/.cache/zsh/compcache ]] || mkdir -p ~/.cache/zsh/compcache
[[ -d ~/.dots/zsh/completions ]] && fpath=(~/.dots/zsh/completions $fpath)
zstyle ':completion:*' menu select
zstyle ':completion:*' matcher-list 'm:{a-zA-Z}={A-Za-z}' 'r:|[._-]=* r:|=*'
zstyle ':completion:*' list-colors ${(s.:.)LS_COLORS}
zstyle ':completion:*' use-cache yes
zstyle ':completion:*' cache-path ~/.cache/zsh/compcache
autoload -Uz compinit
compinit -C

# Teclas
bindkey -e
autoload -Uz up-line-or-beginning-search down-line-or-beginning-search
zle -N up-line-or-beginning-search
zle -N down-line-or-beginning-search
bindkey '^[[A' up-line-or-beginning-search
bindkey '^[[B' down-line-or-beginning-search
bindkey '^[[H' beginning-of-line
bindkey '^[[F' end-of-line
bindkey '^[[3~' delete-char
bindkey '^[[1;5C' forward-word
bindkey '^[[1;5D' backward-word
bindkey '^H' backward-kill-word

# Prompt: Oh My Posh con el tema Aspire instalado por el instalador.
eval "$(oh-my-posh init zsh --strict --config "${XDG_CONFIG_HOME:-$HOME/.config}/ohmyposh/aspire-dinamico.omp.json")"

# Sugerencias y resaltado (resaltado siempre al final)
for plugin in \
  /usr/share/zsh/plugins/zsh-autosuggestions/zsh-autosuggestions.zsh \
  /usr/share/zsh-autosuggestions/zsh-autosuggestions.zsh; do
  if [[ -r $plugin ]]; then
    source "$plugin"
    break
  fi
done

for plugin in \
  /usr/share/zsh/plugins/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh \
  /usr/share/zsh-syntax-highlighting/zsh-syntax-highlighting.zsh; do
  if [[ -r $plugin ]]; then
    source "$plugin"
    break
  fi
done
# Resaltado en los colores de la terminal (no el verde por defecto): nombres ANSI, así sigue a la paleta.
ZSH_HIGHLIGHT_STYLES[command]='fg=default'
ZSH_HIGHLIGHT_STYLES[builtin]='fg=default'
ZSH_HIGHLIGHT_STYLES[alias]='fg=cyan'
ZSH_HIGHLIGHT_STYLES[path]='underline'
ZSH_HIGHLIGHT_STYLES[unknown-token]='fg=red,bold'
# Todo lo que el resaltado pinte en verde (sudo, funciones, comandos con hash…) pasa a un acento claro.
for k in ${(k)ZSH_HIGHLIGHT_STYLES}; do
  [[ ${ZSH_HIGHLIGHT_STYLES[$k]} == *green* ]] && ZSH_HIGHLIGHT_STYLES[$k]='fg=brightyellow'
done
ZSH_HIGHLIGHT_STYLES[precommand]='fg=brightyellow,bold'

##--ACCIONES CUSTOMIZADAS---##

# Lanzar rmpc y MPD bajo demanda
rmpc_session() {
    mpd 2>/dev/null
    rmpc
    mpd --kill 2>/dev/null
    echo "Servicio MPD cerrado."
}
alias music="rmpc_session"