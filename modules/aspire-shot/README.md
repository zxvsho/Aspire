# aspire-shot

A screenshot tool for Wayland: the screen freezes, you select, mark up, copy or save, read the text
or a QR code off it. Area and screen capture work with Wayland compositors that provide layer-shell
and screencopy; selecting a window uses MangoWM's IPC. Part of the [Aspire Shell](https://github.com/zxvsho/aspire-shell),
and works on its own without the shell.

| neutral look (`plain`) | pixel look (`aspire`) |
|---|---|
| ![aspire-shot in the neutral look](.github/assets/plain.png) | ![aspire-shot in the pixel look](.github/assets/pixel.png) |

## What it does

- An area, a window (on MangoWM) or a whole screen, on every monitor at once, HiDPI and fractional
  scales included (1.25 cuts exactly what you selected).
- Marks: pen, frame, arrow, marker, mosaic to hide things, numbered dots, in six colours and three
  widths; undo and redo.
- A colour picker with a loupe: the colour under the cursor as `#rrggbb` into the clipboard.
- Text from the selection (tesseract, English and Russian on the same picture) and QR codes (zbar)
  into the clipboard.
- Copy, save into a folder, or «save as» through aspire-files' dialog (or zenity); a notification with
  a thumbnail and «open» and «folder» buttons.

## Install

**One file** (x86_64, glibc 2.34 or newer) and `grim` and `wl-clipboard` from your distribution:

```sh
curl -LO https://github.com/zxvsho/aspire-shell/releases/latest/download/aspire-shot
chmod +x aspire-shot
./aspire-shot install
```

No Rust and no root. `install` asks the language and the look, lists what it will change and writes
into `~/.local` only after your yes (`--yes` takes the defaults).

**From source** (Rust 1.89 or newer): `git clone https://github.com/zxvsho/aspire-shell`, then
`cargo build --release --locked` and `target/release/aspire-shot install`. The drawing library,
aspire-px, comes with the build from the [Aspire Shell](https://github.com/zxvsho/aspire-shell) repository.

`aspire-shot deps` lists what it uses: grim and wl-clipboard; optional tesseract with the `eng` and
`rus` data (text), zbar (QR), aspire-files or zenity («save as»). `aspire-shot uninstall` takes
everything back.

## Use

Bind it to a key in your compositor, for example in MangoWM (`~/.config/mango/bind.toml`):

```toml
[bind.default]
"Print" = "spawn_shell,aspire-shot"
"SHIFT+Print" = "spawn_shell,aspire-shot screen"
```

```sh
aspire-shot [area|window|screen] [--delay SECONDS]   # a second start closes the open overlay
aspire-shot ocr FILE                                 # the text of a picture to stdout
aspire-shot shot -o DIR                              # the overlay as PNG without Wayland
```

| Keys | |
|---|---|
| Space or Enter, Esc | done (copy and save as set below), cancel |
| Tab, W, F | area, window, screen in turn; the window; the screen under the cursor |
| 1 … 8 | select, pen, frame, arrow, marker, mosaic, number, colour picker |
| arrows, Shift+arrows | move the selection by 1 or 10 pixels |
| Ctrl+C | copy the selection; with nothing selected, the colour under the cursor |
| Ctrl+S | save as… |
| Ctrl+Z, Ctrl+Shift+Z or Ctrl+Y | undo, redo |

## Settings

`~/.config/aspire-shell/shot.json`:

| Key | Default | What |
|---|---|---|
| `dir` | empty | where to save; empty: `Pictures/Screenshots` |
| `copy`, `save` | `true`, `true` | what «done» does: into the clipboard, into the folder |
| `confirm` | `space` | `space`: done by Space or Enter; `instant`: as soon as you let go of the mouse |
| `loupe` | `true` | the magnifier next to the cursor |
| `notify` | `true` | a notification with the picture |
| `delay` | `3` | the seconds of the ◷ timer button |
| `prefix` | `aspire` | the start of the file name |

## Look and themes

Without any configuration it takes a neutral look: the system font, rounded corners, soft shadows,
light or dark as your system is set. Every part of it can be changed in two files:

| File | What |
|---|---|
| `~/.config/aspire-shell/style.json` | the look of every aspire program: write a theme once, all of them take it |
| `~/.config/aspire-shell/style.shot.json` | what aspire-shot does differently (only those keys) |

| Key | Values |
|---|---|
| `preset` | `plain` (neutral) or `aspire` (pixel art: whole pixels, notched corners, the Tiny5 font inside the binary) |
| `palette`, `accent` | `blood`, `ash`, `sakura`, `amber`, `venom`, `ice`, `dusk`; or any `#rrggbb`: the rest of the palette is made from it |
| `light` | `true` or `false`; absent: as the system |
| `corners`, `radius` | `notch`, `round` or `square`; the radius in pixels |
| `shadow`, `bevel` | `hard`, `soft` or `none`; a raised edge on buttons |
| `font` | a font family |
| `animations`, `animSpeed` | on or off; their length (0.5 fast, 2 slow) |
| `colors` | any of `bg panel surface surfaceHi codeBg border dim accent deep glow bright selection text textDim textFaint onAccent textHi ok warn` |
| `lang` | `ru`, `en`, `pt-BR`, `es`, `de`, `fr`, `uk`, `pl`; empty: as the system |

The overlay reads them at every start. Inside the aspire desktop the shell writes `style.json` itself
and has a «screenshots» settings tab for `shot.json`.

## License

MIT
