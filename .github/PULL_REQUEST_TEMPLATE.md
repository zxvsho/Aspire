## Summary
- What changed and why?
- Related issue (if any): Closes #

## Visual verification (if UI changed)
Attach `aspire-shell shot <target>` before/after PNGs if applicable.

## Checklist
- [ ] `tools/check.sh --fast` passes (zero warnings, unit tests, `check-i18n`, `check-docs`, `shot --fit` across all 8 languages)
- [ ] `cargo clippy --workspace --all-targets --manifest-path shell/Cargo.toml -- -D warnings` is clean
- [ ] Any new user-facing text has translations in `shell/src/i18n.rs` and `i18n_*.rs`
- [ ] Public Markdown documentation is in English and `aspire-dev check-docs` passes
