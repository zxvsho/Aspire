# The package names of every distro family, the package manager (a refresh,
# an install that drops names a release lacks and goes on) and what the chosen components still miss
# (packages-needed: an update has no sudo, the shell offers one command for it). NixOS has no lists:
# flake.nix with its NixOS and Home Manager modules is the way there.
# shellcheck shell=bash

# MangoWM — compositor; base — what the shell and the session use at runtime (git and ssh-keygen:
# sources and their signatures); build — to compile the shell; apps — the terminal and the everyday
# tools, with the base; extras — optional terminal apps and Chromium; drives — udisks2 and gvfs (drives, phones, network shares), with aspire-files or
# the shell (its automount, aspire-agents); files — aspire-files' thumbnails and archives; play — libmpv for aspire-play; shot — text
# and QR from screenshots; look — the Qt/GTK theme; games — GameMode and MangoHud.
packages_for_family() {
P_mango=()
P_mango_extra=()
P_login=(greetd)
P_extras=()
P_network=()
case "$FAM" in
  arch)
    P_mango=(mangowm)
    P_login=(greetd greetd-agreety)
    P_mango_extra=(xorg-xwayland xdg-desktop-portal-wlr xdg-desktop-portal-gtk)
    P_base=(polkit gnome-keyring pipewire pipewire-pulse wireplumber libpulse bluez bluez-utils
      cliphist wl-clipboard grim brightnessctl playerctl git openssh noto-fonts noto-fonts-cjk noto-fonts-emoji
      power-profiles-daemon libxkbcommon pam fontconfig curl xdg-utils mpd rmpc)
    P_build=(rust gcc pkgconf libxkbcommon pam)
    P_apps=(kitty foot btop wlsunset zsh shadow zsh-autosuggestions zsh-syntax-highlighting)
    P_drives=(udisks2 gvfs gvfs-mtp gvfs-gphoto2 gvfs-afc gvfs-smb)
    P_files=(ffmpegthumbnailer libarchive)
    P_play=(mpv)
    P_look=(qt6ct adw-gtk-theme)
    P_games=(gamemode mangohud)
    P_shot=(tesseract tesseract-data-eng tesseract-data-rus zbar)
    ;;
  fedora)
    P_mango=(mango)
    P_mango_extra=(xorg-x11-server-Xwayland xdg-desktop-portal-wlr xdg-desktop-portal-gtk)
    P_base=(polkit gnome-keyring pipewire pipewire-pulseaudio wireplumber pulseaudio-utils bluez
      cliphist wl-clipboard grim brightnessctl playerctl git openssh-clients google-noto-sans-fonts google-noto-sans-cjk-fonts
      google-noto-color-emoji-fonts tuned-ppd libxkbcommon pam fontconfig curl xdg-utils mpd rmpc)
    P_build=(rust cargo gcc pkgconf-pkg-config libxkbcommon-devel pam-devel)
    P_apps=(kitty foot btop wlsunset zsh shadow-utils zsh-autosuggestions zsh-syntax-highlighting)
    P_drives=(udisks2 gvfs gvfs-mtp gvfs-gphoto2 gvfs-afc gvfs-smb gvfs-fuse)
    P_files=(ffmpegthumbnailer bsdtar)
    P_play=(mpv-libs)
    P_look=(qt6ct adw-gtk3-theme)
    P_games=(gamemode mangohud)
    P_shot=(tesseract tesseract-langpack-eng tesseract-langpack-rus zbar)
    ;;
  debian)
    P_mango_extra=(xwayland xdg-desktop-portal-wlr xdg-desktop-portal-gtk)
    P_base=(polkitd gnome-keyring pipewire pipewire-pulse wireplumber pulseaudio-utils bluez
      cliphist wl-clipboard grim brightnessctl playerctl git openssh-client fonts-noto-core fonts-noto-cjk fonts-noto-color-emoji
      power-profiles-daemon libxkbcommon0 libpam0g fontconfig curl xdg-utils mpd rmpc)
    P_build=(cargo rustc gcc pkg-config libxkbcommon-dev libpam0g-dev)
    P_apps=(kitty foot btop wlsunset zsh passwd zsh-autosuggestions zsh-syntax-highlighting)
    P_drives=(udisks2 gvfs gvfs-backends gvfs-fuse)
    P_files=(ffmpegthumbnailer libarchive-tools)
    P_play=(libmpv2)
    P_look=(qt6ct adw-gtk3)
    P_games=(gamemode mangohud)
    P_shot=(tesseract-ocr tesseract-ocr-eng tesseract-ocr-rus zbar-tools)
    ;;
  suse)
    P_mango_extra=(xwayland xdg-desktop-portal-wlr xdg-desktop-portal-gtk)
    P_base=(polkit gnome-keyring pipewire pipewire-pulseaudio wireplumber pulseaudio-utils bluez
      cliphist wl-clipboard grim brightnessctl playerctl git openssh-clients google-noto-sans-fonts google-noto-sans-cjk-fonts
      noto-coloremoji-fonts power-profiles-daemon libxkbcommon0 pam fontconfig curl xdg-utils mpd rmpc)
    P_build=(rust cargo gcc pkgconf libxkbcommon-devel pam-devel)
    P_apps=(kitty foot btop wlsunset zsh shadow zsh-autosuggestions zsh-syntax-highlighting)
    P_drives=(udisks2 gvfs gvfs-backends gvfs-backend-afc gvfs-fuse)
    P_files=(ffmpegthumbnailer bsdtar)
    P_play=(libmpv2)
    P_look=(qt6ct gtk3-metatheme-adwaita)
    P_games=(gamemode mangohud)
    P_shot=(tesseract-ocr tesseract-ocr-traineddata-eng tesseract-ocr-traineddata-rus zbar)
    ;;
  void)
    P_mango=(mangowc)
    P_mango_extra=(xorg-server-xwayland xdg-desktop-portal-wlr xdg-desktop-portal-gtk)
    P_base=(polkit gnome-keyring pipewire wireplumber pulseaudio-utils bluez
      cliphist wl-clipboard grim brightnessctl playerctl git openssh noto-fonts-ttf noto-fonts-cjk noto-fonts-emoji
      power-profiles-daemon libxkbcommon pam fontconfig curl xdg-utils mpd rmpc)
    P_build=(rust cargo gcc pkg-config libxkbcommon-devel pam-devel)
    P_apps=(kitty foot btop wlsunset zsh shadow zsh-autosuggestions zsh-syntax-highlighting)
    P_drives=(udisks2 gvfs gvfs-mtp gvfs-gphoto2 gvfs-afc gvfs-smb)
    P_files=(ffmpegthumbnailer bsdtar)
    P_play=(mpv)
    P_look=(qt6ct adw-gtk3)
    P_games=(gamemode MangoHud)
    P_shot=(tesseract-ocr tesseract-ocr-eng tesseract-ocr-rus zbar)
    ;;
  alpine)
    P_login=(greetd greetd-agreety)
    P_mango_extra=(xwayland xdg-desktop-portal-wlr xdg-desktop-portal-gtk)
    P_base=(polkit gnome-keyring pipewire pipewire-pulse wireplumber pulseaudio-utils bluez
      cliphist wl-clipboard grim brightnessctl playerctl git openssh-keygen font-noto font-noto-cjk font-noto-emoji
      power-profiles-daemon libxkbcommon linux-pam fontconfig curl xdg-utils mpd rmpc)
    P_build=(rust cargo gcc musl-dev pkgconf libxkbcommon-dev linux-pam-dev)
    P_apps=(kitty foot btop wlsunset zsh shadow zsh-autosuggestions zsh-syntax-highlighting)
    P_drives=(udisks2 gvfs gvfs-mtp gvfs-gphoto2 gvfs-afc gvfs-smb gvfs-fuse)
    P_files=(ffmpegthumbnailer libarchive-tools)
    P_play=(mpv-libs)
    P_look=(qt6ct adw-gtk3)
    P_games=(gamemode mangohud)
    P_shot=(tesseract-ocr tesseract-ocr-data-rus zbar)
    ;;
  gentoo)
    P_mango=(gui-wm/mangowm)
    P_mango_extra=(x11-base/xwayland gui-libs/xdg-desktop-portal-wlr sys-apps/xdg-desktop-portal-gtk)
    P_base=(sys-auth/polkit gnome-base/gnome-keyring media-video/pipewire media-video/wireplumber
      net-wireless/bluez gui-apps/cliphist gui-apps/wl-clipboard gui-apps/grim
      app-misc/brightnessctl media-sound/playerctl dev-vcs/git net-misc/openssh x11-misc/xdg-utils media-fonts/noto media-fonts/noto-cjk media-fonts/noto-emoji
      sys-power/power-profiles-daemon x11-libs/libxkbcommon sys-libs/pam net-misc/curl mpd rmpc)
    P_build=(virtual/rust virtual/pkgconfig)
    P_apps=(x11-terms/kitty gui-apps/foot sys-process/btop gui-apps/wlsunset app-shells/zsh sys-apps/shadow app-shells/zsh-autosuggestions app-shells/zsh-syntax-highlighting)
    P_drives=(sys-fs/udisks gnome-base/gvfs)
    P_files=(media-video/ffmpegthumbnailer app-arch/libarchive)
    P_play=(media-video/mpv)
    P_look=(gui-apps/qt6ct x11-themes/adw-gtk3)
    P_games=(games-util/gamemode games-util/mangohud)
    P_shot=(app-text/tesseract media-gfx/zbar)
    ;;
  *)
    P_mango_extra=(xdg-desktop-portal-wlr xdg-desktop-portal-gtk) ;;
esac
case "$FAM:$NETWORK_SERVICE" in
  arch:iwd) P_network=(iwd) ;;
  arch:networkmanager) P_network=(networkmanager) ;;
  fedora:iwd) P_network=(iwd) ;;
  fedora:networkmanager) P_network=(NetworkManager) ;;
  debian:iwd) P_network=(iwd) ;;
  debian:networkmanager) P_network=(network-manager) ;;
  suse:iwd) P_network=(iwd) ;;
  suse:networkmanager) P_network=(NetworkManager) ;;
  void:iwd) P_network=(iwd) ;;
  void:networkmanager) P_network=(NetworkManager) ;;
  alpine:iwd) P_network=(iwd) ;;
  alpine:networkmanager) P_network=(networkmanager) ;;
  gentoo:iwd) P_network=(net-wireless/iwd) ;;
  gentoo:networkmanager) P_network=(net-misc/networkmanager) ;;
esac
case "$FAM" in
  arch | fedora | debian | suse | void | alpine)
    P_extras=(htop yazi wiremix impala bluetui kew chromium)
    ;;
  gentoo)
    # Do not enable overlays for the apps that are not in the official Portage tree.
    P_extras=(sys-process/htop media-sound/wiremix net-wireless/bluetui www-client/chromium)
    ;;
esac
MANGO_PACKAGE="${P_mango[0]:-}"
}
# name: packages, one list per line: tools/ci-distro.sh checks that each exists in the repositories
print_packages() {
  local a
  printf 'family: %s\n' "$FAM"
  for a in P_mango P_mango_extra P_base P_network P_build P_apps P_extras P_drives P_files P_play P_shot P_login P_look P_games; do
    declare -n arr=$a
    printf '%s: %s\n' "$a" "${arr[*]}"
  done
}

# ── the packages of the chosen components, one step, one transaction (root: it comes first) ───
wanted_packages() {
  local p
  if ((!APPLY)) && on core; then
    printf '%s\n' "${P_base[@]}" "${P_network[@]}" "${P_apps[@]}"
    printf '%s\n' "${P_mango_extra[@]}" "${P_mango[@]}"
  fi
  # a working toolchain (rustup included) is kept: only the libraries and pkg-config are added.
  # Ready binaries: nothing is compiled, no compiler needed
  if needs_compiler; then
    for p in "${P_build[@]}"; do
      case "$p" in rust | rustc | cargo | virtual/rust) rust_ok && continue ;; esac
      printf '%s\n' "$p"
    done
  fi
  { on files || on core; } && printf '%s\n' "${P_drives[@]}"
  on files && printf '%s\n' "${P_files[@]}"
  on play && printf '%s\n' "${P_play[@]}"
  on shot && printf '%s\n' "${P_shot[@]}"
  on login && printf '%s\n' "${P_login[@]}"
  on look && printf '%s\n' "${P_look[@]}"
  on games && printf '%s\n' "${P_games[@]}"
  on extras && printf '%s\n' "${P_extras[@]}"
  return 0
}
plan_packages() {
  ((SUDO)) || return 0
  local list=() p
  while IFS= read -r p; do [[ -n $p ]] && list+=("$p"); done < <(wanted_packages | awk '!seen[$0]++')
  ((${#list[@]})) || return 0
  add "$(t "пакеты: обновить списки" "packages: refresh index" "pacotes: atualizar índice")" pm_refresh
  add "$(t "пакеты системы:" "system packages:" "pacotes do sistema:") ${#list[@]}" pkgs "${list[@]}"
  return 0
}

# ── package manager ─────────────────────────────────────────────────────────
pm_refresh() {
  case $PM in
    apt) $SU apt-get update ;;
    zypper) $SU zypper --non-interactive refresh ;;
    xbps) $SU xbps-install -Sy ;;
    apk) $SU apk update ;;
    *) true ;;
  esac
}
pm_install() {
  case $PM in
    pacman) $SU pacman -S --needed --noconfirm "$@" ;;
    dnf) $SU dnf install -y "$@" ;;
    rpm-ostree) $SU rpm-ostree install --idempotent --allow-inactive "$@" ;;
    apt) $SU env DEBIAN_FRONTEND=noninteractive apt-get install -y "$@" ;;
    zypper) $SU zypper --non-interactive install --no-recommends "$@" ;;
    xbps) $SU xbps-install -y "$@" ;;
    apk) $SU apk add "$@" ;;
    emerge) $SU emerge --noreplace --quiet-build "$@" ;;
    *) return 1 ;;
  esac
}
# whole list at once; if the batch fails (a name this distro lacks), one by one. A step that could
# not install a single package failed: the package manager itself is in trouble (see explain)
pkgs() {
  (($#)) || return 0
  local n0
  rm -f -- "$CACHE/packages-stale"
  n0="$(wc -l <"$LOG" 2>/dev/null || echo 0)"
  pm_install "$@" && return 0
  # the mirrors no longer have the files this index names: it is older than they are (Arch and CachyOS
  # sync it only with a full upgrade, which is the user's to run). One by one would fail the same way
  # for many minutes and leave half a desktop: stop here, nothing is installed (explain says what to do)
  if tail -n +"$((n0 + 1))" "$LOG" 2>/dev/null | grep -qE 'failed retrieving file|404 +Not Found|Failed to fetch|Status code: 404'; then
    : >"$CACHE/packages-stale"
    echo "the package index is out of date"
    return 1
  fi
  # usually one name this release does not have (Alpine: cliphist, qt6ct): drop what the
  # repositories lack and try the rest at once again; one by one only if that fails too
  local p have=() good=0
  if pkg_avail_known; then
    for p; do
      if pkg_avail "$p"; then have+=("$p"); else echo "$p" >>"$MISSING_F"; echo "not in the repositories: $p"; fi
    done
    ((${#have[@]})) || return 1
    pm_install "${have[@]}" && return 0
  else
    have=("$@")
  fi
  echo "batch failed, installing one by one"
  for p in "${have[@]}"; do
    if pm_install "$p"; then good=$((good + 1)); else echo "$p" >>"$MISSING_F"; fi
  done
  ((good > 0))
}

# ── packages the chosen components want but the system lacks ───────────────
# An update runs without sudo: it cannot install what a new version needs (night light, OCR,
# GameMode…). It writes the package manager and the names to $STATE/packages-needed; `aspire-shell doctor`
# and settings → updates show one command and run it in a terminal (the password stays there).
# Only names the repositories have: one that is not packaged here is no use in the command.
pkg_has() {
  case $PM in
    pacman) pacman -T "$1" >/dev/null 2>&1 ;;
    dnf | rpm-ostree | zypper) rpm -q --whatprovides "$1" >/dev/null 2>&1 ;;
    apt) dpkg-query -W -f='${Status}' "$1" 2>/dev/null | grep -q "install ok installed" ;;
    xbps) xbps-query "$1" >/dev/null 2>&1 ;;
    apk) apk info -e "$1" >/dev/null 2>&1 ;;
    *) return 0 ;;
  esac
}
# pkg_avail can answer for this package manager (Gentoo and atomic Fedora: not without root/network)
pkg_avail_known() { [[ $PM == pacman || $PM == dnf || $PM == apt || $PM == zypper || $PM == xbps || $PM == apk ]]; }
pkg_avail() {
  case $PM in
    pacman) pacman -Si "$1" >/dev/null 2>&1 ;;
    dnf) dnf -q -C info "$1" >/dev/null 2>&1 || dnf -q info "$1" >/dev/null 2>&1 ;;
    apt) [[ -n "$(apt-cache policy "$1" 2>/dev/null | sed -n 's/^ *Candidate: //p' | grep -v '(none)')" ]] ;;
    zypper) zypper --no-refresh -q se -x "$1" >/dev/null 2>&1 ;;
    xbps) xbps-query -R "$1" >/dev/null 2>&1 ;;
    apk) [[ -n "$(apk search -e "$1" 2>/dev/null)" ]] ;;
    rpm-ostree) return 0 ;;
    *) return 1 ;;
  esac
}
do_need_pkgs() {
  local f="$STATE/packages-needed" want=() need=() p
  if wants core; then
    want+=("${P_mango_extra[@]}")
    want+=("${P_mango[@]}")
  fi
  wants core && want+=("${P_base[@]}")
  # the terminal and the everyday tools came with the first install; an update does not bring them back
  wants core && ((!UPDATE)) && want+=("${P_apps[@]}")
  { wants files || wants core; } && want+=("${P_drives[@]}")
  wants files && want+=("${P_files[@]}")
  wants play && want+=("${P_play[@]}")
  wants shot && want+=("${P_shot[@]}")
  wants login && want+=("${P_login[@]}")
  wants games && want+=("${P_games[@]}")
  wants look && want+=("${P_look[@]}")
  wants extras && want+=("${P_extras[@]}")
  [[ -n $PM && $PM != nix && $PM != emerge ]] || { rm -f "$f"; return 99; }
  for p in "${want[@]}"; do
    pkg_has "$p" && continue
    grep -qx -- "$p" "$MISSING_F" 2>/dev/null && continue
    pkg_avail "$p" && need+=("$p")
  done
  if ((${#need[@]})); then
    mkdir -p "$STATE"
    printf 'pm %s\npkgs %s\n' "$PM" "${need[*]}" >"$f"
    echo "missing: ${need[*]}"
  else
    rm -f "$f"
  fi
}
