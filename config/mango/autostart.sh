#!/bin/bash
# Arranque de Aspire Shell dentro de la sesión de MangoWM.
# La barra, notificaciones, lanzador y aspire-agents los inicia el propio shell.
# El historial del portapapeles usa cliphist si está instalado.
set +e

mkdir -p "$HOME/.cache/aspire-shell"
"$HOME/.local/bin/aspire-shell" run >>"$HOME/.cache/aspire-shell/mango.log" 2>&1 &

if command -v cliphist >/dev/null 2>&1 && command -v wl-paste >/dev/null 2>&1; then
    wl-paste --type text --watch cliphist store >/dev/null 2>&1 &
    wl-paste --type image --watch cliphist store >/dev/null 2>&1 &
fi
