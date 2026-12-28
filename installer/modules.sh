# Apps live in this repository under modules/aspire-*; they are built from the same checkout as the shell.
# shellcheck shell=bash

# Componente → directorio del módulo; si no existe, se usan paquetes del sistema, no un módulo nuestro.
m_repo() {
  case $1 in
    files) echo aspire-files ;;
    view) echo aspire-view ;;
    play) echo aspire-play ;;
    shot) echo aspire-shot ;;
    loom) echo loom ;;
    login) echo aspire-greet ;;
    *) return 1 ;;
  esac
}

# Source path in the Aspire checkout; no app is cloned from a Yami remote.
m_src() {
  [[ -f $ROOT/modules/$1/Cargo.toml ]] || return 1
  printf '%s\n' "$ROOT/modules/$1"
}
do_fetch_modules() {
  ((PREBUILT)) || return 99
  prebuilt_fetch
}
plan_fetch() {
  if ((PREBUILT)); then
    add "$(t "готовые бинари: скачать и проверить подпись" "ready binaries: download and check the signature" "binários prontos: baixar e verificar a assinatura")" do_fetch_modules
  fi
  return 0
}
