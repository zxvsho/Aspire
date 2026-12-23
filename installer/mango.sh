# MangoWM comes from the distribution package manager; source builds are intentionally disabled.
# shellcheck shell=bash

mango_ok() {
  command -v mango >/dev/null 2>&1
}

mango_after() {
  ((UPDATE || APPLY)) && return 0
  mango_ok && return 0
  if ((DRY)); then
    if [[ -n ${MANGO_PACKAGE:-} ]]; then
      printf '  %s·%s MangoWM will be installed as %s using %s (latest version in enabled repositories)\n' "$A" "$R" "$MANGO_PACKAGE" "$PM"
    else
      printf '  %s·%s No MangoWM package is mapped for %s; source builds are disabled\n' "$A" "$R" "$FAM"
    fi
    return 0
  fi
  if [[ -n ${MANGO_PACKAGE:-} ]]; then
    warn "MangoWM package '$MANGO_PACKAGE' was requested through $PM but the 'mango' command is still missing; check enabled repositories and package installation logs."
  else
    warn "MangoWM has no package mapping for $FAM. Source builds are disabled; install MangoWM with your distribution's package manager, then rerun the Aspire installer."
  fi
  FAILED+=("MangoWM")
  return 1
}