use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug, Clone, Default)]
pub struct ThemeColors {
    pub background: Option<RgbColor>,
    pub background_alt: Option<RgbColor>,
    pub foreground: Option<RgbColor>,
    pub selected: Option<RgbColor>,
    pub selectedtext: Option<RgbColor>,
    pub active: Option<RgbColor>,
    pub urgent: Option<RgbColor>,
}

fn parse_hex(value: &str) -> Option<RgbColor> {
    let hex = value.trim().trim_start_matches('#');
    if (hex.len() != 6 && hex.len() != 8) || !hex.is_ascii() {
        return None;
    }
    Some(RgbColor {
        r: u8::from_str_radix(&hex[0..2], 16).ok()?,
        g: u8::from_str_radix(&hex[2..4], 16).ok()?,
        b: u8::from_str_radix(&hex[4..6], 16).ok()?,
    })
}

pub fn shell_settings_path() -> Option<PathBuf> {
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(config_dir.join("aspire-shell/shell.json"))
}

fn parse_theme_colors(text: &str) -> ThemeColors {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return ThemeColors::default();
    };
    let Some(colors) = value.get("colors").and_then(Value::as_object) else {
        return ThemeColors::default();
    };
    let hex = |names: &[&str]| {
        names.iter().find_map(|name| {
            colors
                .get(*name)
                .and_then(Value::as_str)
                .and_then(parse_hex)
        })
    };

    ThemeColors {
        background: hex(&["panel", "surface"]),
        background_alt: hex(&["bg"]),
        foreground: hex(&["text"]),
        selected: hex(&["selection", "accent"]),
        selectedtext: hex(&["textHi", "text"]),
        active: hex(&["accent"]),
        urgent: hex(&["ember", "red", "danger"]),
    }
}

pub fn load_theme_colors() -> ThemeColors {
    let Some(path) = shell_settings_path() else {
        return ThemeColors::default();
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return ThemeColors::default();
    };
    parse_theme_colors(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_shell_theme_color_roles() {
        let text = r##"{
            "colors": {
                "bg": "#20242a",
                "panel": "#252a31",
                "text": "#e8e8e8",
                "accent": "#ff9b54"
            }
        }"##;
        let colors = parse_theme_colors(text);
        assert_eq!(
            colors.background_alt,
            Some(RgbColor {
                r: 32,
                g: 36,
                b: 42
            })
        );
        assert_eq!(
            colors.background,
            Some(RgbColor {
                r: 37,
                g: 42,
                b: 49
            })
        );
        assert_eq!(
            colors.active,
            Some(RgbColor {
                r: 255,
                g: 155,
                b: 84
            })
        );
    }

    #[test]
    fn rejects_invalid_shell_hex_values() {
        assert_eq!(parse_hex("#12zz56"), None);
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(
            parse_hex("#112233FF"),
            Some(RgbColor {
                r: 17,
                g: 34,
                b: 51
            })
        );
    }
}
