//! Modelo de esquema base16/base24 y su YAML de tinty.

use crate::color::{contrast_ratio, Rgb};
use crate::error::{LoomError, Result};
use std::collections::BTreeMap;

/// Slots de un esquema base16, en clave normalizada (minúsculas).
pub const BASE16_SLOTS: [&str; 16] = [
    "base00", "base01", "base02", "base03", "base04", "base05", "base06", "base07", "base08",
    "base09", "base0a", "base0b", "base0c", "base0d", "base0e", "base0f",
];

/// Slots de un esquema base24, en clave normalizada (minúsculas).
pub const BASE24_SLOTS: [&str; 24] = [
    "base00", "base01", "base02", "base03", "base04", "base05", "base06", "base07", "base08",
    "base09", "base0a", "base0b", "base0c", "base0d", "base0e", "base0f", "base10", "base11",
    "base12", "base13", "base14", "base15", "base16", "base17",
];

/// Sistema de esquema que entiende tinty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Base16,
    Base24,
}

impl System {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Base16 => "base16",
            Self::Base24 => "base24",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "base16" => Some(Self::Base16),
            "base24" => Some(Self::Base24),
            _ => None,
        }
    }

    pub fn slots(self) -> &'static [&'static str] {
        match self {
            Self::Base16 => &BASE16_SLOTS,
            Self::Base24 => &BASE24_SLOTS,
        }
    }
}

/// Variante clara u oscura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Dark,
    Light,
}

impl Variant {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }
}

/// Esquema completo con metadatos y colores.
#[derive(Debug, Clone, PartialEq)]
pub struct Scheme {
    pub name: String,
    pub slug: String,
    pub author: String,
    pub description: String,
    pub system: System,
    pub variant: Variant,
    /// Colores por slot normalizado (`base00`…`base17`).
    pub colors: BTreeMap<String, Rgb>,
}

impl Scheme {
    pub fn get(&self, slot: &str) -> Option<Rgb> {
        self.colors.get(&slot.to_ascii_lowercase()).copied()
    }

    /// Cambia un slot. Falla si el slot no pertenece al sistema del esquema.
    pub fn set_color(&mut self, slot: &str, color: Rgb) -> Result<()> {
        let slot = slot.to_ascii_lowercase();
        if !self.system.slots().contains(&slot.as_str()) {
            return Err(LoomError::InvalidScheme(format!(
                "el slot `{}` no pertenece a {}",
                display_key(&slot),
                self.system.as_str()
            )));
        }
        self.colors.insert(slot, color);
        Ok(())
    }

    /// Mapa `slot -> #rrggbb` en claves minúsculas, listo para `aspire-core`.
    pub fn hex_map(&self) -> std::collections::HashMap<String, String> {
        self.colors
            .iter()
            .map(|(slot, color)| (slot.clone(), color.css_hex()))
            .collect()
    }

    /// Colores ANSI 0–15 con el mismo mapeo canónico que `aspire-core`.
    pub fn ansi(&self) -> [Option<Rgb>; 16] {
        let base24 = self.system == System::Base24;
        let bright = |base: &str, bright: &str| {
            if base24 {
                self.get(bright).or_else(|| self.get(base))
            } else {
                self.get(base)
            }
        };
        [
            self.get("base00"),
            self.get("base08"),
            self.get("base0b"),
            self.get("base0a"),
            self.get("base0d"),
            self.get("base0e"),
            self.get("base0c"),
            self.get("base05"),
            self.get("base03"),
            bright("base08", "base12"),
            bright("base0b", "base14"),
            bright("base0a", "base13"),
            bright("base0d", "base16"),
            bright("base0e", "base17"),
            bright("base0c", "base15"),
            self.get("base07"),
        ]
    }

    /// Carga un esquema desde el YAML de tinty (repositorio, custom o
    /// `tinty generate-scheme`). Las claves `base0A`… se normalizan.
    pub fn from_tinty_yaml(text: &str) -> Result<Self> {
        let value: serde_yaml::Value = serde_yaml::from_str(text)
            .map_err(|error| LoomError::InvalidScheme(format!("YAML: {error}")))?;
        let root = value
            .as_mapping()
            .ok_or_else(|| LoomError::InvalidScheme("el YAML no es un mapa".to_string()))?;

        let field = |key: &str| -> Option<String> {
            root.get(serde_yaml::Value::String(key.to_string()))
                .and_then(serde_yaml::Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };

        let palette = root
            .get(serde_yaml::Value::String("palette".to_string()))
            .and_then(serde_yaml::Value::as_mapping)
            .ok_or_else(|| LoomError::InvalidScheme("falta la sección `palette`".to_string()))?;

        let mut colors = BTreeMap::new();
        for (key, value) in palette {
            let Some(key) = key.as_str() else { continue };
            let slot = key.to_ascii_lowercase();
            if !is_slot(&slot) {
                continue;
            }
            let Some(text) = value.as_str() else {
                return Err(LoomError::InvalidScheme(format!(
                    "el slot `{slot}` no es una cadena"
                )));
            };
            let color = Rgb::from_hex(text).ok_or_else(|| {
                LoomError::InvalidScheme(format!("el slot `{slot}` no es un hex válido: {text}"))
            })?;
            colors.insert(slot, color);
        }

        let system = field("system")
            .as_deref()
            .and_then(System::parse)
            .unwrap_or_else(|| {
                if colors.contains_key("base12") || colors.contains_key("base17") {
                    System::Base24
                } else {
                    System::Base16
                }
            });
        let variant = field("variant")
            .as_deref()
            .and_then(Variant::parse)
            .unwrap_or(Variant::Dark);

        let name = field("name").unwrap_or_else(|| "Esquema sin nombre".to_string());
        let slug = field("slug").unwrap_or_else(|| slugify(&name));

        let scheme = Self {
            name,
            slug,
            author: field("author").unwrap_or_default(),
            description: field("description").unwrap_or_default(),
            system,
            variant,
            colors,
        };
        scheme.validate()?;
        Ok(scheme)
    }

    /// Serializa al YAML que espera tinty.
    pub fn to_tinty_yaml(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("system: \"{}\"\n", self.system.as_str()));
        out.push_str(&format!("name: \"{}\"\n", yaml_escape(&self.name)));
        out.push_str(&format!("slug: \"{}\"\n", yaml_escape(&self.slug)));
        if !self.author.is_empty() {
            out.push_str(&format!("author: \"{}\"\n", yaml_escape(&self.author)));
        }
        if !self.description.is_empty() {
            out.push_str(&format!(
                "description: \"{}\"\n",
                yaml_escape(&self.description)
            ));
        }
        out.push_str(&format!("variant: \"{}\"\n", self.variant.as_str()));
        out.push_str("palette:\n");
        for slot in self.system.slots() {
            if let Some(color) = self.colors.get(*slot) {
                out.push_str(&format!(
                    "  {}: \"{}\"\n",
                    display_key(slot),
                    color.css_hex()
                ));
            }
        }
        out
    }

    /// Valida estructura: todos los slots del sistema y hex correctos.
    pub fn validate(&self) -> Result<()> {
        for slot in self.system.slots() {
            if !self.colors.contains_key(*slot) {
                return Err(LoomError::InvalidScheme(format!(
                    "falta el slot obligatorio `{}` para {}",
                    display_key(slot),
                    self.system.as_str()
                )));
            }
        }
        if self.colors.len() > self.system.slots().len() {
            return Err(LoomError::InvalidScheme(
                "el esquema contiene slots que no pertenecen a su sistema".to_string(),
            ));
        }
        Ok(())
    }

    /// Restricciones de accesibilidad del §15: `base05` sobre `base00` ≥ 7:1
    /// y cada acento sobre el fondo ≥ 4.5:1.
    pub fn validate_accessible(&self) -> Result<()> {
        self.validate()?;
        let background = self
            .get("base00")
            .ok_or_else(|| LoomError::InvalidPalette("falta base00".to_string()))?;
        let foreground = self
            .get("base05")
            .ok_or_else(|| LoomError::InvalidPalette("falta base05".to_string()))?;
        let ratio = contrast_ratio(foreground, background);
        if ratio < 7.0 {
            return Err(LoomError::InvalidPalette(format!(
                "base05 sobre base00 tiene contraste {ratio:.2}:1 (mínimo 7:1)"
            )));
        }
        for slot in ["base08", "base0b", "base0a", "base0d", "base0e", "base0c"] {
            let Some(color) = self.get(slot) else {
                continue;
            };
            let ratio = contrast_ratio(color, background);
            if ratio < 4.5 {
                return Err(LoomError::InvalidPalette(format!(
                    "{} sobre base00 tiene contraste {ratio:.2}:1 (mínimo 4.5:1)",
                    display_key(slot)
                )));
            }
        }
        Ok(())
    }
}

fn is_slot(slot: &str) -> bool {
    if slot.len() != 6 || !slot.starts_with("base") {
        return false;
    }
    let digits = &slot[4..];
    digits.len() == 2
        && digits.chars().all(|c| c.is_ascii_hexdigit())
        && u8::from_str_radix(digits, 16).is_ok_and(|value| value <= 0x17)
}

/// Clave canónica para escribir YAML (`base0a` → `base0A`).
pub fn display_key(slot: &str) -> String {
    if slot.len() == 6 && slot.starts_with("base") {
        format!("{}{}", &slot[..5], slot[5..].to_uppercase())
    } else {
        slot.to_string()
    }
}

/// Convierte un nombre libre en slug válido para tinty.
pub fn slugify(name: &str) -> String {
    let mut slug = String::with_capacity(name.len());
    let mut last_dash = false;
    for character in name.chars().flat_map(char::to_lowercase) {
        if character.is_ascii_alphanumeric() {
            slug.push(character);
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "esquema".to_string()
    } else {
        slug
    }
}

fn yaml_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' | '\r' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE16: &str = r##"
system: "base16"
name: "Prueba"
author: "Loom"
variant: "dark"
palette:
  base00: "#1d2021"
  base01: "#3c3836"
  base02: "#504945"
  base03: "#665c54"
  base04: "#bdae93"
  base05: "#d5c4a1"
  base06: "#ebdbb2"
  base07: "#fbf1c7"
  base08: "#fb4934"
  base09: "#fe8019"
  base0A: "#fabd2f"
  base0B: "#b8bb26"
  base0C: "#8ec07c"
  base0D: "#83a598"
  base0E: "#d3869b"
  base0F: "#d65d0e"
"##;

    #[test]
    fn parses_base16_and_normalizes_keys() {
        let scheme = Scheme::from_tinty_yaml(BASE16).expect("yaml válido");
        assert_eq!(scheme.system, System::Base16);
        assert_eq!(scheme.variant, Variant::Dark);
        assert_eq!(scheme.get("base0a"), Some(Rgb::new(0xfa, 0xbd, 0x2f)));
        assert_eq!(scheme.colors.len(), 16);
        assert_eq!(scheme.slug, "prueba");
    }

    #[test]
    fn detects_base24_from_palette() {
        let text = BASE16
            .replace("system: \"base16\"", "")
            .replace(
                "  base0F: \"#d65d0e\"",
                "  base0F: \"#d65d0e\"\n  base10: \"#101010\"\n  base11: \"#000000\"\n  base12: \"#ff0000\"\n  base13: \"#ffff00\"\n  base14: \"#00ff00\"\n  base15: \"#00ffff\"\n  base16: \"#0000ff\"\n  base17: \"#ff00ff\"",
            );
        let scheme = Scheme::from_tinty_yaml(&text).expect("yaml válido");
        assert_eq!(scheme.system, System::Base24);
        assert_eq!(scheme.colors.len(), 24);
    }

    #[test]
    fn rejects_broken_yaml() {
        assert!(matches!(
            Scheme::from_tinty_yaml("palette: [esto: no: es"),
            Err(LoomError::InvalidScheme(_))
        ));
        assert!(matches!(
            Scheme::from_tinty_yaml("name: sin paleta"),
            Err(LoomError::InvalidScheme(_))
        ));
    }

    #[test]
    fn rejects_missing_slot_and_bad_hex() {
        let missing = BASE16.replace("  base0F: \"#d65d0e\"\n", "");
        assert!(Scheme::from_tinty_yaml(&missing).is_err());

        let bad_hex = BASE16.replace("#d65d0e", "#zzzzzz");
        assert!(Scheme::from_tinty_yaml(&bad_hex).is_err());
    }

    #[test]
    fn roundtrips_through_yaml() {
        let scheme = Scheme::from_tinty_yaml(BASE16).expect("yaml válido");
        let reparsed = Scheme::from_tinty_yaml(&scheme.to_tinty_yaml()).expect("yaml propio");
        assert_eq!(scheme, reparsed);
    }

    #[test]
    fn accessible_rules_reject_low_contrast() {
        let mut scheme = Scheme::from_tinty_yaml(BASE16).expect("yaml válido");
        scheme
            .colors
            .insert("base05".to_string(), Rgb::new(0x20, 0x20, 0x20));
        let error = scheme
            .validate_accessible()
            .expect_err("debe fallar el contraste");
        assert!(matches!(error, LoomError::InvalidPalette(_)));
    }

    #[test]
    fn slugify_produces_tinty_safe_slugs() {
        assert_eq!(slugify("Loom  user mi tema"), "loom-user-mi-tema");
        assert_eq!(slugify("---"), "esquema");
        assert_eq!(display_key("base0a"), "base0A");
        assert_eq!(display_key("base10"), "base10");
    }

    #[test]
    fn set_color_validates_system_slots() {
        let mut scheme = Scheme::from_tinty_yaml(BASE16).expect("yaml válido");
        scheme
            .set_color("base0A", Rgb::new(0x11, 0x22, 0x33))
            .expect("slot válido");
        assert_eq!(scheme.get("base0a"), Some(Rgb::new(0x11, 0x22, 0x33)));
        assert!(matches!(
            scheme.set_color("base17", Rgb::new(0, 0, 0)),
            Err(LoomError::InvalidScheme(_))
        ));
    }
}
