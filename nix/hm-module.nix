# Home Manager: programs.aspire. The home half of what install.sh does. The shell edits its own
# files at run time (settings, keys, screens, portals), so those are seeded once and stay writable;
# only files the shell never writes are links.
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
  cfgDir = config.xdg.configHome;
  share = "${cfg.package}/share/aspire-shell";
  json = pkgs.formats.json { };
  mimeOf =
    app:
    let
      line = lib.findFirst (lib.hasPrefix "MimeType=") "MimeType=" (
        lib.splitString "\n" (builtins.readFile "${cfg.package}/share/applications/${app}.desktop")
      );
    in
    lib.filter (m: m != "") (lib.splitString ";" (lib.removePrefix "MimeType=" line));
  defaults = lib.genAttrs [ "aspire-files" "aspire-view" "aspire-play" ] (app: "${app}.desktop");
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

    settings = lib.mkOption {
      inherit (json) type;
      default = { };
      example = lib.literalExpression ''
        {
          palette = "sakura";
          lang = "en";
          light = false;
        }
      '';
      description = ''
        Keys of {file}`~/.config/aspire-shell/shell.json` (camelCase, see docs/CONFIG.md).
        Merged into the file on every activation: these keys win, everything else set in the
        settings panel stays.
      '';
    };

    kitty = lib.mkOption {
      type = lib.types.bool;
      default = config.programs.kitty.enable;
      defaultText = lib.literalExpression "config.programs.kitty.enable";
      description = "Link Aspire's kitty look and include it from programs.kitty.";
    };

    defaultApplications = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = ''
        aspire-files for folders, aspire-view for pictures and aspire-play for video and music
        in xdg.mimeApps (takes effect with `xdg.mimeApps.enable`).
      '';
    };

    extraPackages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = run.base ++ run.apps ++ run.tools;
      defaultText = lib.literalMD "the commands the shell calls (`aspire doctor` lists them)";
      description = ''
        Programs the shell runs. On NixOS the system module installs them too; system services
        (iwd, BlueZ, gvfs, udisks, polkit) belong there.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    home.packages = [ cfg.package ] ++ cfg.extraPackages;

    fonts.fontconfig.enable = true;
    xdg.configFile."fontconfig/conf.d/50-aspire-pixel.conf".source = "${share}/50-aspire-pixel.conf";

    # the file dialog portal and «show in folder», where install.sh puts them
    xdg.dataFile = {
      "xdg-desktop-portal/portals/aspire.portal".source =
        "${cfg.package}/share/xdg-desktop-portal/portals/aspire.portal";
      "dbus-1/services/org.freedesktop.impl.portal.desktop.aspire.service".source =
        "${cfg.package}/share/dbus-1/services/org.freedesktop.impl.portal.desktop.aspire.service";
      "dbus-1/services/org.freedesktop.FileManager1.service".source =
        "${cfg.package}/share/dbus-1/services/org.freedesktop.FileManager1.service";
    };

    xdg.configFile."kitty/aspire.conf" = lib.mkIf cfg.kitty { source = "${share}/aspire.conf"; };
    programs.kitty.extraConfig = lib.mkIf cfg.kitty (lib.mkAfter "include aspire.conf");

    xdg.mimeApps.defaultApplications = lib.mkIf cfg.defaultApplications (
      {
        "inode/directory" = defaults.aspire-files;
      }
      // lib.genAttrs (mimeOf "aspire-view") (_: defaults.aspire-view)
      // lib.genAttrs (mimeOf "aspire-play") (_: defaults.aspire-play)
    );

    home.activation.aspire = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
      aspire_cfg=${lib.escapeShellArg cfgDir}

      # settings: declared keys over what the panel saved
      ${lib.optionalString (cfg.settings != { }) ''
        aspire_json="$aspire_cfg/aspire-shell/shell.json"
        run mkdir -p "$aspire_cfg/aspire-shell"
        if [[ ! -e "$aspire_json" && ! -v DRY_RUN ]]; then
          echo '{}' >"$aspire_json"
        fi
        if [[ -e "$aspire_json" ]] && ! ${pkgs.jq}/bin/jq -e 'type == "object"' "$aspire_json" >/dev/null 2>&1; then
          warnEcho "aspire: $aspire_json is not a JSON object, programs.aspire.settings not applied"
        elif [[ ! -v DRY_RUN ]]; then
          ${pkgs.jq}/bin/jq --indent 2 -s '.[0] * .[1]' "$aspire_json" ${json.generate "aspire-shell-settings.json" cfg.settings} >"$aspire_json.tmp" \
            && mv -f "$aspire_json.tmp" "$aspire_json"
        fi
      ''}

      # portals: the shell rewrites this file (settings → services), so a copy, once
      if [[ ! -e "$aspire_cfg/xdg-desktop-portal/mango-portals.conf" && ! -v DRY_RUN ]]; then
        run ${pkgs.coreutils}/bin/install -Dm644 ${share}/mango-portals.conf "$aspire_cfg/xdg-desktop-portal/mango-portals.conf"
      fi
    '';
  };
}
