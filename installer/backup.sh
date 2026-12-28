# The rollback point: before an update, a change of modules or a repair, the binaries and the files
# the installer rewrites are copied to ~/.local/state/aspire-shell/snapshots/<date>. An update that fails after
# it began changing things puts everything back by itself; `aspire-shell update rollback` and Settings →
# updates use the newest one. `paths` lists every file with its class: G (generated: a rollback puts it
# back) or U (yours: only the automatic restore right after a failed run touches it). A file that did
# not exist at the snapshot is removed on restore. Three snapshots are kept.
# shellcheck shell=bash

SNAP_ROOT="$STATE/snapshots"
SNAP_KEEP=3

# every file the installer may write outside its own cache, one per line
snapshot_list() {
  local data="${XDG_DATA_HOME:-$HOME/.local/share}" b n src
  for b in aspire-shell aspire aspire-files aspire-view aspire-play aspire-shot loom loom-gui aspire-agents; do printf 'G %s\n' "$BIN/$b"; done
  printf 'G %s\n' "$CFG/xdg-desktop-portal/mango-portals.conf" "$CFG/xdg-desktop-portal/sway-portals.conf" "$CFG/ohmyposh/aspire-dinamico.omp.json" \
    "$CFG/environment.d/60-aspire-path.conf" "$CFG/fontconfig/conf.d/50-aspire-pixel.conf" "$STATE/install.json" \
    "$HOME/.zshrc" "$CFG/starship.toml" \
    "$data/applications/aspire-files.desktop" "$data/applications/aspire-view.desktop" "$data/applications/aspire-play.desktop" "$data/applications/aspire-shot.desktop" "$data/applications/loom.desktop" \
    "$data/xdg-desktop-portal/portals/aspire.portal" "$data/xdg-desktop-portal/portals/aspire-agents.portal" \
    "$data/dbus-1/services/org.freedesktop.impl.portal.desktop.aspire.service" \
    "$data/dbus-1/services/org.freedesktop.impl.portal.desktop.aspireagents.service" \
    "$data/dbus-1/services/org.freedesktop.FileManager1.service"
  while IFS= read -r -d '' src; do printf 'G %s\n' "$CFG/mango/${src#"$ROOT/config/mango/"}"; done < <(find "$ROOT/config/mango" -type f -print0)
  printf 'U %s\n' "$CFG/aspire-shell/shell.json" "$CFG/aspire-shell.json" "$CFG/mimeapps.list"
}

# on btrfs the copy costs nothing; busybox cp has no --reflink
snap_copy() { cp -a --reflink=auto -- "$1" "$2" 2>/dev/null || cp -a -- "$1" "$2"; }
do_snapshot() {
  local d="$SNAP_ROOT/$STAMP" cls p
  mkdir -p "$d/files" || return 1
  snapshot_list >"$d/paths"
  while read -r cls p; do
    [[ -e $p || -L $p ]] || continue
    mkdir -p "$d/files${p%/*}" && snap_copy "$p" "$d/files$p" || return 1
  done <"$d/paths"
  # what was installed, for the list of rollback points
  printf '%s\n' "$(json_field "$STATE/install.json" version 2>/dev/null)" >"$d/version"
  printf '%s\n' "$d" >"$CACHE/snapshot-now"
  # the oldest go
  local old
  while IFS= read -r old; do rm -rf -- "$old"; done < <(ls -1d "$SNAP_ROOT"/*/ 2>/dev/null | sed 's:/$::' | sort | awk -v k="$SNAP_KEEP" '{ a[NR] = $0 } END { for (i = 1; i <= NR - k; i++) print a[i] }')
  return 0
}

# the run's own snapshot, right after a failure: everything back, your settings too
snapshot_restore() {
  local d cls p
  d="$(cat "$CACHE/snapshot-now" 2>/dev/null)"
  [[ -n $d && -s $d/paths ]] || return 1
  while read -r cls p; do
    if [[ -e $d/files$p || -L $d/files$p ]]; then
      mkdir -p "${p%/*}" && snap_copy "$d/files$p" "$p.aspire-new" && mv -f -- "$p.aspire-new" "$p" || return 1
    else
      rm -f -- "$p"
    fi
  done <"$d/paths"
  # the binaries are the old ones again: the next run must not think this source is installed
  rm -rf -- "$STATE/built"
  rm -f -- "$CACHE/snapshot-now"
  rm -rf -- "$d"
}

# only over an installed Aspire Shell: there is something to go back to
plan_snapshot() { [[ -f $INSTALLED && -x $BIN/aspire-shell ]] && add "$(t "точка отката" "rollback point" "ponto de restauração")" do_snapshot; return 0; }
