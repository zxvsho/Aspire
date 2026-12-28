# LOOM

Optional Base16/Base24 theme editor for Aspire Shell. LOOM creates, edits, and
saves local YAML palettes; Aspire Shell is responsible for applying them and
recoloring supported applications. Its retro-styled interface follows the
active shell palette. The GUI uses Rust and Slint.

This README is the current user guide. See the [development guide](DESARROLLO.md)
for architecture and maintenance details. `SPEC-LOOM.md` is a historical
design document and may describe superseded integrations.

## Open the GUI

Find **LOOM** in your application launcher, or start it with `loom-gui`. From
the repository root, build and install it for your user:

```sh
cargo build --release --locked --manifest-path modules/loom/Cargo.toml
bash modules/loom/scripts/install.sh
```

The installer copies binaries to `~/.local/bin` and registers `loom.desktop`
and its icon in the XDG data directory. Close any existing LOOM window before
launching an updated version.

**Local** reads Aspire Shell's configured wallpaper folder unless another folder is
configured in LOOM. Press `Ctrl+O` to open Local; selecting a thumbnail opens a large
preview before sending it to the editor. **Open file…** uses Zenity's GTK file
picker to choose a file directly. The selected folder is saved in preferences.
The preview keeps up to 1200 px on its longest side; extraction resamples to at
most 400 px per side and 50,000 pixels, while wallpaper application uses the
original. Wallhaven loads thumbnails in parallel.

## Create a Theme

1. Open an image in the editor or select a wallpaper in **Local**.
2. The default mode is **Dark** and the style is **Faithful**. Extraction uses
   OKLab median-cut with a chromatic salience boost, following Aether's
   wallpaper pipeline; **Soft** and the other styles remain available. You can
   also choose light or auto. Press **Extract** (`Ctrl+E`) to create an editable
   palette. LOOM reuses the image analysis when the style changes.
3. Select a color to open its inspector, which supports hexadecimal,
   RGB/HSL/OKLCH channels, harmonies, and shades. Global adjustments are on
   the left. `Ctrl+Z` and `Ctrl+Y` undo and redo changes.
4. Enter a name and press **Save** (`Ctrl+S`). A YAML file is created in
   `$XDG_DATA_HOME/loom/themes` (default: `~/.local/share/loom/themes`). If the
   name already exists, the editor asks for another instead of overwriting it.
   Aspire Shell reads saved palettes in **Settings → Color → Themes**.

The GUI palette has **24 Base24 roles** (`base00`–`base17`). The editor can open
a Base16 scheme and fill in the eight additional roles in a copy. Extracting,
generation, editing, and saving use LOOM's local palette logic and do not need
Tinty. YAML is the saved source of truth; importing/exporting uses the same
Base16/Base24 format.

The optional CLI can still read existing Tinty catalogs for compatibility,
but LOOM no longer invokes Tinty to generate or apply a theme.

## Apply, Customize, and Restore

- **Apply palette** (`Ctrl+Enter`) asks Aspire Shell to apply LOOM's YAML. The
  shell owns palette activation and recoloring; LOOM does not write shell
  settings or manage application targets. The menu can apply the palette with
  the open image, change only the wallpaper, restore the previous theme, or
  export the candidate as YAML. Application failures are shown in LOOM.
- **Live** enables automatic palette publishing 750 ms after an edit. It starts
  disabled. Turning it off keeps the last published palette; use **Restore
  previous theme** to return to a registered theme. Live edits do not create a
  history entry for every change.

Editing a candidate only changes LOOM's preview until it is applied or saved.

## View Status

| View | Current features |
|---|---|
| Editor | Preview, Base24 extraction, per-channel and hex editing, adjustments, saving, and palette application. |
| Local | 28 thumbnails per page, name filter, sorting, and opening in the editor. |
| Themes | Local LOOM and Aspire YAML catalog, with source and variant filters. Imports YAML and opens palettes in the editor. |
| Wallhaven | Public API with no account required. SFW search, categories, sorting, minimum resolution, 28 thumbnails per page, and responsive S/M/L grid. Select a card to open the original. |
| Favorites | Open or remove saved themes and wallpapers. To add a wallpaper, open its image and select the star next to **Open…**. |

The CLI remains available for local theme and extraction workflows:

```sh
loom --help
```

## Validation

Slint 1.14's renderer could stop refreshing on Wayland after an unchanged
redraw. LOOM uses Slint 1.15.1, which includes the
[Winit fix](https://github.com/slint-ui/slint/commit/5c21a835f71d). The GUI
batches pending updates, limits stale work, and loads images outside the window
thread.

The test suite covers extraction contrast, YAML round-trips, theme storage,
Wallhaven behavior, and GUI worker behavior. Build and focused tests:

```sh
cargo test --offline --manifest-path modules/loom/Cargo.toml -p loom-core -p loom-gui
```
