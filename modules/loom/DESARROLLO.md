# LOOM: Development and Maintenance Guide

Use this file as the starting point when changing LOOM, by hand or with an AI. This README is the current user guide. `SPEC-LOOM.md` is the historical design reference; if it differs from the code or README, check the implementation before relying on a feature.

## Code Map

| Location | Responsibility |
|---|---|
| `loom-gui/src/main.rs` | Slint startup, Wayland identity `loom`, callbacks, and coordinator connections. |
| `loom-gui/src/app.rs` | `Action` → coordinator → `Work` → result → `Snapshot`. Loading, search, gallery, editing, edit history, and Live. |
| `loom-gui/ui/main.slint` | Navigation, editor, inspector, bottom bar, and apply menu. `ui/views/` contains Editor, Wallhaven, Local, Themes, Favorites, and About. |
| `loom-gui/ui/components.slint` | Shared controls, cards, and paginator; keeps the rest of the GUI's look consistent. |
| `loom-gui/src/thumbnail.rs`, `catalog.rs`, `theme.rs`, `theme_colors.rs` | Bounded image caches, local YAML indexes, and interface colors read from Aspire Shell. |
| `loom-core/src/` | Base24, extraction/adjustments, color, YAML, files, favorites, and the Aspire Shell apply handoff. |
| `loom-cli/src/` | Optional terminal entry point; reuses `loom-core`. |
| `assets/`, `scripts/install.sh` | Icons, XDG registration for `loom.desktop`, and local installation. |

## Invariants to Preserve

- The GUI does not perform I/O, network requests, or extraction in Slint callbacks. The coordinator and workers handle that work. Only one snapshot is dispatched to the UI thread, and the newest pending snapshot is kept. Preserve job IDs so stale results can be discarded.
- The GUI **Themes** catalog combines LOOM's saved YAML with YAML stored by Aspire Shell. Source and variant filters are independent. **Local** lists 28 images per page; **Themes** shows 12 schemes per page.
- The Wallhaven gallery requests 24 results per page and preserves the random-order seed. Thumbnail batches and original downloads use workers separate from page requests. Discard thumbnail results from earlier pages.
- Thumbnails are 256 px; editor previews are capped at 1200 px. Disk caches are capped at 32 MiB for thumbnails and 64 MiB for previews; the in-memory recent-image cache holds two images. Preserve worker-based decoding and cache limits.
- Local opens an image in a LOOM modal view and keeps its buffer when confirmed in the editor. The GUI uses `PreparedExtraction` to create one palette and reuses the analysis when the file, algorithm, and seed match. Its local palette workflow does not call Tinty.
- Saving writes Base16/Base24 YAML to `~/.local/share/loom/themes`. Applying passes that YAML to `aspire-shell theme yaml`; Aspire Shell alone persists the active palette and recolors the apps enabled in its own settings. Do not add shell config writes, target registries, or app-specific recoloring to LOOM.
- `theme_colors.rs` reads Aspire Shell's effective colors from `shell.json`; `theme.rs` reloads only when that file changes. Do not add an `aspire-core` or `aspire-graph` dependency for palette reading or watching.
- Do not downgrade Slint to 1.14: its renderer could request a Wayland callback without presenting the frame.

## Change and Validate

```sh
cargo fmt --manifest-path modules/loom/Cargo.toml --all
cargo clippy --locked --manifest-path modules/loom/Cargo.toml --workspace -- -D warnings
cargo test --locked --manifest-path modules/loom/Cargo.toml --workspace
cargo build --release --locked --manifest-path modules/loom/Cargo.toml
bash modules/loom/scripts/install.sh
```

When changing a control, check its Slint callback, Rust action, and snapshot data. Test the narrow window first, then the maximized window. To test applying or restoring, use a test `HOME` and XDG directories: Aspire Shell can change the active session theme and wallpaper.

Shortcuts are defined in `ui/main.slint`. User data is separate from installed binaries; do not reset history, favorites, or schemes during reinstall.
