# Packaging

Notes for Nix users and distribution packagers: the ready binaries and the packages made from them, the flake, where aspire looks for system files, and how to hand upgrades to the package manager.

## Ready binaries

Every release carries `aspire-X.Y.Z-x86_64-linux.tar.gz`: the shell, its app modules, and LOOM (CLI, GUI, desktop entry and icons) linked against an old glibc, so they run on any x86_64 system with glibc 2.35 or newer, whatever the distribution. Next to it are a `.deb` per program and `SHA256SUMS`. The GitHub distribution workflow publishes these files as release assets for a `vX.Y.Z` tag matching `VERSION`; manual runs also keep them as downloadable workflow artifacts. The installer takes them by itself; `tools/dist.sh` makes them (with no container: against the packages of Debian 12 unpacked into `~/.cache/aspire-shell/sysroot`; in a Debian 12 container with `--no-sysroot`). Builds can optionally sign checksums with `--sign KEY` (`SHA256SUMS.sig`, namespace `aspire-release`, keys in `keys/allowed_signers`).

Inside the archive `stage.sh` puts the programs where a package wants them:

```sh
./stage.sh --prefix /usr --destdir "$pkgdir" --managed --only aspire-shell
```

`--only` takes one program (`aspire-shell`, which brings its services aspire-agents, `aspire-files` `aspire-view` `aspire-play` `aspire-shot` `aspire-greet`, or `loom`, which installs both `loom` and `loom-gui`), without it all of them; `--managed` leaves the mark `share/aspire/package-managed`, which turns the updater off in these same binaries. A package does not carry the `org.freedesktop.FileManager1` service: it belongs to Nautilus on most systems, and «show in folder» for every app is each person's choice (`aspire-files install` asks and puts it into the home folder).

| System | File |
|---|---|
| Arch | `packaging/arch/PKGBUILD`, one package per program |
| Debian, Ubuntu | the `.deb` files of the release, `tools/dist.sh --deb` |
| Fedora, openSUSE | `packaging/fedora/aspire.spec` |
| Gentoo | `packaging/gentoo/aspire-bin-*.ebuild`, a USE flag per module |

Packages install `/etc/xdg/autostart/aspire-shell.desktop` for the user session. Aspire Shell itself integrates only with MangoWM; install and configure MangoWM separately, then include the Aspire snippets from `config/mango/` in its configuration. The first-run assistant configures Aspire preferences and does not connect to another compositor.

## Nix

The flake has the package (Aspire Shell and its integrated modules), a NixOS module and a Home Manager module. The NixOS module configures the system services, portals, fonts and commands Aspire uses; MangoWM itself is installed and configured separately. The Home Manager module manages Aspire settings, Kitty, fontconfig and default apps; it does not install compositor configuration. Wi-Fi can use iwd (the default) or NetworkManager (`programs.aspire.networkService`).

```nix
{
  inputs.aspire.url = "github:zxvsho/Aspire";
  inputs.aspire.inputs.nixpkgs.follows = "nixpkgs";

  # NixOS
  imports = [ aspire.nixosModules.default ];
  programs.aspire.enable = true;
  programs.aspire.networkService = "iwd"; # or "networkmanager"
  programs.aspire.loginScreen.user = "alice"; # whose shell gives the login screen its look

  # Home Manager
  imports = [ aspire.homeManagerModules.default ];
  programs.aspire.enable = true;
  programs.aspire.settings = { palette = "sakura"; lang = "en"; };
}
```

NixOS options:

| Option | Default | What |
|---|---|---|
| `programs.aspire.enable` | `false` | BlueZ, udisks, GVFS, polkit, power profiles, the keyring, portals, fonts and the shell's commands |
| `programs.aspire.apps` | `true` | kitty, btop, video thumbnails, bsdtar |
| `programs.aspire.tools` | `true` | night light, text and QR codes from screenshots |
| `programs.aspire.appTheme` | `true` | qt6ct and adw-gtk3 for Qt and GTK apps in the palette |
| `programs.aspire.networkService` | `"iwd"` | iwd or NetworkManager for Wi-Fi |

Home Manager options: `settings` (keys of `~/.config/aspire-shell/shell.json`, merged on every activation: these win, the rest set in the settings panel stays), `kitty`, `defaultApplications`, `extraPackages`.

The shell writes its own files at run time (settings, keys, screens and portals), so the modules seed them once and leave them writable. The NixOS module does not install MangoWM; install it separately with the package manager or distribution setup. `nix flake check` builds the package and evaluates the NixOS module; CI runs it on every push. The modules started from the work of TheCodedKid in #1.

## System files

The shell finds the polkit helper and the gvfs MTP backend without fixed FHS paths. On NixOS the polkit helper is the setuid wrapper `/run/wrappers/bin/polkit-agent-helper-1`, which comes first: a copy of the helper from `PATH` has no setuid bit and cannot check a password. gvfs is found through `XDG_DATA_DIRS`. The old paths under `/usr` stay as fallbacks.

The optional login screen is selected as **Aspire Greeter** in the setup assistant or with `./install.sh --login`. It backs up `/etc/greetd/config.toml`, leaves SDDM and its themes untouched, and keeps `agreety` as a text fallback. greetd runs `libexec/aspire/greet-session` as its greeter user (the installer puts it in `/usr/local/lib/aspire`). It finds `bin/aspire-greet` from its own folder (`ASPIRE_GREET` names another), MangoWM in `PATH`, the sessions in the `wayland-sessions` folders of `XDG_DATA_DIRS`, and aspire-greet finds its fonts in `share/aspire-greet/fonts` next to its binary (`ASPIRE_GREET_FONTS`). It needs three folders: `/var/lib/aspire-greet/look` owned by the user whose shell publishes the look, `/var/lib/aspire-greet/state` (0700) and `/var/lib/aspire-greet/log` owned by the greeter user.

## Updates by the package manager

Ready binaries: `--managed` of `stage.sh` (above). From source: build with the Cargo feature `package-managed` (the flake does):

```sh
cargo build --release --locked --workspace --features aspire-shell/package-managed --manifest-path shell/Cargo.toml
```

Such a build never checks for updates on a schedule, the updates tab shows a note instead of its buttons, and `aspire update` (with any subcommand) prints «Updates are managed by your package manager.» and exits with 1. Update, release switch and rollback refuse before they touch the source clone or the installed binaries. Upgrade and roll back with the package manager. A build without the feature keeps the updater.

In the first-run setup the modules page then only says what is installed. Do not run `install.sh` over an installation that the package manager owns.
