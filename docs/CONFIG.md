# Configuration reference

Everything the settings window changes is a key in a plain JSON file; editing the file by hand
works the same and is picked up live. A key with a bad value falls back to its default (the rest
of the file is kept), unknown keys are ignored: `aspire-shell config check` lists both.

| File | Owner | Edit by hand |
|---|---|---|
| `~/.config/aspire-shell/shell.json` | the shell; aspire-files, aspire-view and `aspire recolor` read the look from it | yes, live |
| `~/.config/aspire-shell/files.json` | aspire-files | yes (read at start) |
| `~/.config/aspire-shell/style.json`, `style.<module>.json` | the look of every module (the shell writes it from settings → look) | yes |
| `~/.config/aspire-shell/scripts/` | **you**: bar modules and widgets from scripts | yes |
| `~/.config/aspire-shell/themes/`, `templates/` | **you**: saved themes, recolouring templates | yes |
| `~/.config/mango/config.toml` | **you**: MangoWM's main configuration | yes |
| `~/.config/mango/bind.toml` | MangoWM shortcuts; Aspire adds or updates only its managed bindings | yes |
| `~/.config/mango/monitor.toml`, `tag.toml` | MangoWM monitor positions and per-monitor tags | yes |
| `~/.config/mango/aspire-shell.toml`, `aspire-rule.toml` | Aspire's window, focus and application-rule settings | yes |
| `/var/lib/aspire-greet/look/` | the shell: what the login screen is drawn from (`look.json`: palette, language, monitors, layouts; `wall.png`: the wallpaper), yours since the install | no, rewritten |
| `/var/lib/aspire-greet/log/` | the login screen: `greet.log` (its starts and compositor messages), `last` (how the last start went) | no, read with `aspire login status` / `log` |
| `~/.local/state/aspire-shell/palette.json` | the shell: the derived palette other apps are coloured from | no |
| `~/.config/xdg-desktop-portal/mango-portals.conf` | the shell (settings → services); user-owned files without the Aspire header are left alone | through the settings |
| `~/.local/state/aspire-shell/install.json` | the installer and `tools/deploy.sh`: version, commit, source, components | no |
| `~/.local/state/aspire-shell/update.json` | the last update check | no |

## The terminal

`aspire` is the same binary as `aspire-shell` (a link in `~/.local/bin`): without a command it
prints the help instead of starting the shell. `aspire help <command>` explains one command.

```sh
aspire open settings:updates                # a panel: launcher clipboard settings[:tab] power lock walls screenshot cal sound media net bt sys profile tray weather privacy
aspire palette | aspire palette ash | aspire palette '#3a9fd0' | aspire palette wallpaper
aspire palette show | aspire palette export NAME   # every colour with its hex (the {{names}} of templates); the palette as a saved theme
aspire wallpaper ~/Pictures/x.png           # no path: the palette's pixel wallpaper
aspire restart                              # restart the shell (refuses while a game has focus; --force)
aspire status                               # shell, portal, the compositor, last update check
aspire doctor                               # programs, D-Bus services, config: what is missing and what it costs
aspire doctor games                         # ntsync, gamemode, MangoHud: what is there, one command for the rest
aspire report [-o FILE]                     # versions, doctor, this boot's journal, configs in a tar.gz for an issue (secrets scrubbed)
aspire setup [STEP]                         # the first-run setup again: language, look, bar, MangoWM, modules
aspire ocr FILE                             # text from an image, the same recognition as «text» in the screenshot overlay (needs tesseract)
aspire theme export FILE | import FILE|URL  # the look as one file: palette, effects, fonts, bar, widgets, wallpaper (never commands); an imported theme is kept in your themes, a URL must be https
aspire theme save [NAME] | list | apply NAME | remove NAME   # your themes in ~/.config/aspire-shell/themes (settings → color → themes); save with no name names it after the palette
aspire templates [force NAME]                # render your templates and print what came out of each (force overwrites one changed by hand)
aspire backup [save [LABEL] | restore FILE] # backups of every setting in ~/.local/share/aspire-shell/backups (one a day by itself; settings → backups)
aspire icons [NAME | auto | add PATH]        # icon sets: list them, switch (auto: the system's), install your own from an archive or a folder into ~/.local/share/icons
aspire cursor [NAME | aspire | system | size N | add PATH]   # cursors: the aspire pixel one, any installed set, system (leave alone); the size; your own set
aspire export FILE | import FILE [--yes]    # every setting as one file; custom keys and bar scripts only with --yes; before an import the current state goes to ~/.local/state/aspire-shell/before-import-*.json (undo: aspire import that file --yes)
aspire login sync                           # give the login screen the shell's look now (the shell does it on every change)
aspire login status | log | preview         # the login screen: installed, greetd enabled, its last start; its log; it over the desktop (password aspire or Esc)
aspire clean [--dry-run] [--all]            # remove the build cache (MangoWM sources, the shell's target, prebuilt downloads: gigabytes); --all also drops thumbnails and caches; --force also drops a tree with your patch work
aspire version                              # every part with the installed commit
aspire update [check|apply|list|to X.Y.Z|rollback|status|log|need]
aspire msg <command>                        # raw shell command (aspire help msg)
aspire msg launcher TEXT                    # the launcher with the text typed in: ?setting, /file, >command (for a key)
aspire msg bright up|down|+N|-N|N           # brightness: the laptop screen, else the monitor in focus over DDC/CI (the brightness keys)
aspire msg control                          # the control center (Mod+A)
aspire-shell msg timer 10m tea               # persistent timer; also accepts 1h30m and 1:30, timer off cancels all
aspire-shell msg pick-color                  # select a screen pixel and copy its hex colour (grim + slurp)
aspire-shell outside [list | off]            # list Aspire-managed app/cursor/portal edits; off backs up and reverts only those edits
aspire-shell config list                    # every key = value; * marks what differs from the default
aspire-shell config get dockPins
aspire-shell config set dockSide '"left"'   # VALUE is JSON; a bare word is taken as a string
aspire-shell config set animSpeed 0.7
aspire-shell config reset dockSide          # one key back to its default
aspire-shell config reset                   # the whole file (the old one is kept as .json.bak)
aspire-shell config check                   # bad values and unknown keys
aspire-shell config lite-auto               # lite mode on if this machine is weak or virtual (the installer runs it)
aspire-shell binds list | print | write     # keybindings
```

## MangoWM only

Aspire Shell integrates exclusively with MangoWM. It reads monitors, tags and clients through `mmsg`
and dispatches compositor actions through the same IPC. Wayland protocols provide the shell surfaces,
session locking and screen capture; they are not adapters for other compositors.

Settings → Screens detects MangoWM outputs and lets you choose their relative positions. Settings →
Windows writes Aspire-specific focus, spacing and rule values to `~/.config/mango/aspire-shell.toml`
and `aspire-rule.toml`; MangoWM remains responsible for each tag's layout and floating state. Key
bindings are stored in `~/.config/mango/bind.toml`.

The installer selects MangoWM as its compositor and uses a distribution package when available. It
does not install, detect or configure Niri, Hyprland, Sway or a generic wlroots compositor. The
standalone `aspire-shot` module can capture a region or screen with Wayland protocols; choosing an
individual window uses MangoWM's IPC.

## The look of every module

Every module reads `~/.config/aspire-shell/style.json`; the aspire shell writes that file from its settings
(settings → look), without the shell it is yours. `~/.config/aspire-shell/style.<module>.json` (`files`
`view` `play` `shot` `agents` `setup`) holds only what one module does differently. Without any of
them a module is neutral and follows the system's light or dark theme. `ASPIRE_STYLE` names another
file for one run. The files are reread when they change.

| Key | Values | Meaning |
|---|---|---|
| `preset` | `plain`, `aspire` | the base: neutral or the pixel look; everything below overrides it |
| `accent`, `palette` | `#rrggbb`, a preset id | the colour every tone is derived from |
| `light` | `true`, `false` | absent: as the system |
| `corners` | `notch`, `round`, `square` | panel and button corners |
| `radius` | pixels | panel corner radius with `round` |
| `shadow` | `hard`, `soft`, `none` | shadow under panels |
| `reveal` | `fade`, `none`, `dither`, `scan`, `noise`, `wipe`, `blocks` | how panels appear |
| `font` | a font family | empty: `sans` with `plain`, Tiny5 with `aspire` |
| `iconPixel`, `iconTheme` | `true`, `false`; a theme name | app icons |
| `animations`, `animSpeed` | `true`, `false`; a number | on or off, speed |
| `wallpaperCmd` | a command with `{}` | «set as wallpaper» outside the aspire shell, e.g. `swww img {}` |
| `lang` | `ru`, `en`, `pt-BR`, `es`, `de`, `fr`, `uk`, `pl` | empty: as the system |
| `colors` | an object of `#rrggbb` | any of `bg` `panel` `surface` `surfaceHi` `codeBg` `border` `dim` `accent` `deep` `glow` `bright` `selection` `text` `textDim` `textFaint` `onAccent` `textHi` `ok` `warn` |

## shell.json

### Colour and look

| Key | Default | Meaning |
|---|---|---|
| `palette` | `"blood"` | preset: `blood` `ash` `sakura` `amber` `venom` `ice` `dusk` |
| `accent` | `""` | own accent `#rrggbb`; empty: the preset's |
| `preset` | `"aspire"` | the style of every module: `aspire` (pixel) or `plain` (neutral), [details](#the-look-of-every-module) |
| `corners`, `shadow` | `""` | `notch` `round` `square`; `hard` `soft` `none`; empty: from the style |
| `radius` | `-1` | corner radius in pixels; `-1`: from the style |
| `colors` | `{}` | your colours over those derived from the accent |
| `tint` | `1.0` | how strongly the graphite takes the accent's hue |
| `glass` | `0.78` | panel opacity, 0.15 (glass) … 1 (solid); lower values are raised to 0.15, where panels would be all but invisible |
| `lift` | `0.0` | panel brightness: 0 near-black graphite, 1 noticeably lighter |
| `inner` | `1.0` | opacity of cards, graphs and fields inside panels |
| `dim` | `0.5` | dim behind menus and settings |
| `blurShell`, `blurTerm` | `true` | MangoWM blur under the shell's panels / terminals |
| `animations` | `true` | Bayer dissolve, panel motion; off everywhere when false |
| `lite` | `false` | lite mode for weak and virtual machines (old laptops, VMs, software rendering): no blur, no shell or compositor window animations, opaque inactive windows; the settings above stay as they are and come back when it is off. A fresh install turns it on by itself on a VM, without GPU acceleration, on pre-2011 Intel graphics or with ≤ 4 GB and ≤ 4 threads (`config lite-auto`); `aspire doctor` says why |
| `animSpeed` | `1.0` | duration multiplier: 0.5 faster, 2 slower |
| `light` | `false` | light theme: paper instead of graphite, the accent deepened until it reads; `aspire recolor` switches GTK (adw-gtk3, `prefer-light`), Qt, KDE, kitty, btop, the cursor and the light icon variant with it |
| `reveal` | `"dither"` | how panels appear: `dither` (Bayer 4×4), `scan` (interlaced lines), `noise`, `wipe` (diagonal with a dithered edge), `blocks` (Bayer, double cells) |
| `revealGrain` | `1` | cell size of the reveal, 1–4 |
| `animClose` | `true` | panels close with the reveal backwards; off: they vanish at once |
| `anims` | `{}` | each group of panels its own animation (settings → animations): keys `windows`, `popups`, `menus`, `notifs`, `widgets`, `dock`, each `{"open": "", "close": "", "speed": 1.0, "motion": true}`; `open`/`close` = a `reveal` pattern or `none`, empty = as everywhere |
| `scanlines` | `false` | every second line of the shell's panels a little darker, like an old monitor |
| `wallEngine` | `true` | Aspire's wallpaper layer; turn it off to let an external app draw animated wallpapers and release Aspire's decoded image and layer buffers. The selected `wallpaper` path is kept for when you turn it back on |
| `wallpaper` | `~/.local/share/aspire-shell/wallpapers/aspire-retro.png` | bundled Aspire Retro wallpaper; an empty legacy value migrates here. Choose another image in settings, or disable `wallEngine` for an external animated wallpaper |
| `wallDir` | `""` | the folder the wallpaper picker shows as a grid (settings → wallpaper → pick, `aspire open walls`; set by settings → wallpaper → folder, by a folder typed into the path field or by the picker's «folder…» button); empty: `~/Pictures/Wallpapers` (or `wallpapers`), else the folder of the current wallpaper, else `~/Pictures`. Thumbnails share aspire-files' cache `~/.cache/aspire-shell/thumbs` |
| `wallPickerCarousel` | `false` | reopen the wallpaper picker in its last grid or carousel mode |
| `wallPickerSelection` | `""` | selected wallpaper path to restore in the picker; `@generated` selects the palette-generated wallpaper |
| `wallPickerGridTop` | `0` | first visible row to restore when the picker opens in grid mode |
| `lastSettingsTab` | `"color"` | the last settings tab to reopen |
| `lastSettingsColorPage` | `0` | color subpage to reopen: `0` palette, `1` themes, `2` apps |
| `wallFit` | `"fill"` | `fill`: cover the screen, crop the rest; `fit`: the whole image, margins in the background colour |
| `wallPixel` | `1` | pixel cells of your image: 1 as is, 2…8 → cells of 2, 3, 4, 6, 8, 12, 16 px |
| `wallTone` | `""` | colouring of your image: `""` as is, `tint` the accent's shades, `palette` palette tones with Bayer dithering |
| `wallDim` | `0.0` | darken the wallpaper towards the background colour, 0…0.8 |
| `wallAccent` | `false` | take the accent from your image, again with every new one; the whole palette follows it (background, panels, borders, the 16 terminal colours, every recoloured program and template). Settings → color → «palette from the wallpaper» or `aspire palette wallpaper`; picking a colour by hand (also `aspire config set accent`) turns it off |
| `wallScheme` | `tonal` | how the wallpaper's colour becomes the accent: `tonal`, `vibrant` (the most saturated hue), `content` (as in the picture), `muted`, `mono` |
| `templatesOff` | `[]` | your templates that are switched off (file names in `~/.config/aspire-shell/templates`) |
| `themeGtk4` | `true` | GTK 4 / libadwaita apps (Nautilus, GNOME apps) in the palette too; off: their own look, the rest of GTK still recoloured |
| `wallSkwd` | `false` | the wallpaper comes from [skwd-wall](https://github.com/liixini/skwd-wall): the shell reads what it writes (`~/.cache/skwd-wall-v2/last-wallpaper.json`, `colors.json`; `SKWD_WALL_V2_CACHE` and `paths.cache` respected) and changes nothing in its config. On a monitor where skwd-wall draws (pictures by skwd-paper, videos and scenes by skwd-wall-vk, transitions; detected from its Wayland layer) the shell hides its own wallpaper; otherwise (skwd-wall's pick-only mode) the shell draws the picked image itself in its cells and tones, a video or scene by its preview frame. The lock and login screens show the same picture. The MangoWM config gets the layer rule that puts skwd-paper's overview backdrop behind the workspaces |
| `wallSkwdColors` | `true` | with `wallSkwd`: the accent is skwd-wall's `primary` and the theme follows its background (light or dark), so a palette made in its theme designer recolours the whole rice |
| `iconTheme` | `""` | the icon set (settings → look → app icons, `aspire icons`): the shell and aspire's apps use it, and so do GTK and Qt when they are restyled; empty: the one the system already uses |
| `iconPixel` | `true` | app icons as clean pixel art: the icon is drawn large, averaged down to a grid of 16–30 cells (2 px cells in the dock), in 5–10 of its own colours with a dark outline, no dithering |
| `iconTint` | `false` | pixel icons in four tones of the palette instead of their own colours |
| `lang` | `""` | `ru`, `en`, `pt-BR`, `es`, `de`, `fr`, `uk`, `pl`, or empty to follow `LC_ALL`, `LC_MESSAGES`, then `$LANG`; locale names such as `pt_BR.UTF-8`, `pt` or `de_AT` are also accepted; a line not translated yet shows in English |
| `themeApps` | all of them | the other programs `aspire recolor` recolours (settings → color → apps, the installer's `--restyle`): `gtk`, `qt`, `kitty`, `zed` (generates and selects the Zed theme), `vscode` (generates and selects a local theme for Code, VSCodium, Cursor, and Windsurf), plus `btop`, Firefox menus, MangoHud, foot, cava, starship, Oh My Posh, Yazi, and htop. Zed and Code remember the previous theme setting and restore it when their integration is turned off; changing the editor theme manually while enabled is preserved. A program left out is not touched. Up to 2.6 it was `appThemes` (foot, cava and starship only), read once and carried over |
| `themeAppsVersion` | managed by Aspire | one-time migration marker for the `themeApps` integrations |
| `defaultTerminal` | `""` | the terminal the shell opens (launcher terminal entries, installs, updates): `""` uses `$TERMINAL` from the compositor or the first one installed (settings → system → defaults) |
| `defaultBrowser` | `""` | browser selected in settings; Super+B launches that app directly, while `""` uses the system default |
| `defaultEditor` | `""` | the editor made the default for `text/plain` when selected; `""` leaves the system association |
| `defaultFiles` | `"aspire-files"` | what opens folders: `aspire-files` or `system` (xdg-open) |
| `networkBackend` | `"iwd"` | Wi-Fi preference: `iwd`, `networkmanager` or `auto`; Aspire falls back to the available backend if the preferred one is unavailable |
| `launcherStyle` | `"classic"` | the committed launcher layout; choose a preview in Settings → Desktop → Launcher, then apply it to commit |

### Apps in the palette colours

MangoWM's window borders and the login screen always follow the palette; GTK, Qt and KDE, Zed, Code,
kitty, btop, Firefox-family menus, MangoHud, foot, cava, starship and Oh My Posh do when they are
in `themeApps` (all of them unless you untick some). Your templates remain managed separately. For any other
app write a template: a file in `~/.config/aspire-shell/templates` that is the app's colour config with
`{{accent}}`, `{{bg}}`, `{{text}}`, `{{color0}}`…`{{color15}}` and the other palette names
(`.strip` drops the `#`, `.rgb` gives `r, g, b`), plus a line saying where it goes and, if the app
can reload, whom to signal. Every palette change renders it again, and so does any change in the
templates folder (the shell looks every 5 s). It is written only under `~/.config`,
`~/.local/share` or `~/.cache`, never over a file you changed by hand, and not at all while it
names a colour the palette does not have (a typo would break the app's config); files ending in
`.md` are skipped.

Ready templates come with the shell for Ghostty, Alacritty, WezTerm, Helix, Zed,
zathura, tmux, fuzzel, Vesktop and Equibop (settings → color → apps → «ready templates»): «add»
puts a copy among your templates, and the app needs one line of its own config that the list shows
(`theme = aspire`, `include aspire`…). Each writes only its own file next to the app's config.
When `zed` or `vscode` is enabled in `themeApps`, the generated theme follows the shell palette and
is selected automatically, including Zed's 16 ANSI colours and Code's UI, syntax, and terminal
colours. Aspire restores the editor's prior selection when that integration is disabled.

Yazi and htop have no Aspire theme templates: they use the terminal's own colours. htop's default
`color_scheme=0` uses the terminal ANSI palette; Aspire does not replace htop or Yazi configuration.
Nautilus follows the GTK 4 palette when both `gtk` and `themeGtk4` are enabled.
Cava's twelve-stop gradient is generated from the active shell palette and reloaded when it is
running.

Settings → color → apps lists what came out of each template: written, changed by hand (an
«overwrite» button renders it over your edit and keeps that as `*.bak-aspire`), an unknown colour, no
`aspire-output` line or a target outside those folders. In a terminal, `aspire templates` renders them
and prints the same, `aspire templates force NAME` overwrites one; the record is
`~/.local/state/aspire-shell/restyle.json`.

```ini
# aspire-output: ~/.config/mako/config
# aspire-reload: USR1 mako
background-color={{bg}}
border-color={{accent}}
text-color={{text}}
```

### Fonts

Settings → look → «pixel look» moves these keys, `iconPixel` and `cursor` (unless it names a cursor set of your own) together in four steps: smooth (the system sans and cursor everywhere), softer (pixel shell panels only), aspire only (GTK and Qt apps smooth, the installer's default) and all pixel.

| Key | Default | Meaning |
|---|---|---|
| `fontShell` | `""` | the shell's font (any fontconfig family); empty: Tiny5. Non-pixel fonts are sized to Tiny5's cap height so layouts hold, and drawn by the system's FreeType with its auto-hinter (stems and heights on whole pixels, as crisp as GTK); letters the font lacks come from the system sans, not from Tiny5. Settings → fonts offers the regular fonts that are installed and have the letters of your language (Inter, Adwaita Sans, Noto Sans, Open Sans, Roboto, IBM Plex Sans, Cantarell…); pixel fonts other than Tiny5 do not fit the shell's layouts and are offered to apps and the terminal only. Any other installed family (Iosevka, a TTF of your own in `~/.local/share/fonts`): the «your own font» field at the bottom of the tab, for the shell, apps or the terminal |
| `fontFiles`, `fontView` | `""` | aspire-files / aspire-view; empty: as the shell |
| `fontUi` | `""` | GTK/Qt apps: empty Tiny5 on its grid, `"sans"` the system sans, or a family (the installer's default is `"sans"`) |
| `fontPt` | `0` | size of a non-pixel `fontUi`, pt; 0: 11 |
| `fontSize` | `0` | size of the pixel `fontUi`: 16, 24, 32 px, or 0 by screen height |
| `fontMono` | `""` | terminal (kitty) and Qt fixed font; empty: Monocraft, else Terminess |
| `browserMenus` | `true` | Firefox-family browsers: right-click menus, dropdowns and tooltips in the palette (nothing else of the browser is touched) |
| `browserFont` | `false` | and the pixel font in the browser's menus and toolbars (never on web pages) |

### Terminal

Settings → terminal uses the same palette toggle for Kitty, Foot, Alacritty and Ghostty; Kitty also
has a separate Aspire pixel-font switch. The installer installs Oh My Posh, places the Aspire theme at
`~/.config/ohmyposh/aspire-dinamico.omp.json`, and adds initialization to the detected Bash or Zsh
startup file; `--zsh-login` selects Zsh.

| Key | Default | Meaning |
|---|---|---|
| `kittyPixel` | `true` | Include the pixel font and layout when Kitty is in `themeApps`. Turn off for palette colours only. |

### Bar

| Key | Default | Meaning |
|---|---|---|
| `barLeft`, `barCenter`, `barRight` | see `config list` | module ids in order: `launcher` `workspaces` `mode` `tasks` `media` `tray` `net` `netspeed` `bt` `kb` `cpu` `ram` `temp` `gpu` `disk` `weather` `bat` `vol` `bright` `profile` `night` `privacy` `clock` `notif` `control` `settings` `power` `sep` (`bat`: laptop battery, hidden without one; `bright`: the brightness of the laptop screen, else of the monitor under the bar over DDC/CI (ddcutil), the wheel changes it, a click opens a slider per screen; hidden when nothing can be dimmed; `control`: a button for the control center; `gpu`: graphics load from amdgpu or `nvidia-smi` every 3 s, hidden without either, «sleep» while a laptop's discrete card sleeps; `disk`: how full `/` is; `privacy`: lights up while a program records the microphone, holds the camera or shares the screen, and is hidden otherwise; a click says who and can mute the microphone or stop the sharing) |
| `cpuStyle` | `"gauge"` | `gauge` `graph` `number`, for `cpu` `ram` `gpu` `disk` (`disk` has no history: `graph` draws a gauge) |
| `tempStyle` | `"full"` | the `temp` module: `full` like `cpu` and `ram` (label and `cpuStyle`), `compact` a small thermometer column and the number |
| `trayMode` | `"icons"` | `icons`: every tray icon on the bar; `arrow`: one arrow that opens them as a list (clicks work as on the bar; a dot when an app asks for attention). A network applet (`nm-applet` and the like) is left out while the bar has `net` |
| `menuIcon` | `"dots"` | the launcher button on the bar (settings → bar → look → menu icon): `dots` (four squares, as before), `distro` (the distribution's logo) or `aspire` (the Aspire A) |
| `barPila` | `false` | draw the left, centre and right module groups as three separate plates; works with normal floating and width settings |
| `launcherStyle` | `"classic"` | launcher layout; the style preview is pending until you press Apply |
| `trayPixel` | `false` | tray icons (on the bar and in the arrow's list) redrawn in pixel cells like the dock and the launcher with `iconPixel`: own colours, or palette tones with `iconTint` (#19) |
| `batHideFull` | `false` | the `bat` module hides while the laptop is on power and not charging: full, or held at a charge limit (#21) |
| `controlTiles` | `["wifi", "bt", "dnd", "night", "mic", "theme"]` | the tiles of the control center (`Mod+A`, the `control` bar module, a right click on an empty spot of the bar, `aspire msg control`), in order, up to 6: `wifi` `bt` `dnd` `night` `mic` `mute` `theme` `settings` `lock` `power`. The arrow in the corner of `wifi`, `bt`, `mic` and `mute`, and the bottom of the two sliders, open the network, Bluetooth, sound and brightness popups in its place (an arrow or `Esc` goes back). It also has the clock on the wallpaper (click: the wallpaper picker), upright volume and brightness sliders, what is playing (with back, play and next) and a bar row: the screen edge in one click and «bar settings» |
| `workspaces` | `{}` | MangoWM tags shown by the bar (settings → bar → workspaces): `show` (`busy`: active, occupied and named tags; `all`: every known tag; `fixed`: always `count` cubes, 1–20), `label` (`number` `name` `roman` `kanji` `custom` with `labels` by number, `none`), `icons` (the icons of a tag's windows), `style` (`box` cubes, `flat` blocks without a border, `badge` just the number, the active one in the accent colour, `dot` numbers with the active one drawn as a dot, `line` an underline), active `color` (`accent` `ember` `dark`), `size` (14–32), `gap` (0–16), `outputs` (`own`: this monitor's tags, `all`: all monitors), `scroll` (wheel switches tags), `clickActive` (`none`, `back` to the previous tag, `overview`), `rmbMove` (right click moves the focused window there), `blink` (urgent tags blink). Missing keys keep their defaults |
| `privacyMic`, `privacyCam`, `privacyScreen` | `true` | what the `privacy` module watches: the microphone (PulseAudio/PipeWire recordings that are not of a sound output), the camera (who holds `/dev/video*`), MangoWM screen sharing (the shell's own screenshots do not count); watched only while the module is on the bar |
| `mediaViz` | `"bars"` | the equalizer of the `media` module and the music popup: `bars` `line` `blocks` `wave` `dots`, or `off` (no equalizer, and no audio capture for it) |
| `mediaView` | `"cover"` | what the music popup shows (the button in its header switches it): `cover` (cover, buttons, equalizer), `both` (cover and lyrics), `lyrics`, `minimal` (title and buttons) |
| `clockSeconds`, `clockDate` | `false`, `true` | |
| `taskWidth` | `190` | width of a task button, px (60–400); `tasks` works in any group and is the one module that narrows when the bar runs out of room |
| `barTaskGap` | `4` | gap between task buttons, px (0–16) |
| `barSep` | `"dots"` | separator look: `dots` `line` `blocks` `gap` |
| `barSepW`, `barSepColor` | `10`, `"border"` | separator width, px (2–32); colour `border` `accent` `dim` |
| `barGap` | `8` | gap between modules, px (0–32) |
| `barPadL`, `barPadR` | `6`, `6` | from the left and right edge of the bar to the outermost modules, px (0–64); on a side bar, from the top and the bottom |
| `barMid` | `12` | from the side modules to the window list (and the centre modules), px (0–64) |
| `barFloat` | `false` | the bar as a separate panel: `barMargin` from the screen edges and a border all round; windows keep clear of it |
| `barBorder` | `true` | show or hide the bar outline in the current theme accent |
| `barWidthPc` | `100` | bar length as a percentage of each monitor's own width (or height for a side bar), 30–100; below 100 the panel is centred (`barFloat` off: it hangs from its edge) |
| `barMargin` | `6` | gap between a floating bar and the screen edges, px (0–32) |
| `barHeight` | `32` | bar thickness, px (24–48); adjustable in Settings → bar |
| `barOutputs` | `[]` | the screens with a bar, by output name (`["eDP-1"]`; `mmsg get all-monitors` on MangoWM); empty: every screen. When none of them is connected (a laptop away from its monitor) every screen gets one. Settings → screens → «bar on this screen» |
| `barCenterAlign` | `"center"` | `barCenter` modules: `center` at the middle of the bar (a long left group only pushes them as far as needed), `after-left` right after the left group (the windows of `tasks` sat there before 2.7) |
| `barPos` | `"top"` | screen edge with the bar: `top`, `bottom`, `left` or `right` (settings → bar → look: click an edge on the screen map). A side bar is a column: the left modules on top, the centre ones in the middle, the right ones at the bottom, each drawn narrow (the clock as hours over minutes, numbers without units, icons instead of labels, windows as icons). Popups, tray and window menus, the OSD, the dock and widgets keep clear of the bar at any edge |

### Windows, dock, screenshots, system

MangoWM owns the layout and floating state of each tag. Aspire Shell's Windows settings control
gaps, borders, focus, touchpad behaviour and app rules without overriding a tag's layout; use
MangoWM's layout bindings (for example `SUPER+n`) to change the current tag.

| Key | Default | Meaning |
|---|---|---|
| `focusFollowsMouse` | `true` | the window under the pointer gets the keyboard (settings → windows): MangoWM `sloppy_focus` |
| `touchpadTap` | `true` | a light touch on the touchpad clicks (settings → windows): MangoWM `tap_to_click` |
| `touchpadNatural` | `true` | natural scrolling on the touchpad: MangoWM `trackpad_natural_scrolling` |
| `mangoMouseSpeed` | `0.0` | MangoWM pointer speed, -1.0…1.0 |
| `mangoAxisScrollFactor` | `1.0` | mouse-wheel displacement factor in MangoWM, 0.1…10.0 |
| `floatMedia`, `floatPip` | `true` | photo/video viewers and picture-in-picture open floating through MangoWM window rules |
| `floatApps` | `""` | more app-ids to open floating, comma separated |
| `castHide` | `""` | app-ids hidden from MangoWM screen-share streams; screenshots still show them. Settings → windows, or `aspire msg cast-hide` and a click on the window |
| `floatW`, `floatH` | `0.62`, `0.78` | their size, share of the screen |
| `winGap` | `8` | gap between tiled windows, px (0–64): MangoWM `gap_inner_horizontal`/`gap_inner_vertical` |
| `winLeft`, `winTop` | `8` each | MangoWM's symmetric outer gaps: horizontal (`gap_outer_horizontal`) and vertical (`gap_outer_vertical`); the top includes the bar |
| `winRight`, `winBottom` | `8` each | compatibility values; MangoWM has symmetric horizontal and vertical outer gaps, so it uses `winLeft` and `winTop` for both sides |
| `winRadius` | `0` | MangoWM `border_radius`; window corner radius, px (0–24; 0 square); games and fullscreen/maximized windows stay square |
| `winBorder` | `2` | MangoWM `border_px`; border width, px (0–8; 0: none); focused border colours follow Aspire's accent |
| `cursor`, `cursorSize` | `"aspire"`, `24` | `aspire` (pixel, in the palette), the name of any installed cursor set (settings → look → cursor, `aspire cursor`), or `system` (aspire leaves the cursor alone) |
| `dock` | `true` | show the dock |
| `dockSide` | `"bottom"` | `bottom` `top` `left` `right` |
| `dockHide` | `"smart"` | `never` `smart` (visible on an empty desk) `always` |
| `dockSize`, `dockAnim` | `40`, `"grow"` | icon size; hover: `grow` `wave` `lift` `none` |
| `dockBounce`, `dockLabels`, `dockRunning`, `dockLauncher`, `dockTrash` | `true` | |
| `dockPins` | | app ids (desktop file names) pinned to the dock |
| `lockAfter`, `screenOffAfter` | `10`, `15` | idle minutes; 0: never |
| `lockSleep` | `true` | lock the screen before any sleep: the lid, `systemctl suspend`, the system's own timer; the shell holds a logind delay lock until MangoWM confirms the session is locked (at most 3 s) |
| `sessionRestore` | `false` | at login, start the programs that were open last time and put their first window back on its monitor and workspace (snapshot in `~/.local/state/aspire-shell/session.json`; games stay out) |
| `night` | `false` | manually toggle the wlsunset night-light filter; it stays active until you turn it off |
| `nightTemp` | `4000` | manual filter colour temperature, K (2500–6000) |
| `dnd`, `notifTimeout` | `false`, `7` | do not disturb; seconds a notification stays |

On MangoWM these window settings are written to `~/.config/mango/aspire-shell.toml`, and app-specific
rules to `~/.config/mango/aspire-rule.toml`. Both fragments must be sourced from MangoWM's
`config.toml`; Aspire Shell asks MangoWM to reload them when they change.

### Login screen

Settings → system → login screen. The shell publishes these keys with its palette, language and
monitors to `/var/lib/aspire-greet/look`; the login screen reads them at its next start.

| Key | Default | Meaning |
|---|---|---|
| `greetWall` | `"desktop"` | its wallpaper: `desktop` the same picture as the desktop, `pixel` the palette's pixel wallpaper, `plain` none (the theme colour) |
| `greetDim` | `0.55` | the veil over the wallpaper (0.2–0.9) |
| `greetClock`, `greetHost` | `true` | the big clock and date; the machine name in the corner |
| `greetUsers` | `"list"` | `list`: the users to pick from with arrows (and «another user»); `name`: no list, the name is typed |
| `greetPower` | `true` | sleep, reboot and power off buttons (where logind or elogind allows them) |
| `greetOff` | `2` | minutes before the screens go off; 0: never |
| `greetNumlock` | `true` | numlock on |

### Games

| Key | Default | Meaning |
|---|---|---|
| `gameFullscreen` | `false` | let games request fullscreen themselves; enable only if you want Aspire to force it for matching app IDs |
| `gameVrr` | `true` | VRR while a game is on screen (the output's VRR set to «in games», settings → screens) |
| `gameTearing` | `false` | tearing: frames shown at once, not at vblank (MangoWM only) |
| `gameCache` | `true` | big NVIDIA/Mesa shader caches without cleanup (from the next login) |
| `gameDnd` | `true` | notifications wait in the history while a game or any fullscreen window has focus |
| `gameProfile` | `true` | «performance» power profile while a game has focus, the previous one after |
| `gameApps` | `""` | your games' app-ids, comma separated; `name*` matches the start |
| `gameNtsync` | `true` | `PROTON_USE_NTSYNC=1` for Proton when the kernel has `/dev/ntsync` (from the next login) |
| `gameGamemode` | `true` | the focused game is registered with gamemoded (no `gamemoderun %command%` needed) |

MangoHud gets a config in the palette and the pixel font (`~/.config/MangoHud/MangoHud.conf`) as
long as its first line is aspire's; delete that line and `aspire recolor` never touches it again.

### Services

What on D-Bus and in the portals aspire does itself. Turned off, it is left to another program
(mako or dunst, waybar's tray, polkit-gnome, the GTK/GNOME portals). Notifications and the
tray change after a shell restart (`aspire restart`), portals from the next login. The polkit window,
the screen-share picker and automount belong to [aspire-agents](#aspire-agents).

| Key | Default | Meaning |
|---|---|---|
| `agentNotif` | `true` | the notification server (`org.freedesktop.Notifications`) |
| `agentTray` | `true` | the tray (`org.kde.StatusNotifierWatcher`, at most 64 items) |
| `notifMax`, `notifHistory` | `4`, `50` | cards on screen at once; how many the history keeps |
| `notifPos` | `"top-right"` | where the cards appear: `top-right`, `top-left`, `top`, `bottom-right`, `bottom-left`, `bottom` (settings → notifications: click a spot on the screen map, a sample card shows there); they keep clear of the bar and the dock |
| `osdPos` | `"bottom"` | the volume and brightness OSD: `bottom`, `top`, `center`, `left`, `right` or a corner (`top-left`, `top-right`, `bottom-left`, `bottom-right`); it keeps clear of the bar |
| `osdBright` | `true` | show the OSD when the brightness changes: the laptop backlight (keys, `brightnessctl`, the firmware) or a monitor over DDC/CI from the keys. A desktop monitor's brightness goes through `ddcutil` (its package brings the udev rule for `/dev/i2c-*`; the `i2c-dev` kernel module must be loaded): it is looked for once, when something needs it (the `bright` module, the control center, a brightness key), and again when a screen comes or goes |
| `notifOffset`, `osdOffset` | `10`, `64` | distance of the notification cards and of the OSD from their screen edge, px (0–400); next to the bar it is counted from the bar |
| `notifImages` | `true` | pictures in cards (icons and previews; at most 1024², files ≤ 16 MB) |
| `notifCast` | `false` | notifications show in recordings and streams; off: MangoWM screen-share viewers do not see them |
| `audioNames` | `{}` | your names for sound devices (outputs and microphones): PipeWire name (`pactl list short sinks`, `pactl list short sources`) → label, e.g. `{"alsa_output.usb-…-00.analog-stereo": "Headphones"}` |
| `mediaArtNet` | `true` | album covers from the player's web links (`curl`, https after redirects, ≤ 16 MB); off: only local files |
| `lyricsNet` | `true` | lyrics from lrclib.net (artist, title and length are sent) when the player has none and there is no `.lrc` or `.txt` file next to the track; asked only while the music popup shows lyrics, answers cached in `~/.cache/aspire-shell/lyrics` |
| `btReconnect` | `true` | when Bluetooth turns on (and once per login), connect the paired and trusted headphones, speakers, keyboards and mice that are not connected yet; phones and computers connect by themselves. Settings → bluetooth |
| `backupSchedule`, `backupKeep` | `"monthly"`, `7` | `monthly` makes one automatic backup every 30 days while the shell runs; `manual` disables automatic backups but keeps the save-now button. How many automatic backups to retain (manual ones stay until you remove them). Old `backupDaily: true/false` settings migrate to `monthly`/`manual`. Settings → backups |
| `weatherCity`, `weatherUnits` | `""`, `"c"` | the `weather` bar module and widget: a city (`Berlin`) or `latitude, longitude`, asked from open-meteo.com every 20 minutes while one of them is shown; `f` gives °F and mph. Settings → services → network |
| `portalFiles` | `true` | file dialogs from aspire-files (else GTK) |

### Updates

`aspire update` and settings → updates work on their own clone, `~/.local/share/aspire-shell/src` (your
working copy is never touched). A release is the newest `vX.Y.Z` tag; with `updateChannel`
`main` every commit of the branch is offered. Installing runs `install.sh --update` from the
new tree: it rebuilds from source, keeps every setting and needs no sudo. Nothing is replaced until every part has
built, and a module whose source did not change is not rebuilt. Before it starts, a rollback point goes to
`~/.local/state/aspire-shell/snapshots` (the last three are kept, `aspire update snapshots` lists them): the programs and every
file the installer rewrites. A run that fails after it began changing things puts it all back by itself;
`aspire update rollback` goes back to the newest point (your settings, screens and MangoWM config are left as they are now). `aspire update list` shows the last
eight releases with their signatures, `aspire update to X.Y.Z` builds and installs one of them (only
what passes `updateVerify`). Before switching to an older version the settings are copied to
`~/.local/state/aspire-shell/settings-newer.json`; keys the older version dropped come back from it on the
next switch to a version at least as new. A switch to a whole version also rebuilds MangoWM at
that version's level (from the next login).

An update runs without sudo. It uses the matching release archive when available; otherwise it builds
from source. With `updateVerify` set to `off`, an unsigned archive is allowed but its SHA-256 is still
checked against the release's `SHA256SUMS` (that checksum is not authenticated). When the components
chosen at install time (`shot`, `games`, …) want packages the system lacks — a new version brought a feature with a helper program — the
installer writes them to `~/.local/state/aspire-shell/packages-needed`; `aspire update need` prints one
`sudo` command (`--run` runs it), `aspire doctor` and settings → updates show it too, the tab with an
**install** button that opens it in a terminal. Only package names the repositories have go there.

| Key | Default | Meaning |
|---|---|---|
| `updateCheck`, `updateEvery` | `true`, `6` | check by itself at login and every N hours (only a check and a card: installing is your click) |
| `updateChannel` | `"release"` | `release` (tags) or `main` (every commit) |
| `updateVerify` | `"auto"` | `auto`: once the installed version has keys in `keys/allowed_signers`, only tags signed by them install, and ready binaries must carry a valid signature; `require`: never unsigned; `off`: no signature check (unsigned archives may be used, SHA-256 still checked but not authenticated) |
| `updateRepo` | `""` | another repository URL; empty: where the install came from |

### Keys

| Key | Default | Meaning |
|---|---|---|
| `binds` | `{}` | binding id → keys, e.g. `{"terminal": "Mod+Return", "launcher-2": ""}` (`""` turns it off). Ids: `aspire-shell binds list` |
| `customBinds` | `[]` | your commands: `[{"key": "Mod+Shift+B", "cmd": "kitty -e btop"}]` (run with `sh -c`) |
| `kbLayout` | `""` | keyboard layouts, xkb codes separated by commas (`"us,ru"`, `"de"`); empty: the system's layout with its variant (`localectl`, `/etc/default/keyboard`, `XKB_DEFAULT_LAYOUT`: a Dvorak or AZERTY keyboard stays one), and when that is plain `us` or nothing, from the system languages too (LANG and LC_*: English gives `us`, every other language adds its layout, non-Latin ones after `us`) |
| `kbSwitch` | `"grp:alt_shift_toggle"` | the xkb option that switches layouts (`grp:ctrl_shift_toggle`, `grp:caps_toggle`, `grp:alt_space_toggle`); empty: no switch |

Key bindings use MangoWM's `bind.toml` syntax. Aspire writes its managed actions to `bind.default`; other MangoWM bindings remain user-owned.

### Bar modules from scripts

An executable file in `~/.config/aspire-shell/scripts/<name>` becomes the bar module `x:<name>` (settings
→ bar lists it with the built-in ones). The script prints a line on every update, plain text or
JSON; a script that keeps running streams lines, one that exits is run again after `interval`
seconds (10 by default). The same script can also be a desktop widget (settings → widgets →
script), where `\n` in the JSON `text` starts a new line; the bar shows the first line.

```sh
#!/bin/sh
# ~/.config/aspire-shell/scripts/weather: a 7×7 icon, the text, a theme colour, a click, every 10 minutes
t=$(curl -fs 'https://wttr.in/?format=%t' || echo '?')
printf '{"text":"%s","icon":"temp","color":"accent","click":"xdg-open https://wttr.in","interval":600}\n' "$t"
```

`color` is a theme role: `accent` `bright` `ok` `warn` `text` `dim`. `icon` is one of the shell's
7×7 icons, e.g. `cpu` `ram` `temp` `net` `wifi` `bt` `bell` `clock` `cal` `music` `play` `power`
`bolt` `leaf` `moon` `sun` `gauge` `chart` `drop` `folder` `image` `camera` `lock` `user` `gear`.

### Widgets

`widgetContrast` (default `true`): widgets without a frame follow the wallpaper under them: on a light
spot they are drawn with the light variant of the theme (dark text, a deeper accent), on a dark one
with the dark variant, and every letter gets a hard one-font-pixel shadow in the opposite tone, so a
clock stays readable on bright or busy wallpapers. Measured on the prepared wallpaper image after a
new wallpaper, a move, or a settings change.

`widgets` is a list of `{"id", "kind", "on", "x", "y", "source", "style", "anim", "size",
"color", "frame", "label", "seconds", "date", "text"}`: `kind` is `clock` `graph` `net` `media`
`cal` `weather` `bt` `script` `note` (`bt`: the connected Bluetooth devices with their battery, a click opens settings → bluetooth); graphs take `source` `cpu` `ram` `temp` `gpu` `swap` and
`style` `bars` `line` `blocks` `wave` `dots`; a `script` widget takes the script's file name as
`source`. `x`/`y` of -1 means the default place. Easier to arrange with the
mouse: settings → widgets, edit mode.

## files.json

| Key | Default | Meaning |
|---|---|---|
| `view` | `"grid"` | `grid` or `list` |
| `zoom` | `2` | icon size in the grid, 0…4 |
| `hidden`, `foldersFirst` | `false`, `true` | |
| `sort`, `desc` | `"name"`, `false` | `name` `size` `time` `type` |
| `thumbs`, `thumbMaxMb` | `true`, `40` | thumbnails, and the largest image to thumbnail, MB. The cache `~/.cache/aspire-shell/thumbs` (shared with the wallpaper picker) tidies itself once a day: thumbnails not opened for 120 days go, and it stays under 512 MB |
| `sidebar`, `info` | `true`, `false` | places on the left, details on the right |
| `devices` | `true` | drives, USB sticks, phones and cameras in the sidebar |
| `network` | `true` | the «network» section: mounted shares and «connect…» |
| `servers` | `[]` | addresses you connected to (`smb://nas/media`, `sftp://me@host/`), never with a password; one click mounts them again |
| `placesOrder` | `[]` | your order of the places: `home`, `desktop`, `documents`, `downloads`, `music`, `pictures`, `videos`, `trash` and bookmark paths; drag a place along the sidebar to set it |
| `placesHidden`, `devsHidden` | `[]`, `[]` | places and devices you hid (right click → hide; right click → show hidden brings them back) |
| `collapsed` | `[]` | folded sidebar sections: `places`, `devices`, `network` (a click on the section title) |
| `terminal` | `"kitty"` | «open terminal here» |
| `confirmTrash`, `singleClick`, `split` | `false` | |
| `width`, `height` | `1060`, `660` | window size at start |

Phones, cameras and network shares go through gvfs (`gio mount`): the packages `gvfs-mtp`
(Android), `gvfs-gphoto2` (cameras), `gvfs-afc` (iPhone) and `gvfs-smb` (Windows shares) add the
backends; sftp, ftp and WebDAV are in gvfs itself. A password is asked in the window and handed
to `gio` over a pipe; it is not stored. Kernel mounts (cifs, nfs, sshfs, rclone) show up too.
A phone shows in the sidebar as soon as file transfer is on (aspire-agents mounts it by
itself). An encrypted drive (LUKS, BitLocker) asks for its password on a click (`aspire-files
--unlock /dev/…` opens that window); udisks opens it, and «eject» locks it again before the
drive is powered off. A right click on a place or a drive opens it in a new tab or the other pane.
The shell launcher runs `.AppImage` files (making the owner-execute bit available when needed) and
hands supported archives to Aspire Files for extraction into a new sibling folder. Aspire Files does
the same on activation; its “move to” dialog displays both folders and files in the destination.

Its shortcuts are the usual ones (Ctrl+C/X/V, F2, Delete, Ctrl+T, Ctrl+L, Ctrl+H …) and match by
key position, so they work in any keyboard layout.

## aspire-play

`aspire-play [FILE|DIR|URL…]` plays every format ffmpeg knows through libmpv (the `mpv` package,
loaded at run time). One file opens its folder as a playlist in natural order. The position is
remembered in `~/.local/state/aspire-shell/play/` and frames are saved to the Pictures folder.
Keys: space pause, ←/→ 5 s (Shift 1 s, Ctrl 30 s), ↑/↓ or the wheel volume, F fullscreen, M mute,
N/P next/previous, [ ] speed, A audio track, S subtitles, L repeat, X pixel scaling, C save a
frame, `,` `.` frame step, 1…9 jump to 10…90 %, I details, Q quit. `ASPIRE_PLAY_OPTS="hwdec=no,…"`
passes extra mpv options. The look (palette, language, font) is the viewer's (`fontView`).

## aspire-shot

`~/.config/aspire-shell/shot.json`, also edited by settings → screenshots.

| Key | Default | Meaning |
|---|---|---|
| `dir` | `""` | screenshot folder; empty: Pictures/Screenshots |
| `copy`, `save`, `loupe`, `notify` | `true` | copy, save, magnifier, notification |
| `delay` | `3` | timer, seconds |
| `confirm` | `space` | `space`: select, then Space or Enter takes the shot; `instant`: the shot is taken as soon as the mouse is released (area, window), and a full-screen shot at once, without the overlay |
| `prefix` | `aspire` | the start of the file name |

## aspire-agents

`~/.config/aspire-shell/agents.json`, also edited by settings → services and by `aspire-agents enable|disable PART`.
`aspire-agents status` says what is on and who does the job.

| Key | Default | Meaning |
|---|---|---|
| `polkit` | `true` | the polkit password window; off: another agent |
| `screencast` | `true` | the screen-share picker and portal backend for MangoWM; off: GNOME's window |
| `shortcuts` | `true` | apps' global keys through the GlobalShortcuts portal; a key an app sets in its own settings, such as Discord's push-to-talk, works in every window; off: the portal backend |
| `automount` | `true` | drives, memory cards, discs, phones (Android file transfer), cameras and iPhones mount by themselves when plugged in |
| `automountOpen` | `false` | open what was mounted at once; off: a notification with «open» |

Global keys: the key is the one the app asks for (change it in the app's settings, Discord: «Push to
Talk»). The first time an app asks, a notification waits for «allow»; the apps you allowed and their
keys are kept in `~/.config/aspire-shell/shortcuts.json`, and a new key of an allowed app needs no new
question. Settings → services lists them, «forget» takes an app's keys away at once. The key still
reaches the window in focus, works in any keyboard layout and does nothing while the screen is locked.
An update of aspire-agents keeps the keys working: the app needs no restart.
