# Ready binaries instead of a compiler. A release carries one archive (tools/dist.sh) that runs on every
# glibc distribution: downloading it takes a minute where a build takes minutes and gigabytes. Used when
# this tree is exactly a release and the archive is available; its signature is required unless
# updateVerify is explicitly off. Anything else (another CPU, musl, the development branch,
# --from-source) goes on to the build as before.
# shellcheck shell=bash

PREBUILT=0 PREBUILT_DIR="" PREBUILT_ASSET=""
# the newest glibc the archive asks for
GLIBC_NEED=2.35

prebuilt_where() { printf '%s' "${PREBUILT_FROM:-${ASPIRE_PREBUILT_URL:-https://github.com/zxvsho/Aspire/releases/download/v$(cat "$ROOT/VERSION")}}"; }
glibc_ok() {
  local v
  v="$(getconf GNU_LIBC_VERSION 2>/dev/null | awk '{print $2}')"
  [[ -n $v ]] && ver_ge "$v" "$GLIBC_NEED"
}
# the file at the release's address, or a folder given with --prebuilt
prebuilt_has() { # file
  local from
  from="$(prebuilt_where)"
  if [[ $from == *://* ]]; then
    curl -fsSIL --proto '=https,file' --proto-redir '=https' --connect-timeout 5 --max-time 10 -o /dev/null "$from/$1" 2>/dev/null
  else
    [[ -f $from/$1 ]]
  fi
}
prebuilt_get() { # file, where to put it
  local from
  from="$(prebuilt_where)"
  if [[ $from == *://* ]]; then
    curl -fsSL --proto '=https,file' --proto-redir '=https' --connect-timeout 10 --retry 2 -o "$2" "$from/$1"
  else
    cp -- "$from/$1" "$2"
  fi
}
allow_unsigned_prebuilt() {
  if [[ ${ASPIRE_ALLOW_UNSIGNED_PREBUILT+x} ]]; then
    [[ $ASPIRE_ALLOW_UNSIGNED_PREBUILT == 1 ]]
    return
  fi
  local policy
  policy="$(json_field "$SET_JSON" updateVerify 2>/dev/null || true)"
  [[ ${policy:-auto} == off ]]
}
# decided before anything else: the package list depends on it (no compiler when nothing is compiled)
prebuilt_init() {
  PREBUILT=0
  ((FROM_SOURCE || UNINSTALL)) && return 0
  local asked=0
  [[ -n $PREBUILT_FROM ]] && asked=1
  if [[ "$(uname -m)" != x86_64 ]] || ! glibc_ok; then
    ((asked)) && { echo "--prebuilt: needs x86_64 and glibc $GLIBC_NEED or newer" >&2; exit 2; }
    return 0
  fi
  local ver
  ver="$(cat "$ROOT/VERSION")"
  # the archive is built from a release: another commit or a tree with edits is built from itself
  if ((!asked)); then
    [[ "$(git -C "$ROOT" describe --tags --exact-match --match 'v[0-9]*' HEAD 2>/dev/null)" == "v$ver" && -n "$(src_rev "$ROOT")" ]] || return 0
  fi
  PREBUILT_ASSET="aspire-$ver-x86_64-linux.tar.gz"
  if ! prebuilt_has "$PREBUILT_ASSET"; then
    ((asked)) && { echo "--prebuilt: no $PREBUILT_ASSET at $(prebuilt_where)" >&2; exit 2; }
    return 0
  fi
  if ! allow_unsigned_prebuilt && ! prebuilt_has SHA256SUMS.sig; then
    ((asked)) && { echo "--prebuilt: SHA256SUMS.sig is missing at $(prebuilt_where)"; exit 2; }
    return 0
  fi
  PREBUILT=1
  # known up front: the steps run in subshells and share nothing but files
  PREBUILT_DIR="$CACHE/prebuilt/${PREBUILT_ASSET%.tar.gz}"
}
# the compiler is needed for source builds
needs_compiler() { ((!PREBUILT)); }

# verify the signed checksum when required, then verify the archive against it
prebuilt_verify() { # folder
  local d=$1 keys="$ROOT/keys/allowed_signers" who
  if [[ -s $d/SHA256SUMS.sig ]]; then
    if ! grep -qvE '^[[:space:]]*(#|$)' "$keys" 2>/dev/null; then
      echo "release signing keys are missing ($keys)"
      return 1
    fi
    who="$(ssh-keygen -Y find-principals -f "$keys" -s "$d/SHA256SUMS.sig" 2>/dev/null | head -n1)"
    if [[ -z $who ]] || ! ssh-keygen -q -Y verify -f "$keys" -I "$who" -n aspire-release -s "$d/SHA256SUMS.sig" <"$d/SHA256SUMS" >/dev/null 2>&1; then
      echo "the signature of the ready binaries does not check out"
      return 1
    fi
  elif ! allow_unsigned_prebuilt; then
    echo "the ready binaries of this release carry no signature"
    return 1
  else
    echo "warning: using unsigned ready binaries by explicit updateVerify=off policy"
  fi
  # the archive's own line, compared by hand: `sha256sum -c --ignore-missing` passes an archive the list
  # does not name at all, and busybox's sha256sum knows no such flag
  local want got
  want="$(awk -v f="$PREBUILT_ASSET" '$2 == f || $2 == "*" f || $2 == "./" f { print $1; exit }' "$d/SHA256SUMS")"
  got="$(sha256sum "$d/$PREBUILT_ASSET" 2>/dev/null | cut -d' ' -f1)"
  [[ -n $want && $want == "$got" ]] || { echo "the ready binaries do not match their checksum"; return 1; }
}
prebuilt_fetch() {
  local dl="$CACHE/prebuilt-dl" ex="$CACHE/prebuilt"
  rm -rf -- "$dl" "$ex"
  mkdir -p "$dl" "$ex"
  echo "$PREBUILT_ASSET"
  prebuilt_get "$PREBUILT_ASSET" "$dl/$PREBUILT_ASSET" || { echo "could not download $PREBUILT_ASSET"; return 1; }
  prebuilt_get SHA256SUMS "$dl/SHA256SUMS" || { echo "could not download SHA256SUMS"; return 1; }
  prebuilt_get SHA256SUMS.sig "$dl/SHA256SUMS.sig" 2>/dev/null || rm -f -- "$dl/SHA256SUMS.sig"
  prebuilt_verify "$dl" || return 1
  tar -xzf "$dl/$PREBUILT_ASSET" --no-same-owner -C "$ex" || return 1
  rm -rf -- "$dl"
  [[ -x $PREBUILT_DIR/bin/aspire-shell ]] || { echo "the archive holds no aspire-shell"; return 1; }
}
# the chosen binaries go to the same place a build leaves them; do_install_bins swaps them in
prebuilt_take() { # binary
  install -Dm755 "$PREBUILT_DIR/bin/$1" "$CACHE/target/release/$1" || return 1
  printf 'prebuilt-%s\n' "$(cat "$ROOT/VERSION")" >"$CACHE/built-$1"
}
do_prebuilt_bins() {
  local id repo
  ((APPLY)) || { prebuilt_take aspire-shell && prebuilt_take aspire-agents; } || return 1
  for id in files view play shot login; do
    on "$id" || continue
    repo="$(m_repo "$id")" && prebuilt_take "$repo" || return 1
  done
  if on loom; then
    prebuilt_take loom && prebuilt_take loom-gui || return 1
  fi
  rm -rf -- "$CACHE/prebuilt"
  return 0
}
