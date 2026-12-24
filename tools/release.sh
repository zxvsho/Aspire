#!/usr/bin/env bash
# Cut a signed release: tag v$(cat VERSION) with the Aspire release SSH key and push it.
# The dist workflow (.github/workflows/dist.yml) then builds the assets on Debian 12,
# signs SHA256SUMS with the ASPIRE_RELEASE_SSH_KEY secret (the same key as
# keys/allowed_signers, namespace aspire-release) and publishes the GitHub release.
# Prerequisites (once, in this clone):
#   git config gpg.format ssh
#   git config user.signingkey ~/.ssh/aspire_release
#   gh secret set ASPIRE_RELEASE_SSH_KEY --repo zxvsho/Aspire < ~/.ssh/aspire_release
# Usage: tools/release.sh [--dry-run]   (--dry-run prints the steps, changes nothing)
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
VER="$(cat VERSION)"
TAG="v$VER"
DRY=0
[[ ${1:-} == --dry-run ]] && DRY=1

fail() { echo "release: $*" >&2; exit 1; }
step() { printf '\e[1m── %s\e[0m\n' "$1"; }
run() { if ((DRY)); then echo "+ $*"; else "$@"; fi; }

step "check version and keys"
echo "version $VER (tag $TAG)"
grep -qvE '^[[:space:]]*(#|$)' keys/allowed_signers || fail "keys/allowed_signers holds no key"
[[ "$(git config gpg.format || true)" == ssh ]] || fail "set git config gpg.format ssh (see header)"
[[ -n "$(git config user.signingkey || true)" ]] || fail "set git config user.signingkey to the release key (see header)"

step "check tree"
if ((DRY)); then
  git status --porcelain | head -20
else
  git diff --quiet && git diff --cached --quiet || fail "working tree is not clean; commit first"
  [[ "$(git rev-parse --abbrev-ref HEAD)" == main ]] || fail "releases are cut from main"
  git fetch origin --tags --quiet
  git rev-parse -q --verify "refs/tags/$TAG" >/dev/null && fail "tag $TAG already exists locally"
  git ls-remote --exit-code --tags origin "refs/tags/$TAG" >/dev/null 2>&1 && fail "tag $TAG already exists on origin"
  [[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main)" ]] || fail "HEAD is not origin/main; push first"
fi

step "signed tag"
run git tag -s "$TAG" -m "Aspire Shell $VER"
if (( ! DRY )); then
  step "verify signature against keys/allowed_signers"
  git -c gpg.ssh.allowedSignersFile="$ROOT/keys/allowed_signers" tag -v "$TAG"
fi

step "push tag (CI builds, signs and publishes the release)"
run git push origin "$TAG"
((DRY)) || echo "watch: gh run watch --repo zxvsho/Aspire"
