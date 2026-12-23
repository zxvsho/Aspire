use crate::theme_engine::{Palette, Rgb, TintyOptions};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorSettings {
    pub tinty: TintyOptions,
    pub overrides: ColorOverrides,
    pub applications: ApplicationTargets,
    pub template_ansi: HashMap<String, HashMap<String, String>>,
    pub disabled_custom_templates: std::collections::BTreeSet<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ApplicationTargets {
    pub vscode: bool,
    pub zed: bool,
    pub neovim: bool,
    pub kitty: bool,
    pub foot: bool,
    pub alacritty: bool,
    pub ghostty: bool,
}

impl Default for ApplicationTargets {
    fn default() -> Self {
        Self {
            vscode: true,
            zed: true,
            neovim: true,
            kitty: true,
            foot: true,
            alacritty: true,
            ghostty: true,
        }
    }
}

impl ApplicationTargets {
    pub const NAMES: [&'static str; 7] = [
        "neovim",
        "zed",
        "vscode",
        "kitty",
        "foot",
        "alacritty",
        "ghostty",
    ];

    pub fn values(&self) -> [bool; 7] {
        [
            self.neovim,
            self.zed,
            self.vscode,
            self.kitty,
            self.foot,
            self.alacritty,
            self.ghostty,
        ]
    }

    pub fn set(&mut self, target: &str, enabled: bool) -> Result<()> {
        match target {
            "neovim" => self.neovim = enabled,
            "zed" => self.zed = enabled,
            "vscode" => self.vscode = enabled,
            "kitty" => self.kitty = enabled,
            "foot" => self.foot = enabled,
            "alacritty" => self.alacritty = enabled,
            "ghostty" => self.ghostty = enabled,
            _ => bail!("destino desconocido: {target}"),
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorOverrides {
    pub background: Option<String>,
    pub background_alt: Option<String>,
    pub foreground: Option<String>,
    pub selected: Option<String>,
    pub selectedtext: Option<String>,
    pub active: Option<String>,
    pub urgent: Option<String>,
    pub focus: Option<String>,
    pub border: Option<String>,
    pub ansi: HashMap<String, String>,
}

impl ColorSettings {
    pub fn lock() -> Result<fs::File> {
        let path = settings_path()?.with_extension("lock");
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;
        file.lock()
            .with_context(|| format!("no se pudo bloquear {}", path.display()))?;
        Ok(file)
    }

    pub fn load() -> Result<Self> {
        let path = settings_path()?;
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => {
                return Err(error).with_context(|| format!("no se pudo leer {}", path.display()));
            }
        };
        let settings: Self = toml::from_str(&text)
            .with_context(|| format!("configuración de color TOML inválida: {}", path.display()))?;
        settings.tinty.validate()?;
        Ok(settings)
    }

    pub fn save(&self) -> Result<()> {
        self.tinty.validate()?;
        let path = settings_path()?;
        let text =
            toml::to_string_pretty(self).context("no se pudo serializar la configuración")?;
        let temp = path.with_extension(format!(
            "toml.tmp-{}-{}",
            std::process::id(),
            TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let result = (|| {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)
                .with_context(|| format!("no se pudo crear {}", temp.display()))?;
            file.write_all(text.as_bytes())
                .with_context(|| format!("no se pudo escribir {}", temp.display()))?;
            file.sync_all()
                .with_context(|| format!("no se pudo sincronizar {}", temp.display()))?;
            fs::rename(&temp, &path)
                .with_context(|| format!("no se pudo publicar {}", path.display()))?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    }

    pub fn apply_overrides(&self, palette: &mut Palette) -> Result<()> {
        for (role, value) in [
            ("background", &self.overrides.background),
            ("background_alt", &self.overrides.background_alt),
            ("foreground", &self.overrides.foreground),
            ("selected", &self.overrides.selected),
            ("selectedtext", &self.overrides.selectedtext),
            ("active", &self.overrides.active),
            ("urgent", &self.overrides.urgent),
            ("focus", &self.overrides.focus),
        ] {
            let Some(value) = value else { continue };
            let color = parse_override(role, value)?;
            match role {
                "background" => palette.background = color,
                "background_alt" => palette.background_alt = color,
                "foreground" => palette.foreground = color,
                "selected" => palette.selected = color,
                "selectedtext" => palette.selectedtext = color,
                "active" => palette.active = color,
                "urgent" => palette.urgent = color,
                "focus" => palette.focus = color,
                _ => unreachable!(),
            }
        }
        for (key, value) in &self.overrides.ansi {
            let index = key
                .strip_prefix("color")
                .and_then(|index| index.parse::<usize>().ok())
                .filter(|index| *index < 16)
                .with_context(|| format!("slot ANSI desconocido: {key}"))?;
            palette.ansi[index] = Some(parse_override(key, value)?);
        }
        Ok(())
    }
}

pub fn settings_path() -> Result<PathBuf> {
    Ok(crate::state::state_dir()?.join("settings.toml"))
}

fn parse_override(role: &str, value: &str) -> Result<Rgb> {
    Rgb::from_hex(value).with_context(|| format!("color inválido para {role}: {value}"))
}

pub fn validate_role(role: &str) -> Result<()> {
    if matches!(
        role,
        "background"
            | "background_alt"
            | "foreground"
            | "selected"
            | "selectedtext"
            | "active"
            | "urgent"
            | "focus"
            | "border"
    ) {
        return Ok(());
    }
    if let Some(index) = role
        .strip_prefix("color")
        .and_then(|index| index.parse::<usize>().ok())
        .filter(|index| *index < 16)
    {
        let _ = index;
        return Ok(());
    }
    bail!("rol desconocido: {role}; usa background, foreground, selected, focus o color0..color15")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_semantic_and_ansi_overrides() {
        let mut settings = ColorSettings::default();
        settings.overrides.focus = Some("#123456".to_string());
        settings
            .overrides
            .ansi
            .insert("color4".to_string(), "#abcdef".to_string());
        let mut palette = crate::native_colors::palette_from_source(
            Rgb::from_hex("#cc8844").unwrap(),
            &TintyOptions::default(),
        )
        .unwrap();
        settings.apply_overrides(&mut palette).unwrap();
        assert_eq!(palette.focus, Rgb::from_hex("#123456").unwrap());
        assert_eq!(palette.ansi[4], Some(Rgb::from_hex("#abcdef").unwrap()));
    }

    #[test]
    fn rejects_unknown_ansi_slots_and_malformed_colors() {
        let mut settings = ColorSettings::default();
        settings
            .overrides
            .ansi
            .insert("color16".to_string(), "#112233".to_string());
        let mut palette = crate::native_colors::palette_from_source(
            Rgb::from_hex("#cc8844").unwrap(),
            &TintyOptions::default(),
        )
        .unwrap();
        assert!(settings.apply_overrides(&mut palette).is_err());

        settings.overrides.ansi.clear();
        settings.overrides.background = Some("red".to_string());
        assert!(settings.apply_overrides(&mut palette).is_err());
    }

    #[test]
    fn validates_tinty_system_and_variant() {
        assert!(TintyOptions::default().validate().is_ok());
        let mut options = TintyOptions::default();
        options.system = "base32".to_string();
        assert!(options.validate().is_err());
        options.system = "base24".to_string();
        options.variant = "auto".to_string();
        assert!(options.validate().is_err());
    }

    #[test]
    fn application_targets_are_enabled_by_default() {
        assert_eq!(ApplicationTargets::default().values(), [true; 7]);
    }
}
