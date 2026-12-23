# Aspire: the shell, its agents and the local app modules, each built from its Cargo.lock. Updates
# belong to Nix: the `package-managed` feature turns the built-in updater off. Configs go to
# share/aspire-shell, desktop, portal and D-Bus files for the modules sit next to their binaries.
{
  lib,
  rustPlatform,
  symlinkJoin,
  pkg-config,
  libxkbcommon,
  linux-pam,
  wayland,
  mpv-unwrapped,
  version,
  src,
}:

let
  common = {
    inherit version;
    # the tests draw panels offscreen with the user's fonts and settings: tools/check.sh runs them
    doCheck = false;
    nativeBuildInputs = [ pkg-config ];
    buildInputs = [
      libxkbcommon
      wayland
    ];
    meta = {
      homepage = "https://github.com/zxvsho/aspire-shell";
      license = lib.licenses.mit;
      platforms = lib.platforms.linux;
      description = "Lightweight pixel-art desktop shell for MangoWM";
    };
  };

  shell = rustPlatform.buildRustPackage (
    common
    // {
      pname = "aspire-shell";
      inherit src;
      cargoRoot = "shell";
      buildAndTestSubdir = "shell";
      cargoLock = {
        lockFile = "${src}/shell/Cargo.lock";
      };
      buildFeatures = [ "aspire-shell/package-managed" ];
      # the shell and its services (polkit window, automount) from the same workspace
      cargoBuildFlags = [
        "-p"
        "aspire-shell"
        "-p"
        "aspire-agents"
      ];
      buildInputs = common.buildInputs ++ [ linux-pam ];
      postInstall = ''
        # `aspire <command>`: the same binary, help instead of the shell without a command
        ln -s aspire-shell $out/bin/aspire
        install -Dm644 config/autostart/aspire-shell.desktop $out/etc/xdg/autostart/aspire-shell.desktop
        install -Dm644 -t $out/share/aspire-shell \
          config/kitty/aspire.conf \
          config/fontconfig/50-aspire-pixel.conf \
          config/portal/mango-portals.conf
        install -Dm644 -t $out/share/aspire-shell/mango \
          config/mango/aspire-shell.toml \
          config/mango/aspire-rule.toml
        install -Dm644 config/fontconfig/50-aspire-pixel.conf \
          $out/share/fontconfig/conf.avail/50-aspire-pixel.conf
        touch $out/share/aspire-shell/package-managed
        install -Dm644 -t $out/share/fonts/truetype/aspire-shell fonts/*.ttf
        install -Dm644 -t $out/share/licenses/aspire-shell fonts/OFL-*.txt LICENSE
      '';
      meta = common.meta // {
        mainProgram = "aspire";
      };
    }
  );

  module =
    name: extra:
    rustPlatform.buildRustPackage (
      common
      // {
        pname = name;
        inherit src;
        cargoRoot = "modules/${name}";
        cargoLock = {
          lockFile = "${src}/modules/${name}/Cargo.lock";
        };
      }
      // extra
    );

  desktop = name: ''
    install -Dm644 ${src}/modules/${name}/config/${name}.desktop $out/share/applications/${name}.desktop
  '';
  service = file: bin: ''
    install -Dm644 ${src}/modules/aspire-files/config/${file} $out/share/dbus-1/services/${file}
    substituteInPlace $out/share/dbus-1/services/${file} --replace-fail @BIN@ $out/bin/${bin}
  '';

  files = module "aspire-files" {
    postInstall =
      desktop "aspire-files"
      + ''
        install -Dm644 ${src}/modules/aspire-files/config/aspire.portal \
          $out/share/xdg-desktop-portal/portals/aspire.portal
      ''
      + service "org.freedesktop.impl.portal.desktop.aspire.service" "aspire-files"
      + service "org.freedesktop.FileManager1.service" "aspire-files";
  };
  view = module "aspire-view" { postInstall = desktop "aspire-view"; };
  play = module "aspire-play" {
    postInstall = desktop "aspire-play";
    # aspire-play loads libmpv with dlopen; the binary's RUNPATH lets it find the store copy
    postFixup = ''
      patchelf --add-rpath ${lib.makeLibraryPath [ mpv-unwrapped ]} $out/bin/aspire-play
    '';
  };
  shot = module "aspire-shot" { };
in
symlinkJoin {
  name = "aspire-${version}";
  paths = [
    shell
    files
    view
    play
    shot
  ];
  meta = shell.meta;
}
