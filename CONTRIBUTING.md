# Contributing to aspire

Thanks for taking an interest in **aspire**!

## Philosophy

- **Zero toolkits, native pixels.** The shell and its services render directly in Rust to Wayland shared memory (`aspire-px`). Avoid launching external GTK/Qt windows when the feature belongs natively inside the shell.
- **Minimal dependencies and low RAM.** Keep `shell/Cargo.lock` lean and avoid background polling when event-driven APIs (`pactl subscribe`, D-Bus signals, `inotify`, compositor IPC) exist.
- **MangoWM-only integration.** Keep compositor IPC and window-management behavior specific to MangoWM; generic Wayland protocols may still be used for surfaces and capture.

## Building & Checking

Install the pixel fonts locally so offscreen layout tests (`shot --fit`) measure the exact glyphs:

```sh
mkdir -p ~/.local/share/fonts && cp fonts/*.ttf ~/.local/share/fonts/ && fc-cache -f
```

Run the full QA/check suite before opening a PR:

```sh
tools/qa.sh
# or for the full installer dry-run matrix too:
tools/check.sh
```

### Visual verification without Wayland

Render key panels in MangoWM mode and `aspire-agents` (`aspire` + `plain`) with a manifest:

```sh
tools/qa.sh --visual /tmp/aspire-qa
```

Or render specific targets offscreen to PNG:

```sh
shell/target/release/aspire-shell shot settings:sound settings:net popup:control --lang en -o /tmp/shots
```

Add `--fit` to check for clipped or overlapping text in any language.

## Translations & Documentation

- UI strings in Rust source are translated in `shell/src/i18n.rs` and `shell/src/i18n_*.rs`, or formatted with `tf!(ru, en, pt, args...)`.
- Public Markdown documentation is written in English. `aspire-dev check-docs` checks for Cyrillic prose and broken local links.
