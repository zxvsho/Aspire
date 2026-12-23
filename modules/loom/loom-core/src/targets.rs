//! Targets integrados (independientes del entorno).
//! Generan archivos de tema para apps comunes a partir de un Scheme base16/base24.

use crate::error::{LoomError, Result};
use crate::scheme::Scheme;
use std::path::{Path, PathBuf};

fn home() -> Result<PathBuf> {
    dirs::home_dir().ok_or_else(|| LoomError::NotFound("no se pudo resolver HOME".into()))
}
fn write_atomic(path: &Path, contents: &str) -> Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|e| LoomError::io(parent, e))?; }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, contents).map_err(|e| LoomError::io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| LoomError::io(path, e))
}
fn hex(map: &std::collections::HashMap<String, String>, k: &str, def: &str) -> String {
    map.get(k).map(|v| format!("#{}", v)).unwrap_or_else(|| def.to_string())
}
fn hex_raw(map: &std::collections::HashMap<String, String>, k: &str, def: &str) -> String {
    map.get(k).cloned().unwrap_or_else(|| def.to_string())
}

pub struct TargetResult { pub name: &'static str, pub path: PathBuf }

fn waybar(map: &std::collections::HashMap<String, String>, h: &Path) -> Result<TargetResult> {
    let p = h.join(".config/waybar/loom.css");
    let c = format!(r#"/* generado por loom */
@define-color base00 {base00};
@define-color base01 {base01};
@define-color base02 {base02};
@define-color base03 {base03};
@define-color base04 {base04};
@define-color base05 {base05};
@define-color base06 {base06};
@define-color base07 {base07};
@define-color base08 {base08};
@define-color base09 {base09};
@define-color base0A {base0A};
@define-color base0B {base0B};
@define-color base0C {base0C};
@define-color base0D {base0D};
@define-color base0E {base0E};
@define-color base0F {base0F};
@define-color bg {base00};
@define-color fg {base05};
@define-color accent {base0D};
@define-color urgent {base08};
"#,
        base00=hex(map,"base00","#1e1e2e"), base01=hex(map,"base01","#313244"), base02=hex(map,"base02","#45475a"),
        base03=hex(map,"base03","#585b70"), base04=hex(map,"base04","#bac2de"), base05=hex(map,"base05","#cdd6f4"),
        base06=hex(map,"base06","#f5e0dc"), base07=hex(map,"base07","#b4befe"), base08=hex(map,"base08","#f38ba8"),
        base09=hex(map,"base09","#fab387"), base0A=hex(map,"base0A","#f9e2af"), base0B=hex(map,"base0B","#a6e3a1"),
        base0C=hex(map,"base0C","#94e2d5"), base0D=hex(map,"base0D","#89b4fa"), base0E=hex(map,"base0E","#cba6f7"),
        base0F=hex(map,"base0F","#f2cdcd"));
    write_atomic(&p, &c)?; Ok(TargetResult{ name:"waybar", path:p })
}

fn rofi(map: &std::collections::HashMap<String, String>, h: &Path) -> Result<TargetResult> {
    let p = h.join(".config/rofi/loom.rasi");
    let c = format!(r#"/* generado por loom */
* {{
    bg: {base00};
    bg-alt: {base01};
    fg: {base05};
    fg-alt: {base04};
    accent: {base0D};
    urgent: {base08};
    background-color: transparent;
    text-color: @fg;
}}
"#,
        base00=hex(map,"base00","#1e1e2e"), base01=hex(map,"base01","#313244"),
        base04=hex(map,"base04","#bac2de"), base05=hex(map,"base05","#cdd6f4"),
        base08=hex(map,"base08","#f38ba8"), base0D=hex(map,"base0D","#89b4fa"));
    write_atomic(&p, &c)?; Ok(TargetResult{ name:"rofi", path:p })
}

fn kitty(map: &std::collections::HashMap<String, String>, h: &Path) -> Result<TargetResult> {
    let p = h.join(".config/kitty/loom.conf");
    let c = format!(r#"# generado por loom
foreground {base05}
background {base00}
selection_foreground {base00}
selection_background {base05}
cursor {base05}
color0 {base00}
color1 {base08}
color2 {base0B}
color3 {base0A}
color4 {base0D}
color5 {base0E}
color6 {base0C}
color7 {base05}
color8 {base03}
color9 {base08}
color10 {base0B}
color11 {base0A}
color12 {base0D}
color13 {base0E}
color14 {base0C}
color15 {base07}
"#,
        base00=hex(map,"base00","#1e1e2e"), base03=hex(map,"base03","#585b70"), base05=hex(map,"base05","#cdd6f4"),
        base07=hex(map,"base07","#b4befe"), base08=hex(map,"base08","#f38ba8"), base0A=hex(map,"base0A","#f9e2af"),
        base0B=hex(map,"base0B","#a6e3a1"), base0C=hex(map,"base0C","#94e2d5"), base0D=hex(map,"base0D","#89b4fa"),
        base0E=hex(map,"base0E","#cba6f7"));
    write_atomic(&p, &c)?; Ok(TargetResult{ name:"kitty", path:p })
}

fn foot(map: &std::collections::HashMap<String, String>, h: &Path) -> Result<TargetResult> {
    let p = h.join(".config/foot/loom.ini");
    let (bg, fg) = (hex_raw(map,"base00","1e1e2e"), hex_raw(map,"base05","cdd6f4"));
    let c = format!(r#"# generado por loom
[colors]
background={bg}
foreground={fg}
regular0={base00}
regular1={base08}
regular2={base0B}
regular3={base0A}
regular4={base0D}
regular5={base0E}
regular6={base0C}
regular7={base05}
bright0={base03}
bright1={base08}
bright2={base0B}
bright3={base0A}
bright4={base0D}
bright5={base0E}
bright6={base0C}
bright7={base07}
"#,
        bg=bg, fg=fg,
        base00=hex_raw(map,"base00","1e1e2e"), base03=hex_raw(map,"base03","585b70"), base05=hex_raw(map,"base05","cdd6f4"),
        base07=hex_raw(map,"base07","b4befe"), base08=hex_raw(map,"base08","f38ba8"), base0A=hex_raw(map,"base0A","f9e2af"),
        base0B=hex_raw(map,"base0B","a6e3a1"), base0C=hex_raw(map,"base0C","94e2d5"), base0D=hex_raw(map,"base0D","89b4fa"),
        base0E=hex_raw(map,"base0E","cba6f7"));
    write_atomic(&p, &c)?; Ok(TargetResult{ name:"foot", path:p })
}

fn alacritty(map: &std::collections::HashMap<String, String>, h: &Path) -> Result<TargetResult> {
    let p = h.join(".config/alacritty/loom.toml");
    let c = format!(r#"# generado por loom
[colors.primary]
background = "{base00}"
foreground = "{base05}"

[colors.cursor]
text = "{base00}"
cursor = "{base05}"

[colors.normal]
black = "{base00}"
red = "{base08}"
green = "{base0B}"
yellow = "{base0A}"
blue = "{base0D}"
magenta = "{base0E}"
cyan = "{base0C}"
white = "{base05}"

[colors.bright]
black = "{base03}"
red = "{base08}"
green = "{base0B}"
yellow = "{base0A}"
blue = "{base0D}"
magenta = "{base0E}"
cyan = "{base0C}"
white = "{base07}"
"#,
        base00=hex(map,"base00","#1e1e2e"), base03=hex(map,"base03","#585b70"), base05=hex(map,"base05","#cdd6f4"),
        base07=hex(map,"base07","#b4befe"), base08=hex(map,"base08","#f38ba8"), base0A=hex(map,"base0A","#f9e2af"),
        base0B=hex(map,"base0B","#a6e3a1"), base0C=hex(map,"base0C","#94e2d5"), base0D=hex(map,"base0D","#89b4fa"),
        base0E=hex(map,"base0E","#cba6f7"));
    write_atomic(&p, &c)?; Ok(TargetResult{ name:"alacritty", path:p })
}

fn ghostty(map: &std::collections::HashMap<String, String>, h: &Path) -> Result<TargetResult> {
    let p = h.join(".config/ghostty/themes/loom");
    let c = format!(r#"# generado por loom
palette = 0={base00}
palette = 1={base08}
palette = 2={base0B}
palette = 3={base0A}
palette = 4={base0D}
palette = 5={base0E}
palette = 6={base0C}
palette = 7={base05}
palette = 8={base03}
palette = 9={base08}
palette = 10={base0B}
palette = 11={base0A}
palette = 12={base0D}
palette = 13={base0E}
palette = 14={base0C}
palette = 15={base07}
background = {base00}
foreground = {base05}
cursor-color = {base05}
selection-background = {base02}
selection-foreground = {base05}
"#,
        base00=hex(map,"base00","#1e1e2e"), base02=hex(map,"base02","#45475a"), base03=hex(map,"base03","#585b70"),
        base05=hex(map,"base05","#cdd6f4"), base07=hex(map,"base07","#b4befe"), base08=hex(map,"base08","#f38ba8"),
        base0A=hex(map,"base0A","#f9e2af"), base0B=hex(map,"base0B","#a6e3a1"), base0C=hex(map,"base0C","#94e2d5"),
        base0D=hex(map,"base0D","#89b4fa"), base0E=hex(map,"base0E","#cba6f7"));
    write_atomic(&p, &c)?; Ok(TargetResult{ name:"ghostty", path:p })
}

fn hyprland(map: &std::collections::HashMap<String, String>, h: &Path) -> Result<TargetResult> {
    let p = h.join(".config/hypr/loom.conf");
    let strip = |s: String| s.trim_start_matches('#').to_string();
    let c = format!(r#"# generado por loom - incluir con: source = ~/.config/hypr/loom.conf
$loom_bg = rgb({base00})
$loom_fg = rgb({base05})
$loom_accent = rgb({base0D})
$loom_urgent = rgb({base08})
$loom_base00 = rgb({base00})
$loom_base01 = rgb({base01})
$loom_base02 = rgb({base02})
$loom_base03 = rgb({base03})

general {{
    col.active_border = $loom_accent
    col.inactive_border = $loom_base03
}}
"#,
        base00=strip(hex(map,"base00","#1e1e2e")), base01=strip(hex(map,"base01","#313244")),
        base02=strip(hex(map,"base02","#45475a")), base03=strip(hex(map,"base03","#585b70")),
        base05=strip(hex(map,"base05","#cdd6f4")), base08=strip(hex(map,"base08","#f38ba8")),
        base0D=strip(hex(map,"base0D","#89b4fa")));
    write_atomic(&p, &c)?; Ok(TargetResult{ name:"hyprland", path:p })
}

fn niri(map: &std::collections::HashMap<String, String>, h: &Path) -> Result<TargetResult> {
    let p = h.join(".config/niri/loom.kdl");
    let c = format!(r#"// generado por loom - incluir en config.kdl con: include "loom.kdl"
layout {{
    focus-ring {{
        active-color "{base0D}"
        inactive-color "{base03}"
    }}
    border {{
        active-color "{base0D}"
        inactive-color "{base03}"
    }}
}}
"#,
        base0D=hex(map,"base0D","#89b4fa"), base03=hex(map,"base03","#585b70"));
    write_atomic(&p, &c)?; Ok(TargetResult{ name:"niri", path:p })
}

fn gtk_css(map: &std::collections::HashMap<String, String>, h: &Path) -> Result<TargetResult> {
    let p = h.join(".config/gtk-4.0/loom.css");
    let c = format!(r#"/* generado por loom - importar desde gtk.css */
@define-color loom_bg {base00};
@define-color loom_fg {base05};
@define-color loom_accent {base0D};
@define-color loom_urgent {base08};
@define-color loom_surface {base01};
"#,
        base00=hex(map,"base00","#1e1e2e"), base01=hex(map,"base01","#313244"),
        base05=hex(map,"base05","#cdd6f4"), base08=hex(map,"base08","#f38ba8"),
        base0D=hex(map,"base0D","#89b4fa"));
    write_atomic(&p, &c)?;
    // también gtk-3.0
    let _ = write_atomic(&h.join(".config/gtk-3.0/loom.css"), &c);
    Ok(TargetResult{ name:"gtk", path:p })
}

fn colors_sh(map: &std::collections::HashMap<String, String>, h: &Path) -> Result<TargetResult> {
    let p = h.join(".local/share/loom/colors.sh");
    let mut c = String::from("# generado por loom\n");
    for k in ["base00","base01","base02","base03","base04","base05","base06","base07","base08","base09","base0A","base0B","base0C","base0D","base0E","base0F"] {
        c.push_str(&format!("export LOOM_{k}=\"{}\"\n", hex(map,k,"#000000")));
    }
    write_atomic(&p, &c)?; Ok(TargetResult{ name:"colors.sh", path:p })
}

fn should_apply(name: &str, h: &Path, selected: &Option<Vec<String>>) -> bool {
    if let Some(sel) = selected {
        return sel.iter().any(|s| s == name || s == "all");
    }
    match name {
        "waybar" => h.join(".config/waybar").is_dir(),
        "rofi" => h.join(".config/rofi").is_dir(),
        "kitty" => h.join(".config/kitty").is_dir(),
        "foot" => h.join(".config/foot").is_dir(),
        "alacritty" => h.join(".config/alacritty").is_dir(),
        "ghostty" => h.join(".config/ghostty").is_dir(),
        "hyprland" => h.join(".config/hypr").is_dir(),
        "niri" => h.join(".config/niri").is_dir(),
        "gtk" => h.join(".config/gtk-3.0").is_dir() || h.join(".config/gtk-4.0").is_dir(),
        "colors.sh" => true,
        _ => false,
    }
}

pub fn apply_targets(scheme: &Scheme, selected: Option<Vec<String>>) -> Result<Vec<TargetResult>> {
    let h = home()?;
    let map = scheme.hex_map();
    let mut out = Vec::new();
    let defs: Vec<(&str, fn(&std::collections::HashMap<String,String>, &Path)->Result<TargetResult>)> = vec![
        ("waybar", waybar), ("rofi", rofi), ("kitty", kitty), ("foot", foot),
        ("alacritty", alacritty), ("ghostty", ghostty), ("hyprland", hyprland), ("niri", niri), ("gtk", gtk_css), ("colors.sh", colors_sh),
    ];
    for (name, f) in defs {
        if should_apply(name, &h, &selected) {
            if let Ok(r) = f(&map, &h) { out.push(r); }
        }
    }
    // recargas best-effort
    if out.iter().any(|r| r.name == "waybar") {
        let _ = std::process::Command::new("pkill").args(["-SIGUSR2", "waybar"]).status();
    }
    Ok(out)
}
