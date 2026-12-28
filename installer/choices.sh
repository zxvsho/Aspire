# The choices the install starts from: palette, panels, theme and app font. Flags first, then
# what the settings already say, else the defaults. Asking is the first-run setup's job (`aspire-shell setup`).
# shellcheck shell=bash

# ── the choices; the palettes are the shell's own ──────────────────────────
PAL_ID=(blood ash sakura amber venom ice dusk)
PAL_RU=(кровь пепел сакура янтарь яд лёд сумрак)
PAL_EN=(blood ash sakura amber venom ice dusk)
PAL_PT=(sangue cinza sakura âmbar veneno gelo crepúsculo)
PAL_HEX=(c4161c a8a29c d9577c d98e1f 5fae34 3a9fd0 8a5cf0)
# panel look: glass (panel opacity), lift (lighter graphite), inner (cards and graphs), dim
# (behind menus); percent, written to the shell settings
LOOK_ID=(matte glass light solid)
LOOK_GLASS=(78 55 85 100) LOOK_LIFT=(0 20 60 0) LOOK_INNER=(100 55 80 100) LOOK_DIM=(50 35 30 60)
# theme: dark graphite (default) or light paper; the same palette, the whole rice follows
THEME_ID=(dark light)
# app font: readable sans (default) or the pixel Tiny5 everywhere; the shell stays pixel
FONT_ID=(sans pixel)
NETWORK_SERVICE="${NETWORK_SERVICE:-iwd}"

# index of $2 in the array named $1, or nothing
idx_of() { local -n a=$1; local i; for i in "${!a[@]}"; do [[ ${a[$i]} == "$2" ]] && { echo "$i"; return 0; }; done; return 1; }

# a number of the settings in percent, the default when it is not one
pct_of() { # key default
  local v
  v="$(json_field "$SET_JSON" "$1")" || v=$2
  [[ $v =~ ^-?[0-9]*\.?[0-9]+([eE][-+]?[0-9]+)?$ ]] || v=$2
  awk -v v="$v" 'BEGIN { printf "%d", v * 100 + 0.5 }'
}
# flags first, then what the settings file already says (one read), else the defaults
choices_init() {
  pal=0 look=0 theme=0 font=0 LOOK_SET=0 THEME_SET=0
  local cur=() i
  if [[ -f $SET_JSON ]]; then
    # palette, glass lift inner (percent), light, app font (an older install without fontUi had the
    # pixel font in apps)
    local pa ui pixel=1
    pa="$(json_field "$SET_JSON" palette)" || pa=""
    if ui="$(json_field "$SET_JSON" fontUi)" && [[ -n $ui ]]; then pixel=0; fi
    cur=("${pa:--}" "$(pct_of glass 0.78)" "$(pct_of lift 0)" "$(pct_of inner 1)" "$(json_true "$SET_JSON" light && echo 1 || echo 0)" "$pixel")
  fi
  if [[ -n $NETWORK_SERVICE_OPT ]]; then
    NETWORK_SERVICE="$NETWORK_SERVICE_OPT"
  elif [[ -f $SET_JSON ]]; then
    local saved_network
    saved_network="$(json_field "$SET_JSON" networkBackend)" || saved_network=""
    [[ $saved_network == iwd || $saved_network == networkmanager ]] && NETWORK_SERVICE="$saved_network"
  fi
  if [[ -n $PALETTE ]]; then
    pal="$(idx_of PAL_ID "$PALETTE")" || { echo "--palette: ${PAL_ID[*]}" >&2; exit 2; }
  elif ((${#cur[@]} == 6)); then
    pal="$(idx_of PAL_ID "${cur[0]}")" || pal=0
  fi
  if [[ -n $LOOK_OPT ]]; then
    look="$(idx_of LOOK_ID "$LOOK_OPT")" || { echo "--look: ${LOOK_ID[*]}" >&2; exit 2; }
    LOOK_SET=1
  elif ((${#cur[@]} == 6)); then
    for i in "${!LOOK_ID[@]}"; do [[ "${LOOK_GLASS[$i]} ${LOOK_LIFT[$i]} ${LOOK_INNER[$i]}" == "${cur[1]} ${cur[2]} ${cur[3]}" ]] && look=$i; done
  fi
  if [[ -n $THEME_OPT ]]; then
    theme="$(idx_of THEME_ID "$THEME_OPT")" || { echo "--theme: dark or light" >&2; exit 2; }
    THEME_SET=1
  elif ((${#cur[@]} == 6)); then
    theme=${cur[4]}
  fi
  if [[ -n $FONT_OPT ]]; then
    font="$(idx_of FONT_ID "$FONT_OPT")" || { echo "--font: sans or pixel" >&2; exit 2; }
  elif ((${#cur[@]} == 6)); then
    font=${cur[5]}
  fi
  return 0
}

network_service_prompt() {
  [[ -t 0 ]] && (( !YES && !UPDATE && !APPLY && !REPAIR )) && [[ -z $NETWORK_SERVICE_OPT ]] || return 0
  printf '\n%s\n  1) iwd — %s\n  2) NetworkManager — %s\n' \
    "$(t "служба Wi-Fi: выбери одну" "Wi-Fi service: choose one" "serviço Wi-Fi: escolha um")" \
    "$(t "текущий вариант, рекомендуется" "current option, recommended" "opção atual, recomendada")" \
    "$(t "самый распространённый вариант" "most common option" "opção mais comum")"
  local answer
  read -r -p "$(t "выбор [1]: " "choice [1]: " "escolha [1]: ")" answer || answer=""
  case ${answer,,} in
    2 | nm | networkmanager) NETWORK_SERVICE="networkmanager" ;;
    "" | 1 | iwd) NETWORK_SERVICE="iwd" ;;
    *) printf '%s\n' "$(t "неизвестный выбор — остаётся iwd" "unknown choice — keeping iwd" "opção desconhecida — mantendo iwd")"; NETWORK_SERVICE="iwd" ;;
  esac
}

pal_name() { t "${PAL_RU[$1]}" "${PAL_EN[$1]}" "${PAL_PT[$1]}"; }

