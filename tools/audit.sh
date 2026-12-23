#!/usr/bin/env bash
# Known vulnerabilities in the crates Aspire builds with: `cargo audit` (the RustSec advisory database)
# over the lock file of this workspace (the shell, aspire-px, aspire-agents, aspire-dev) and of every local module
# under modules/aspire-*. Needs the network for the database
# and cargo-audit itself (`cargo install cargo-audit --locked`); changes nothing.
# Usage: tools/audit.sh [--deny-warnings]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MODS="${ASPIRE_MODULES_DIR:-$ROOT/modules}"
ARGS=()
[[ ${1:-} == --deny-warnings ]] && ARGS+=(--deny warnings)
if ! cargo audit --version >/dev/null 2>&1; then
  echo "audit: cargo-audit is missing: cargo install cargo-audit --locked" >&2
  exit 2
fi
locks=("$ROOT/shell/Cargo.lock")
for d in "$MODS"/aspire-*/; do
  d=${d%/}
  [[ -f $d/Cargo.lock ]] && locks+=("$d/Cargo.lock")
done
bad=0
for l in "${locks[@]}"; do
  printf '\n── %s\n' "${l#"$ROOT/"}"
  cargo audit --file "$l" "${ARGS[@]}" || bad=1
done
if ((bad)); then
  printf '\naudit: advisories above: update the crate (cargo update -p NAME in that tree), then tools/check.sh\n' >&2
  exit 1
fi
printf '\naudit: no known vulnerabilities in %d lock files\n' "${#locks[@]}"
