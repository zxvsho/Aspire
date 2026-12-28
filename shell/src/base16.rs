// Temas base16 / base24 desde archivo YAML (.yaml / .yml).
// Esquema base16: base00..base0F (16 colores). base24 añade base10..base17.
// Los colores se mapean a las claves de settings.colors (como en palette.json):
//   bg, panel, surface, text, textDim, textFaint, accent, border,
//   selection, danger, ok, warn, deep, glow, bright

use crate::config::Settings;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
struct Base16Yaml {
    #[allow(dead_code)]
    scheme: Option<String>,
    #[allow(dead_code)]
    author: Option<String>,
    /// nombre del tema en el YAML (p. ej. "Retro 82"): nombre por defecto al importar
    name: Option<String>,
    /// paleta anidada (base24 de tinted-theming): system/name/palette { base00… }
    palette: Option<BTreeMap<String, String>>,
    base00: Option<String>,
    base01: Option<String>,
    base02: Option<String>,
    base03: Option<String>,
    base04: Option<String>,
    base05: Option<String>,
    base06: Option<String>,
    base07: Option<String>,
    base08: Option<String>,
    base09: Option<String>,
    base0a: Option<String>,
    base0b: Option<String>,
    base0c: Option<String>,
    base0d: Option<String>,
    base0e: Option<String>,
    base0f: Option<String>,
    base10: Option<String>,
    base11: Option<String>,
    base12: Option<String>,
    base13: Option<String>,
    base14: Option<String>,
    base15: Option<String>,
    base16: Option<String>,
    base17: Option<String>,
}

/// normalize un color hex: quita #, pasa a minúsculas, rellena a 6 dígitos
fn norm(h: &str) -> String {
    let h = h.trim().trim_start_matches('#').to_lowercase();
    if h.len() == 3 {
        let mut chars = h.chars();
        let (r, g, b) = (chars.next().unwrap(), chars.next().unwrap(), chars.next().unwrap());
        format!("{r}{r}{g}{g}{b}{b}")
    } else if h.len() == 6 {
        h
    } else {
        String::new()
    }
}

/// lee un campo baseXX del YAML y devuelve el color normalizado, o None si no existe;
/// primero arriba del todo, luego en la paleta anidada (claves sin distinción de mayúsculas:
/// base0A en el archivo, base0a al buscar)
fn base(y: &Base16Yaml, key: &str) -> Option<String> {
    let direct = match key {
        "base00" => y.base00.as_deref(),
        "base01" => y.base01.as_deref(),
        "base02" => y.base02.as_deref(),
        "base03" => y.base03.as_deref(),
        "base04" => y.base04.as_deref(),
        "base05" => y.base05.as_deref(),
        "base06" => y.base06.as_deref(),
        "base07" => y.base07.as_deref(),
        "base08" => y.base08.as_deref(),
        "base09" => y.base09.as_deref(),
        "base0a" => y.base0a.as_deref(),
        "base0b" => y.base0b.as_deref(),
        "base0c" => y.base0c.as_deref(),
        "base0d" => y.base0d.as_deref(),
        "base0e" => y.base0e.as_deref(),
        "base0f" => y.base0f.as_deref(),
        "base10" => y.base10.as_deref(),
        "base11" => y.base11.as_deref(),
        "base12" => y.base12.as_deref(),
        "base13" => y.base13.as_deref(),
        "base14" => y.base14.as_deref(),
        "base15" => y.base15.as_deref(),
        "base16" => y.base16.as_deref(),
        "base17" => y.base17.as_deref(),
        _ => None,
    };
    let v = direct.or_else(|| {
        y.palette
            .as_ref()
            .and_then(|p| p.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str()))
    })?;
    let n = norm(v);
    if n.is_empty() { None } else { Some(format!("#{}", n)) }
}

/// carga un tema base16/base24 y devuelve el nombre declarado en el YAML
/// (`name:`), si lo hay: nombre por defecto al guardar la importación
pub fn load_base16_named(path: &Path) -> Result<(Option<String>, BTreeMap<String, String>), String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("no se pudo leer {}: {}", path.display(), e))?;
    let y: Base16Yaml = serde_yaml::from_str(&text)
        .map_err(|e| format!("no se pudo parsear YAML base16: {}", e))?;
    let yaml_name = y.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);

    let mut colors = BTreeMap::new();

    // fondo y paneles
    if let Some(c) = base(&y, "base00") { colors.insert("bg".into(), c.clone()); }
    if let Some(c) = base(&y, "base01") { colors.insert("panel".into(), c.clone()); colors.insert("surface".into(), c); }
    else if let Some(c) = base(&y, "base00") { colors.insert("panel".into(), c.clone()); colors.insert("surface".into(), c); }

    // texto
    if let Some(c) = base(&y, "base05") { colors.insert("text".into(), c.clone()); }
    if let Some(c) = base(&y, "base03") { colors.insert("textDim".into(), c.clone()); }
    if let Some(c) = base(&y, "base04") { colors.insert("textFaint".into(), c); }

    // borde
    if let Some(c) = base(&y, "base03") { colors.insert("border".into(), c.clone()); }
    else if let Some(c) = base(&y, "base04") { colors.insert("border".into(), c); }

    // acento
    if let Some(c) = base(&y, "base0d") { colors.insert("accent".into(), c.clone()); colors.insert("deep".into(), c.clone()); colors.insert("glow".into(), c); }

    // selección (mezcla de acento con fondo)
    if let (Some(ac), Some(bg)) = (colors.get("accent"), colors.get("bg")) {
        let ac = u32::from_str_radix(ac.trim_start_matches('#'), 16).unwrap_or(0xfaa968);
        let bg = u32::from_str_radix(bg.trim_start_matches('#'), 16).unwrap_or(0x00172e);
        let mix = |a: u32, b: u32, k: f32| -> u32 {
            let ar = ((a >> 16) & 0xff) as f32; let ag = ((a >> 8) & 0xff) as f32; let ab = (a & 0xff) as f32;
            let br = ((b >> 16) & 0xff) as f32; let bg_ = ((b >> 8) & 0xff) as f32; let bb = (b & 0xff) as f32;
            let r = (ar * (1.0 - k) + br * k) as u32;
            let g = (ag * (1.0 - k) + bg_ * k) as u32;
            let b = (ab * (1.0 - k) + bb * k) as u32;
            (r << 16) | (g << 8) | b
        };
        colors.insert("selection".into(), format!("#{:06x}", mix(ac, bg, 0.55)));
    }

    // semántica base16
    if let Some(c) = base(&y, "base08") { colors.insert("danger".into(), c.clone()); colors.insert("red".into(), c.clone()); }
    if let Some(c) = base(&y, "base0b") { colors.insert("ok".into(), c.clone()); colors.insert("green".into(), c.clone()); }
    if let Some(c) = base(&y, "base0a") { colors.insert("warn".into(), c.clone()); colors.insert("yellow".into(), c.clone()); }

    // Los roles ANSI coinciden con aspire-dots: Base24 aporta los seis brillantes propios.
    let base24 = base(&y, "base12").is_some();
    let ansi_keys = if base24 {
        ["base00", "base08", "base0b", "base0a", "base0d", "base0e", "base0c", "base05", "base03", "base12", "base14", "base13", "base16", "base17", "base15", "base07"]
    } else {
        ["base00", "base08", "base0b", "base0a", "base0d", "base0e", "base0c", "base05", "base03", "base08", "base0b", "base0a", "base0d", "base0e", "base0c", "base07"]
    };
    for (i, key) in ansi_keys.into_iter().enumerate() {
        if let Some(c) = base(&y, key) {
            colors.insert(format!("ansi{i}"), c);
        }
    }

    // colores base24 opcionales (brillantes): en la spec base24 base10 es fondo más oscuro
    // (p. ej. Dracula #1e2029) y base12 es rojo brillante; evitamos que un fondo oscuro entre en `bright`.
    let is_dark_bg = |hex: &str| -> bool {
        let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
        let lin = |x: u32| {
            let x = x as f32 / 255.0;
            if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin((v >> 16) & 0xff) + 0.7152 * lin((v >> 8) & 0xff) + 0.0722 * lin(v & 0xff) < 0.08
    };
    if let Some(c) = base(&y, "base12") {
        colors.insert("bright".into(), c.clone());
        colors.insert("red_bright".into(), c);
    } else if let Some(c) = base(&y, "base10").filter(|c| !is_dark_bg(c)) {
        colors.insert("bright".into(), c.clone());
        colors.insert("red_bright".into(), c);
    } else if let Some(c) = colors.get("danger") {
        colors.insert("bright".into(), c.clone());
    }
    if let Some(c) = base(&y, "base14") { colors.insert("green_bright".into(), c.clone()); }
    else if let Some(c) = colors.get("ok") { colors.insert("green_bright".into(), c.clone()); }
    if let Some(c) = base(&y, "base13") { colors.insert("yellow_bright".into(), c); }
    if let Some(c) = base(&y, "base0c") { colors.insert("cyan".into(), c.clone()); }
    if let Some(c) = base(&y, "base15") { colors.insert("cyan_bright".into(), c); }
    if let Some(c) = base(&y, "base0d") { colors.insert("blue".into(), c.clone()); }
    if let Some(c) = base(&y, "base16") { colors.insert("blue_bright".into(), c); }
    if let Some(c) = base(&y, "base0e") { colors.insert("magenta".into(), c.clone()); }
    if let Some(c) = base(&y, "base17") { colors.insert("magenta_bright".into(), c); }

    // textHi: contraste sobre la selección. Su fondo es la mezcla acento×fondo (oscura
    // aunque el acento sea claro): decidir por el acento ponía texto casi negro sobre
    // marrón oscuro — el texto seleccionado se oscurecía y no se veía (Retro 82).
    if let Some(c) = colors.get("selection").or_else(|| colors.get("accent")) {
        let v = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0xfaa968);
        let lin = |x: u32| {
            let x = x as f32 / 255.0;
            if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
        };
        let lum = 0.2126 * lin((v >> 16) & 0xff) + 0.7152 * lin((v >> 8) & 0xff) + 0.0722 * lin(v & 0xff);
        let hi = if lum < 0.18 { "ffffff" } else { "0b0909" };
        colors.insert("textHi".into(), format!("#{}", hi));
    }

    Ok((yaml_name, colors))
}

/// aplica los colores base16 a los settings (sin persistir; el llamador guarda)
pub fn apply_to_settings(set: &mut Settings, colors: &BTreeMap<String, String>) {
    set.apply_yaml_colors(colors);
}

/// Aplica un YAML directamente desde otra app (por ejemplo LOOM) sin guardarlo
/// como tema completo de Aspire ni conservar una copia extra en la librería.
pub fn apply_yaml_file(path: &Path) -> Result<(), String> {
    let (_, colors) = load_base16_named(path)?;
    if colors.is_empty() {
        return Err("el YAML no contiene una paleta base16/base24".to_string());
    }
    let mut set = Settings::load();
    apply_to_settings(&mut set, &colors);
    crate::config::write_atomic(&crate::config::settings_path(), &set.to_json())
        .map_err(|_| "no se pudo escribir la configuración de Aspire Shell".to_string())?;
    let palette_path = crate::config::state_dir().join("palette.json");
    crate::config::write_atomic(&palette_path, &crate::prefs::palette_json_for_settings(&set))
        .map_err(|error| format!("no se pudo publicar la nueva paleta para las aplicaciones: {error}"))?;
    let exe = std::env::current_exe()
        .map_err(|error| format!("no se pudo localizar Aspire Shell para recolorear: {error}"))?;
    let status = std::process::Command::new(exe)
        .arg("recolor")
        .status()
        .map_err(|error| format!("no se pudo actualizar los colores de las aplicaciones: {error}"))?;
    if !status.success() {
        return Err(format!(
            "no se pudo actualizar los colores de las aplicaciones (estado {})",
            status.code().map_or_else(|| "desconocido".into(), |code| code.to_string())
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_base16_yaml() {
        let yaml = r#"
scheme: "test"
author: "me"
base00: "00172e"
base01: "132638"
base03: "57898a"
base05: "f6dcac"
base08: "f85525"
base0a: "e97b3c"
base0b: "78b86a"
base0d: "faa968"
"#;
        let path = std::env::temp_dir().join("test-base16.yaml");
        std::fs::write(&path, yaml).unwrap();
        let colors = load_base16_named(&path).unwrap().1;
        assert_eq!(colors.get("bg"), Some(&"#00172e".to_string()));
        assert_eq!(colors.get("text"), Some(&"#f6dcac".to_string()));
        assert_eq!(colors.get("accent"), Some(&"#faa968".to_string()));
        assert_eq!(colors.get("danger"), Some(&"#f85525".to_string()));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn loads_base24_yaml() {
        let yaml = r#"
scheme: "test24"
base00: "00172e"
base05: "f6dcac"
base0d: "faa968"
base10: "ff0000"
base14: "00ff00"
"#;
        let path = std::env::temp_dir().join("test-base24.yaml");
        std::fs::write(&path, yaml).unwrap();
        let colors = load_base16_named(&path).unwrap().1;
        assert_eq!(colors.get("bright"), Some(&"#ff0000".to_string()));
        assert_eq!(colors.get("green_bright"), Some(&"#00ff00".to_string()));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn loads_nested_palette_base24() {
        // formato de tinted-theming (retro-82 de Aspire-dots): todo bajo palette:, con name:
        let yaml = r##"
system: "base24"
name: "Retro 82"
variant: "dark"
palette:
  base00: "#00172e"
  base01: "#001123"
  base03: "#57898a"
  base05: "#f6dcac"
  base08: "#f85525"
  base0A: "#e97b3c"
  base0D: "#faa968"
  base10: "#001123"
"##;
        let path = std::env::temp_dir().join("test-base24-nested.yaml");
        std::fs::write(&path, yaml).unwrap();
        let (name, colors) = load_base16_named(&path).unwrap();
        assert_eq!(name.as_deref(), Some("Retro 82"));
        assert_eq!(colors.get("bg"), Some(&"#00172e".to_string()));
        assert_eq!(colors.get("text"), Some(&"#f6dcac".to_string()));
        assert_eq!(colors.get("accent"), Some(&"#faa968".to_string()));
        assert_eq!(colors.get("warn"), Some(&"#e97b3c".to_string()));
        // la selección es oscura (#705948): el texto sobre ella debe ser blanco, no casi negro
        assert_eq!(colors.get("textHi"), Some(&"#ffffff".to_string()));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn loads_loom_base24_yaml_and_keeps_aspire_dots_ansi_mapping() {
        let entries = (0..24)
            .map(|i| format!("  base{i:02X}: \"#{:06x}\"", i + 1))
            .collect::<Vec<_>>()
            .join("\n");
        let yaml = format!("system: \"base24\"\nname: \"LOOM sample\"\nslug: \"loom-sample\"\nvariant: \"dark\"\npalette:\n{entries}\n");
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("aspire-loom-base24-{stamp}.yaml"));
        std::fs::write(&path, yaml).unwrap();

        let (name, colors) = load_base16_named(&path).unwrap();
        assert_eq!(name.as_deref(), Some("LOOM sample"));
        let base_slots = [0, 8, 11, 10, 13, 14, 12, 5, 3, 18, 20, 19, 22, 23, 21, 7];
        for (index, base_slot) in base_slots.into_iter().enumerate() {
            let expected = format!("#{:06x}", base_slot + 1);
            assert_eq!(colors.get(&format!("ansi{index}")).map(String::as_str), Some(expected.as_str()));
        }
        let mut settings = Settings::default();
        apply_to_settings(&mut settings, &colors);
        assert_eq!(settings.colors.get("ansi15"), colors.get("ansi15"));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn applying_yaml_disables_wallpaper_palette() {
        let mut settings = Settings { wall_accent: true, ..Settings::default() };
        super::apply_to_settings(&mut settings, &std::collections::BTreeMap::new());
        assert!(!settings.wall_accent);
    }

    #[test]
    fn applying_another_yaml_theme_removes_only_stale_yaml_colors() {
        let mut settings = Settings {
            use_yaml: true,
            yaml_colors: BTreeMap::from([
                ("accent".into(), "#fb4934".into()),
                ("bright".into(), "#fb4934".into()),
            ]),
            colors: BTreeMap::from([
                ("accent".into(), "#fb4934".into()),
                ("bright".into(), "#fb4934".into()),
                ("custom".into(), "#123456".into()),
            ]),
            ..Settings::default()
        };
        let next = BTreeMap::from([
            ("accent".into(), "#83a598".into()),
            ("bg".into(), "#282828".into()),
        ]);

        super::apply_to_settings(&mut settings, &next);

        assert_eq!(settings.accent, "#83a598");
        assert_eq!(settings.colors.get("accent").map(String::as_str), Some("#83a598"));
        assert!(!settings.colors.contains_key("bright"));
        assert_eq!(settings.colors.get("custom").map(String::as_str), Some("#123456"));
        assert_eq!(settings.yaml_colors, next);
        assert!(settings.use_yaml);
        assert!(!settings.wall_accent);
    }

    #[test]
    fn gruvbox_active_indicators_use_the_scheme_accent_not_bright_red() {
        let yaml = r##"
name: "Gruvbox dark"
base00: "282828"
base01: "3c3836"
base03: "665c54"
base04: "928374"
base05: "ebdbb2"
base08: "fb4934"
base0d: "83a598"
base10: "fb4934"
"##;
        let path = std::env::temp_dir().join("test-gruvbox-base24.yaml");
        std::fs::write(&path, yaml).unwrap();
        let colors = load_base16_named(&path).unwrap().1;
        let mut settings = Settings::default();
        apply_to_settings(&mut settings, &colors);
        let theme = aspire_px::look::Look::from_json(&settings.style_value(), Some(false)).theme;

        assert_eq!(theme.red, aspire_px::gfx::C::hex(0x83a598));
        assert_eq!(theme.ember, aspire_px::gfx::C::hex(0xfb4934));
        assert_eq!(theme.active_indicator_on(theme.bg), theme.red);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn bundled_base16_themes_load_with_separate_accent_and_danger_colors() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/themes/base16");
        let schemes = [
            ("dracula.yaml", "Dracula", "#bd93f9", "#ff5555"),
            ("everforest-dark.yaml", "Everforest Dark Hard", "#7fbbb3", "#e67e80"),
            ("gruvbox-dark.yaml", "Gruvbox Material Dark, Medium", "#7daea3", "#ea6962"),
            ("retro-82.yaml", "Retro 82", "#faa968", "#f85525"),
        ];

        for (file, name, accent, danger) in schemes {
            let (loaded_name, colors) = load_base16_named(&dir.join(file)).unwrap();
            assert_eq!(loaded_name.as_deref(), Some(name));
            assert_eq!(colors.get("accent"), Some(&accent.to_string()));
            assert_eq!(colors.get("danger"), Some(&danger.to_string()));
        }
    }

}
