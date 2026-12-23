#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
bin_dir="${HOME}/.local/bin"
data_dir="${XDG_DATA_HOME:-${HOME}/.local/share}"
icon_dir="${data_dir}/icons/hicolor"
applications_dir="${data_dir}/applications"

for binary in loom loom-gui; do
    source="${root}/target/release/${binary}"
    if [[ ! -x "${source}" ]]; then
        printf 'Missing release binary: %s\n' "${source}" >&2
        exit 1
    fi
done

install -Dm755 "${root}/target/release/loom" "${bin_dir}/loom"
install -Dm755 "${root}/target/release/loom-gui" "${bin_dir}/loom-gui"
install -Dm644 "${root}/assets/loom.svg" "${icon_dir}/scalable/apps/loom.svg"
install -Dm644 "${root}/assets/loom-symbolic.svg" "${icon_dir}/symbolic/apps/loom-symbolic.svg"
install -Dm644 "${root}/assets/loom.desktop" "${applications_dir}/loom.desktop"

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "${icon_dir}"
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "${applications_dir}"
fi
