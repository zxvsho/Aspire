# NixOS: programs.aspire. The system half of what install.sh does: the services the shell talks
# to (iwd or NetworkManager, BlueZ, udisks, gvfs, polkit, power profiles), the portals with Aspire's file
# chooser and xdg-desktop-portal-wlr for screen sharing and screenshots, fonts and the commands
# the shell runs. MangoWM itself is installed and configured separately (docs/PACKAGING.md).
self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.aspire;
  run = import ./runtime.nix pkgs;
  portalConfig = {
    default = lib.mkDefault [
      "gtk"
      "wlr"
    ];
    "org.freedesktop.impl.portal.FileChooser" = lib.mkDefault [
      "aspire"
      "gtk"
    ];
    "org.freedesktop.impl.portal.ScreenCast" = lib.mkDefault [ "wlr" ];
    "org.freedesktop.impl.portal.Screenshot" = lib.mkDefault [ "wlr" ];
  };
in
{
  options.programs.aspire = {
    enable = lib.mkEnableOption "Aspire Shell, the pixel-art desktop shell for MangoWM";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.aspire;
      defaultText = lib.literalExpression "aspire.packages.\${system}.aspire";
      description = "The Aspire Shell package (built with updates handed to Nix).";
    };

    apps = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "kitty, btop, video thumbnails and bsdtar, as install.sh puts them.";
    };

    tools = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "Night light (wlsunset), text and QR codes from screenshots (tesseract, zbar).";
    };

    appTheme = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = "qt6ct and adw-gtk3: Qt and GTK apps in the palette (`aspire-shell recolor` writes their configs).";
    };

    networkService = lib.mkOption {
      type = lib.types.enum [ "iwd" "networkmanager" ];
      default = "iwd";
      description = "Wi-Fi service managed by NixOS; Aspire can also fall back to another available backend.";
    };
  };

  config = lib.mkIf cfg.enable {
    environment.systemPackages =
      [ cfg.package ]
      ++ run.base
      ++ lib.optionals cfg.apps run.apps
      ++ lib.optionals cfg.tools run.tools
      ++ lib.optionals cfg.appTheme run.look;
    fonts.packages = run.fonts ++ [ cfg.package ];

    # the shell is the polkit agent (the setuid helper in /run/wrappers/bin)
    security.polkit.enable = true;
    services.gvfs.enable = true;
    services.udisks2.enable = true;
    services.gnome.gnome-keyring.enable = lib.mkDefault true;
    services.power-profiles-daemon.enable = lib.mkDefault true;
    hardware.bluetooth.enable = lib.mkDefault true;
    services.iwd.enable = lib.mkDefault (cfg.networkService == "iwd");
    networking.networkmanager.enable = lib.mkDefault (cfg.networkService == "networkmanager");

    # FileChooser from aspire-files, ScreenCast and Screenshot from xdg-desktop-portal-wlr, the rest
    # from GTK. The shell rewrites mango-portals.conf (settings → services).
    xdg.portal = {
      enable = true;
      extraPortals = [
        cfg.package
        pkgs.xdg-desktop-portal-wlr
        pkgs.xdg-desktop-portal-gtk
      ];
      config.mango = portalConfig;
    };
    # «show in folder» (org.freedesktop.FileManager1) starts aspire-files
    services.dbus.packages = [ cfg.package ];
  };
}
