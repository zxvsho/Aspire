# LOOM

Palette editor for Aspire dotfiles on Arch Linux with MangoWM. The GUI is built
with Rust and Slint. Its layout takes inspiration from Aether: the image is in
the center, extraction controls are on the left, and the inspector is on the right.

This README is the current user guide. See the [development guide](DESARROLLO.md)
and the [design specification](SPEC-LOOM.md) for additional details.

## Open the GUI

Find **LOOM** in MangoWM's application launcher (`Alt+Space`), or start it with
`loom-gui`. To build and install it for your user:

```sh
cd ~/.dots/aspire/loom
cargo build --release --locked -p loom-cli -p loom-gui --bin loom --bin loom-gui
bash scripts/install.sh
```

The installer copies binaries to `~/.local/bin` and registers `loom.desktop`
and its icon in the XDG data directory. The launcher adds `~/.local/bin` to
LOOM and Aspire's search path even if Mango does not include it in `PATH`. The
`^loom$` rule in `~/.config/mango/rule.toml` disables blur and fades and sets
opacity to 100% both focused and unfocused. Close any existing LOOM window
before launching the new version.

**Local** reads Aspire BG's wallpaper folder unless another folder is configured
in LOOM. Press `Ctrl+O` to open Local; selecting a thumbnail opens a large
preview before sending it to the editor. **Open file…** uses Zenity's GTK file
picker to choose a file directly. The selected folder is saved in preferences.
The preview keeps up to 1600 px on its longest side; extraction and wallpaper
application use the original. Wallhaven shows 24 results per page and loads
thumbnails in parallel.

## Create a Theme

1. Open an image in the editor or select a wallpaper in **Local**.
2. The default mode is **Dark** and the style is **Soft**, which preserves the
   image's hues while reducing saturation. You can also choose light or auto,
   as well as the algorithm and style. Press **Extract** (`Ctrl+E`) to create
   an editable palette. LOOM reuses the image analysis when the style changes.
3. Select a color to open its inspector, which supports hexadecimal,
   RGB/HSL/OKLCH channels, harmonies, and shades. Global adjustments are on
   the left. `Ctrl+Z` and `Ctrl+Y` undo and redo changes.
4. Enter a name and press **Save** (`Ctrl+S`). A YAML file is created in
   `$XDG_DATA_HOME/loom/themes` (default: `~/.local/share/loom/themes`). If the
   name already exists, the editor asks for another instead of overwriting it.

The GUI palette has **24 Base24 roles** (`base00`–`base17`). The editor can open
a Base16 scheme and fill in the eight additional roles in a copy. Extracting,
editing, and saving work without the `tinty` binary. Saving does not apply the
palette to the desktop.

## Apply, Customize, and Restore

- **Apply palette** (`Ctrl+Enter`) publishes colors and borders through Aspire.
  The menu on the right can apply the theme with the open image, change only
  the wallpaper, change only the borders, restore the previous theme from LOOM's
  history, or export the candidate as YAML.
- **Live** enables automatic palette publishing 750 ms after an edit. It starts
  disabled. Turning it off keeps the last published palette; use **Restore
  previous theme** to return to a registered theme. Live edits do not create a
  history entry for every change.
- **Targets and colors** shows shared `aspire-core` connections and registers
  new targets through `.tpl` files. Choose any Base24 sample for MangoWM focus
  and border, selection, or text colors. **Templates** changes an ANSI role
  (`color0`–`color15`) in an Aspire output: choose a file and role, then press
  **Use selected sample**. **Restore** returns to the inherited color. Both
  settings take effect the next time the palette is published.
- Wallpaper application uses the backend and monitor configured in
  `aspire-bg`. A combined-application history entry saves the image and the
  previous wallpaper known to Aspire. Restoring requires the original file to
  remain available.

## Dotfile Colors

When a palette is applied, `aspire-core` updates Favnyr's theme and selects the
variant that preserves the palette's background and text colors. LOOM uses the
same variant. Editing a candidate only changes the editor until the palette is
published.

## View Status

| View | Current features |
|---|---|
| Editor | Preview, Base24 extraction, per-channel and hex editing, adjustments, saving, and palette application. |
| Local | 28 thumbnails per page, name filter, sorting, and opening in the editor. |
| Themes | Local catalog of custom and Tinty themes, with separate source and variant filters. Imports YAML and opens schemes in the editor. |
| Wallhaven | Public API with no account required. SFW search, categories, sorting, minimum resolution, 28 thumbnails per page, and responsive S/M/L grid. Select a card to open the original. |
| Favorites | Open or remove saved themes and wallpapers. To add a wallpaper, open its image and select the star next to **Open…**. |

`SPEC-LOOM.md` preserves the design reference. The GUI does not reproduce every
Aether feature: image editing, multiple sample selection and dragging, or
editing template source. The CLI retains commands for renaming and deleting
custom themes.

```sh
loom --help
loom targets list
loom color templates
loom apply --only bordes --dry-run
loom apply --wallpaper /ruta/a/imagen.jpg --dry-run
```

## Validation

Slint 1.14's renderer could stop refreshing on Wayland after an unchanged
redraw. LOOM uses Slint 1.15.1, which includes the
[Winit fix](https://github.com/slint-ui/slint/commit/5c21a835f71d). The GUI
batches pending updates, limits stale work, and loads images outside the window
thread.

The **Local → preview → extraction → inspector → save → reopen from Themes**
flow was tested with MangoWM/Wayland clicks and a temporary `HOME`, without
Tinty or FFmpeg on `PATH`. The resulting YAML contains all 24 roles. Favorites,
RGB editing with Live, targets, preview at window sizes from 1672×992 down to
746×992 and maximized, and opacity with and without focus were also tested. In
Wallhaven, a second results page and opening the downloaded original in the
editor were checked. A 300-second continuous test completed 123 **Local → image
→ Editor** flows with Wayland pointer events and visual confirmation at each step.

With Aspire isolated, palette, wallpaper, and border publishing were tested,
along with returning to the previous app and restoring state when a template or
editor fails. In an isolated MangoWM session, a Base24 sample was selected in
**Targets and colors**, saved for focus, and checked in Mango. LOOM's wallpaper
and bar colors matched Favnyr's light theme variant while extraction started in
Dark mode. The test suite covers 28-image pagination, catalog separation,
custom targets, and publishing desktop overrides. LOOM passes 95 tests; one
manual measurement is marked ignored.
