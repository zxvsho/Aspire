<div align="center">

<img src=".github/assets/aspire-logo.svg" width="88" alt="Aspire Shell logo">

# Aspire Shell

A pixel-art desktop shell for Wayland, built for MangoWM.

[Repository](https://github.com/zxvsho/Aspire) · [Yami upstream](https://github.com/Trendorin/yami) · [License](LICENSE)

</div>


> **Version 2.0.0:** the release ships signed, ready-to-use binaries — the installer and the updater download them from GitHub Releases and verify the signature instead of compiling.

### ▚ What it is

Aspire Shell is an independent project built by adapting the existing Yami Shell codebase, not a shell written from scratch. It keeps the original licenses and required attribution while adding Aspire branding, MangoWM support and project-specific defaults.

- **MangoWM only.** The shell talks to Mango through its `mmsg` IPC and maps monitors, tags, windows and actions into its Wayland widgets.
- **One native binary.** No Electron, no WebView, no JavaScript runtime: everything is drawn by Aspire's own pixel graphics library (`aspire-px`) into shared-memory Wayland buffers.
- **One coherent palette.** The shell and selected apps share colours through supported integrations; htop and Yazi use the terminal's own ANSI palette.
- **A bar in three plates.** `pila` separates left, centre and right module groups without requiring a floating bar.
- **Bundled YAML schemes.** Base16/Base24 themes are installed with the shell and can be imported from Settings → Color → Themes; importing a scheme does not change the wallpaper.
- **Two Wi-Fi backends.** Aspire detects iwd or NetworkManager, keeps a Wi-Fi switch available while the radio is off, and can scan and connect from Settings. The installer recommends iwd and also offers NetworkManager.
- **AppImages and archives.** The launcher and Aspire Files can run AppImages and extract archives into a new folder.
- **Palette-aware prompts.** Oh My Posh and Cava follow the active Aspire palette, including a deeper Cava gradient and restrained wallpaper highlights.

### ▚ Built for MangoWM

- Tags per monitor, window rules, layouts (dwindle, scroller, tile…), gaps, borders, animations and Mango's own key bindings are driven from the shell's settings and IPC.
- Sample configuration lives in `config/mango/`; an existing `~/.config/mango` is only touched when you run the installation step.
- The bar works on any screen edge (top, bottom, left, right), attached or floating, and follows the monitor under it.

### ▚ Light on resources

- No browser engine and no background interpreter: the shell paints in-process and the helpers (`recolor`, screenshots, file dialogs) run on demand and exit.
- Fresh settings use Aspire's bundled Retro 82 wallpaper; choose another image or turn off `wallEngine` to hand the background to an animated wallpaper app.
- The wallpaper is decoded in a worker thread and handed over ready to draw; turning `wallEngine` off releases the decoded image.
- Measured on this development snapshot: the shell's real memory footprint is about 10 MiB of proportional memory (PSS), around 11 MiB including its two helpers (`playerctl` and `pactl`). The gross RSS sum is around 21 MiB, but it double-counts shared pages and overstates the physical total; MangoWM and other desktop components are not included. Short samples did not show steady growth.

### ▚ Apps in the box

| App | What it does |
|---|---|
| Aspire Files | pixel-art file manager |
| Aspire View | image viewer |
| Aspire Play | audio and video player |
| Aspire Shot | screenshots, annotations and OCR |
| Aspire Greet | optional login screen (changes the system login manager) |
| Aspire Agents | polkit prompts, portals and drives |

Each one is selected independently and the greeter is opt-in.

Optional system applications can be selected as a group: `htop`, `yazi`, `wiremix`, `impala`, `bluetui`, `kew` and Chromium. They are off by default; use `--extras` or choose them in the first-run setup. Package availability varies by distribution; on Gentoo only official Portage packages are considered, and on NixOS you must add desired packages to your Flake configuration.

### ▚ Install

Run the interactive installer from any shell (Bash is invoked to run the Bash-based installer):

```sh
curl -fsSL https://raw.githubusercontent.com/zxvsho/Aspire/main/install.sh | bash
```

Add `--dry-run` to preview the installation without changing anything, or `--main` to install the development branch.

### ▚ Build and test

From the repository root:

```sh
cargo test --locked --workspace --manifest-path shell/Cargo.toml
for app in aspire-files aspire-view aspire-play aspire-shot aspire-greet; do
  cargo test --locked --manifest-path "modules/$app/Cargo.toml"
done
```

`bash install.sh --dry-run` shows an installation plan without changing anything.

### ▚ Credits and licensing

Aspire Shell adapts [Trendorin/Yami](https://github.com/Trendorin/yami). Copyright notices and the terms in `LICENSE` remain applicable to the inherited code; new Aspire-specific changes are maintained in this repository.
