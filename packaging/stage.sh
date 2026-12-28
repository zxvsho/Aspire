#!/usr/bin/env bash
# Put the ready binaries where a system-wide package wants them. For packagers: PKGBUILD, .deb, RPM,
# ebuild call it with the package's root in --destdir. A home-folder install is install.sh's job.
#   stage.sh --prefix /usr --destdir "$pkgdir" [--managed] [--only aspire-shell|aspire-files|…]
# --managed leaves the mark that hands updates to the package manager (the updater stays off).
set -euo pipefail
shopt -u patsub_replacement 2>/dev/null || true
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX=/usr DESTDIR="" MANAGED=0 ONLY=""
while (($#)); do
  case $1 in
    --prefix) PREFIX="${2:?}"; shift ;;
    --destdir) DESTDIR="${2:?}"; shift ;;
    --managed) MANAGED=1 ;;
    --only) ONLY="${2:?}"; shift ;;
    *) echo "usage: stage.sh --prefix DIR [--destdir DIR] [--managed] [--only PROGRAM]" >&2; exit 2 ;;
  esac
  shift
done
D="$DESTDIR$PREFIX"
want() { [[ -z $ONLY || $ONLY == "$1" ]]; }
service() { # the source file, the program it starts
  local to="$D/share/dbus-1/services/${1##*/}" content
  install -d "${to%/*}"
  content="$(<"$1")"
  printf '%s\n' "${content//@BIN@/$PREFIX/bin/$2}" >"$to"
  chmod 644 "$to"
}
licence() { install -Dm644 "$HERE/LICENSE" "$D/share/licenses/$1/LICENSE"; }
M="$HERE/modules"
if want aspire-shell; then
  install -Dm755 "$HERE/bin/aspire-shell" "$D/bin/aspire-shell"
  ln -sfn aspire-shell "$D/bin/aspire"
  # starts the shell at first login when the compositor config does not launch it yet
  install -Dm644 "$HERE/config/autostart/aspire-shell.desktop" "$DESTDIR/etc/xdg/autostart/aspire-shell.desktop"
  install -Dm644 -t "$D/share/fonts/aspire-shell" "$HERE"/fonts/*.ttf "$HERE"/fonts/*.otf
  install -Dm644 -t "$D/share/licenses/aspire-shell" "$HERE"/fonts/OFL-*.txt
  install -Dm644 -t "$D/share/aspire-shell" \
    "$HERE/config/kitty/aspire.conf" \
    "$HERE/config/fontconfig/50-aspire-pixel.conf" \
    "$HERE/config/portal/mango-portals.conf"
  install -Dm644 -t "$D/share/aspire-shell/mango" \
    "$HERE/config/mango/aspire-shell.toml" \
    "$HERE/config/mango/aspire-rule.toml"
  install -Dm644 -t "$D/share/aspire-shell/themes/base16" "$HERE"/assets/themes/base16/*.yaml "$HERE/assets/themes/base16/NOTICE"
  install -Dm644 -t "$D/share/aspire-shell/themes/base16/LICENSES" "$HERE"/assets/themes/base16/LICENSES/*.txt
  install -Dm644 "$HERE/config/fontconfig/50-aspire-pixel.conf" "$D/share/fontconfig/conf.avail/50-aspire-pixel.conf"
  ((MANAGED)) && install -Dm644 /dev/null "$D/share/aspire-shell/package-managed"
  licence aspire-shell
  # the shell's services (polkit window, automount) are part of the shell's package
  install -Dm755 "$HERE/bin/aspire-agents" "$D/bin/aspire-agents"
fi
for m in aspire-files aspire-view aspire-play aspire-shot; do
  want "$m" || continue
  install -Dm755 "$HERE/bin/$m" "$D/bin/$m"
  licence "$m"
  [[ -f $M/$m/config/$m.desktop ]] && install -Dm644 "$M/$m/config/$m.desktop" "$D/share/applications/$m.desktop"
done
if want loom; then
  install -Dm755 "$HERE/bin/loom" "$D/bin/loom"
  install -Dm755 "$HERE/bin/loom-gui" "$D/bin/loom-gui"
  install -Dm644 "$M/loom/assets/loom.desktop" "$D/share/applications/loom.desktop"
  install -Dm644 "$M/loom/assets/loom.svg" "$D/share/icons/hicolor/scalable/apps/loom.svg"
  install -Dm644 "$M/loom/assets/loom-symbolic.svg" "$D/share/icons/hicolor/symbolic/apps/loom-symbolic.svg"
  licence loom
fi
if want aspire-greet; then
  install -Dm755 "$HERE/bin/aspire-greet" "$D/bin/aspire-greet"
  licence aspire-greet
  install -Dm644 -t "$D/share/aspire-greet/fonts" \
    "$HERE/fonts/Tiny5.ttf" "$HERE/fonts/DotGothic16-Regular.ttf" \
    "$HERE/fonts/OFL-tiny5.txt" "$HERE/fonts/OFL-dotgothic16.txt"
fi
if want aspire-files; then
  install -Dm644 "$M/aspire-files/config/aspire.portal" "$D/share/xdg-desktop-portal/portals/aspire.portal"
  service "$M/aspire-files/config/org.freedesktop.impl.portal.desktop.aspire.service" aspire-files
  # no org.freedesktop.FileManager1 here: Nautilus owns that system file, and «show in folder» for every
  # app is each person's choice (`aspire-files install` asks and puts it into the home folder)
fi
