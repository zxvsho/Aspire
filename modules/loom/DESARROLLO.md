# LOOM: Development and Maintenance Guide

Use this file as the starting point when changing LOOM, by hand or with an AI. This README is the current user guide. `SPEC-LOOM.md` is the historical design reference; if it differs from the code or README, check the implementation before relying on a feature.

## Code Map

| Location | Responsibility |
|---|---|
| `loom-gui/src/main.rs` | Slint startup, Wayland identity `loom`, callbacks, and coordinator connections. |
| `loom-gui/src/app.rs` | `Action` → coordinator → `Work` → result → `Snapshot`. Loading, search, gallery, editing, edit history, Live, and preferences. |
| `loom-gui/ui/main.slint` | Navigation, central layout, inspector, bottom bars, and menus. `ui/views/` contains Editor, Wallhaven, Local, Themes, Favorites, Targets, and About. |
| `loom-gui/ui/components.slint` | Shared controls, cards, and paginator; keeps the rest of the GUI's look consistent. |
| `loom-gui/src/thumbnail.rs`, `catalog.rs`, `theme.rs` | Image buffers, local/Tinty indexes, and interface colors read from Aspire. |
| `loom-core/src/` | Base24, extraction/adjustments, color, YAML, files, and favorites. `wallhaven.rs` uses the API, and `apply.rs` publishes through Aspire. |
| `loom-cli/src/` | Terminal entry point and commands; reuses `loom-core`. |
| `../core/src/theme_engine.rs`, `color_settings.rs`, `mango_config.rs` | Shared publishing with Aspire, template generation and transactions, preferences, and MangoWM border integration. |
| `assets/`, `scripts/install.sh` | Icons, XDG registration for `loom.desktop`, and local installation. |

## Invariants to Preserve

- The GUI does not perform I/O, network requests, or extraction in Slint callbacks. The coordinator and workers handle that work. Only one snapshot is dispatched to the UI thread, and the newest pending snapshot is kept. Preserve job IDs so stale results can be discarded.
- The **Themes** catalog combines `Store::list_themes()` with `Tinty::list_all()`. Source and variant filters are independent. **Local** lists 28 images per page; **Themes** shows 12 schemes per page.
- The Wallhaven gallery requests 24 results per page and preserves the random-order seed. Thumbnail batches and original downloads use workers separate from page requests. Discard thumbnail results from earlier pages.
- The edited palette has 24 roles. The GUI starts with `Mode::Auto` and `Style::Faithful`. When publishing, Aspire selects the Favnyr variant whose background matches the applied palette. LOOM watches Aspire's palette with `aspire_graph::theme_watch` and reloads it through `aspire_core::colors::load_theme_colors()`.
- The preview uses up to 1600 px on its longest side and SIMD Lanczos3 scaling. The original is retained for extraction and applying. **Fit** uses `contain`; **Fill** uses `cover`. The folder chosen in Local is stored in `wallpaper_folder`. Native Zenity dialogs use the `LOOM —` prefix for the MangoWM rule. `assets/loom.svg` is the desktop icon: `scripts/install.sh` installs it into `hicolor`, and `loom.desktop` references it with `Icon=loom`.
- Local opens an image in a LOOM modal view and keeps its buffer when confirmed in the editor. The GUI uses `PreparedExtraction` to create one palette and reuses the analysis when the file, algorithm, and seed match. The Tinty catalog samples `tinty list --json` and reads YAML when colors are missing or a theme is opened.
- Integrated apps are enabled in `~/.config/color-engine/settings.toml`; enabled terminals respect existing configuration files. `overrides.focus` and `overrides.border` affect `focus_color` and `border_color`; the other roles feed Aspire's theme engine. Per-template ANSI overrides live in `template_ansi`.
- `aspire_core::targets` brings together consumers, publishers, templates, and reloads. A Rust app can consume the palette with `aspire_core::colors::load_theme_colors()`; to integrate it into the catalog, use that module's registry, not the LOOM GUI. Custom targets are imported to `~/.config/theme-engine/loom-targets/` through the same API. Aspire publishes its output under `current/` without executing the template. Disabling a custom target skips its output and preserves the original.
- The `^loom$` rule lives in `~/.config/mango/rule.toml`. Do not downgrade Slint to 1.14: its software renderer could request a Wayland callback without presenting the frame.

## Change and Validate

```sh
cd ~/.dots/aspire/loom
cargo fmt --all
cargo clippy --locked --workspace -- -D warnings
cargo test --locked --workspace
cargo run --locked -p loom-gui --bin headless_layout -- /tmp/opencode/loom-layout
cargo build --release --locked -p loom-cli -p loom-gui --bin loom --bin loom-gui
bash scripts/install.sh
```

When changing a control, check its Slint callback, Rust action, and snapshot data. Test the narrow window first, then the maximized window. To test applying or restoring, use a test `HOME`, test XDG directories, and a separate compositor: Aspire can change the session theme and wallpaper. Avoid calling the real backend with permission to signal processes in the main session during an isolated test.

Shortcuts are defined in `ui/main.slint`. User data is separate from installed binaries; do not reset history, favorites, or schemes during reinstall.
