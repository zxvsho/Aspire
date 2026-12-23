//! Motor de color del dotfile.
//!
//! Vive en `aspire-core` (sin GUI). Loom edita y aplica la paleta; `aspire-bg`
//! la vuelve a aplicar al cambiar fondos cuando se solicita:
//!
//! - **tinty**: aplica esquemas Base16/Base24 y aporta sus slots a las
//!   plantillas Rust. Loom puede generar un esquema de usuario desde un fondo.
//!
//! La paleta semántica y los slots ANSI son los que leen waybar, rofi,
//! aspire-menu, aspire-bg, mako y las plantillas locales.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

pub use crate::reload::{mango_target_handled, waybar_target_handled, TargetCfg};

static RENDER_ID: AtomicU64 = AtomicU64::new(0);

fn home() -> Result<PathBuf> {
    dirs::home_dir().context("no se pudo obtener HOME")
}

fn config_dir() -> Result<PathBuf> {
    Ok(home()?.join(".config"))
}

// ---------------------------------------------------------------------------
// Motor
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    Tinty,
}

impl Engine {
    pub fn as_str(self) -> &'static str {
        match self {
            Engine::Tinty => "tinty",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "tinty" => Some(Engine::Tinty),
            _ => None,
        }
    }
}

fn yaml_escape(value: &str) -> String {
    value
        .chars()
        .map(|character| match character {
            '"' => "\\\"".to_string(),
            '\\' => "\\\\".to_string(),
            '\n' | '\r' => " ".to_string(),
            character => character.to_string(),
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TintyOptions {
    pub system: String,
    pub variant: String,
}

impl Default for TintyOptions {
    fn default() -> Self {
        Self {
            system: "base24".to_string(),
            variant: "dark".to_string(),
        }
    }
}

impl TintyOptions {
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.system.as_str(), "base16" | "base24") {
            bail!("sistema Tinty inválido: {} (base16|base24)", self.system);
        }
        if !matches!(self.variant.as_str(), "dark" | "light") {
            bail!("variante Tinty inválida: {} (dark|light)", self.variant);
        }
        Ok(())
    }
}

/// Aspire usa Tinty como único motor de temas.
pub fn active_engine() -> Engine {
    Engine::Tinty
}

pub fn set_active_engine(_engine: Engine) -> Result<()> {
    crate::state::set_active_engine_str(Engine::Tinty.as_str())
}

pub fn tinty_scheme() -> Option<String> {
    crate::state::tinty_theme()
}

pub fn save_tinty_scheme(scheme: &str) -> Result<()> {
    crate::state::save_tinty_theme(scheme)
}

/// Último wallpaper aplicado (lo escribe aspire-bg al guardar su config).
pub fn last_wallpaper() -> Option<PathBuf> {
    crate::state::last_wallpaper()
}

// ---------------------------------------------------------------------------
// Color y paleta
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub fn from_hex(value: &str) -> Option<Self> {
        let value = value.trim().trim_start_matches('#');
        if (value.len() != 6 && value.len() != 8) || !value.is_ascii() {
            return None;
        }
        Some(Self {
            r: u8::from_str_radix(&value[0..2], 16).ok()?,
            g: u8::from_str_radix(&value[2..4], 16).ok()?,
            b: u8::from_str_radix(&value[4..6], 16).ok()?,
        })
    }

    pub fn hex(self) -> String {
        format!("{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Mezcla `self` con `other`; `self_pct` es el peso de `self` (0-100).
    pub fn mix(self, other: Self, self_pct: u8) -> Self {
        let a = self_pct as u32;
        let b = 100 - a;
        Self {
            r: ((self.r as u32 * a + other.r as u32 * b) / 100) as u8,
            g: ((self.g as u32 * a + other.g as u32 * b) / 100) as u8,
            b: ((self.b as u32 * a + other.b as u32 * b) / 100) as u8,
        }
    }

    pub fn to_hsl(self) -> (f32, f32, f32) {
        let r = self.r as f32 / 255.0;
        let g = self.g as f32 / 255.0;
        let b = self.b as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let lightness = (max + min) / 2.0;

        if delta == 0.0 {
            return (0.0, 0.0, lightness * 100.0);
        }

        let saturation = delta / (1.0 - (2.0 * lightness - 1.0).abs());
        let hue = if max == r {
            ((g - b) / delta).rem_euclid(6.0)
        } else if max == g {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };

        (hue * 60.0, saturation * 100.0, lightness * 100.0)
    }

    pub fn from_hsl(hue: f32, saturation: f32, lightness: f32) -> Self {
        let hue = if hue.is_finite() {
            hue.rem_euclid(360.0) / 60.0
        } else {
            0.0
        };
        let saturation = if saturation.is_finite() {
            saturation.clamp(0.0, 100.0) / 100.0
        } else {
            0.0
        };
        let lightness = if lightness.is_finite() {
            lightness.clamp(0.0, 100.0) / 100.0
        } else {
            0.0
        };
        let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
        let second = chroma * (1.0 - (hue.rem_euclid(2.0) - 1.0).abs());
        let (r, g, b) = match hue as u8 {
            0 => (chroma, second, 0.0),
            1 => (second, chroma, 0.0),
            2 => (0.0, chroma, second),
            3 => (0.0, second, chroma),
            4 => (second, 0.0, chroma),
            _ => (chroma, 0.0, second),
        };
        let offset = lightness - chroma / 2.0;
        let channel = |value: f32| ((value + offset) * 255.0).round().clamp(0.0, 255.0) as u8;

        Self {
            r: channel(r),
            g: channel(g),
            b: channel(b),
        }
    }
}

/// Los 7 colores que consumen los componentes del dotfile.
#[derive(Debug, Clone)]
pub struct Palette {
    pub background: Rgb,
    pub background_alt: Rgb,
    pub foreground: Rgb,
    pub selected: Rgb,
    pub selectedtext: Rgb,
    pub active: Rgb,
    pub urgent: Rgb,
    /// Acento para el borde enfocado de Mango (focus_color / maximized_screen_color).
    /// Por defecto vale `selected`; los paquetes pueden definir `focus` en colors.toml.
    pub focus: Rgb,
    pub ansi: [Option<Rgb>; 16],
}

impl Palette {
    /// Slots ANSI según la sección 14 de aspire-themes-spec.md.
    pub fn from_tinty_slots(slots: &HashMap<String, String>) -> Option<Self> {
        let get = |key: &str| slots.get(key).and_then(|s| Rgb::from_hex(s));
        let base24 = slots.contains_key("base12");
        let _bright = |base_key: &str, bright_key: &str| {
            if base24 {
                get(bright_key).or_else(|| get(base_key))
            } else {
                get(base_key)
            }
        };
        let dark1 = get("base08");
        let dark2 = get("base0b");
        let dark3 = get("base0a");
        let dark4 = get("base0d");
        let dark5 = get("base0e");
        let dark6 = get("base0c");
        let bright1 = if base24 { get("base12") } else { get("base08") };
        let bright2 = if base24 { get("base14") } else { get("base0b") };
        let bright3 = if base24 { get("base13") } else { get("base0a") };
        let bright4 = if base24 { get("base16") } else { get("base0d") };
        let bright5 = if base24 { get("base17") } else { get("base0e") };
        let bright6 = if base24 { get("base15") } else { get("base0c") };
        Some(Self {
            // Mapeo canónico (igual para base16 y base24):
            //   background     = base00
            //   background_alt = base01
            //   foreground     = base05
            //   selected       = base0D (acento del tema)
            //   selectedtext   = #000000 (fijo, como color-engine.sh)
            //   active         = base05
            //   urgent         = base08
            background: get("base00")?,
            background_alt: get("base01")?,
            foreground: get("base05")?,
            selected: get("base0d")?,
            selectedtext: Rgb { r: 0, g: 0, b: 0 },
            active: get("base05")?,
            urgent: get("base08")?,
            // Sin slot propio para el borde enfocado: mismo acento que `selected`.
            focus: get("base0d")?,
            ansi: [
                get("base00"),                   // color0  = base00
                dark1.or_else(|| get("base08")), // color1  = base08
                dark2.or_else(|| get("base0b")), // color2  = base0B
                dark3.or_else(|| get("base0a")), // color3  = base0A
                dark4.or_else(|| get("base0d")), // color4  = base0D
                dark5.or_else(|| get("base0e")), // color5  = base0E
                dark6.or_else(|| get("base0c")), // color6  = base0C
                get("base05"),                   // color7  = base05
                get("base03"),                   // color8  = base03
                bright1,                         // color9  = base08 (base24: base12)
                bright2,                         // color10 = base0B (base24: base14)
                bright3,                         // color11 = base0A (base24: base13)
                bright4,                         // color12 = base0D (base24: base16)
                bright5,                         // color13 = base0E (base24: base17)
                bright6,                         // color14 = base0C (base24: base15)
                get("base07"),                   // color15 = base07
            ],
        })
    }

    pub fn template_tokens(&self) -> HashMap<String, String> {
        let mut tokens = HashMap::from([
            ("bg".to_string(), format!("#{}", self.background.hex())),
            ("fg".to_string(), format!("#{}", self.foreground.hex())),
            (
                "background".to_string(),
                format!("#{}", self.background.hex()),
            ),
            (
                "background_alt".to_string(),
                format!("#{}", self.background_alt.hex()),
            ),
            (
                "foreground".to_string(),
                format!("#{}", self.foreground.hex()),
            ),
            ("selected".to_string(), format!("#{}", self.selected.hex())),
            (
                "selectedtext".to_string(),
                format!("#{}", self.selectedtext.hex()),
            ),
            ("active".to_string(), format!("#{}", self.active.hex())),
            ("urgent".to_string(), format!("#{}", self.urgent.hex())),
            ("focus".to_string(), format!("#{}", self.focus.hex())),
        ]);
        for (index, color) in self.ansi.iter().enumerate() {
            if let Some(color) = color {
                tokens.insert(format!("color{index}"), format!("#{}", color.hex()));
            }
        }
        tokens
    }

    /// Escribe la paleta compatible y, si están instaladas, renderiza las
    /// plantillas Rust antes de actualizar la configuración del sistema.
    pub fn write(&self, engine: Engine) -> Result<()> {
        self.write_files(engine)?;
        render_templates(&self.template_tokens())?;
        crate::editor_targets::apply(self)?;
        Ok(())
    }

    /// Escribe solo los archivos de paleta (rasi/css/wob y el enlace de
    /// rofi), sin renderizar plantillas. Lo usa la transacción de
    /// `apply_package` para poder deshacer el render por separado.
    pub fn write_files(&self, engine: Engine) -> Result<()> {
        let dir = config_dir()?.join("theme-engine");
        std::fs::create_dir_all(&dir).context("no se pudo crear theme-engine")?;

        let mut rasi = format!(
            "/**\n *\n * Colors — generado por aspire-bg ({})\n **/\n* {{\n    background:     #{}FF;\n    background-alt: #{}FF;\n    foreground:     #{}FF;\n    selected:       #{}FF;\n    selectedtext:   #{}FF;\n    active:         #{}FF;\n    urgent:         #{}FF;\n",
            engine.as_str(),
            self.background.hex(),
            self.background_alt.hex(),
            self.foreground.hex(),
            self.selected.hex(),
            self.selectedtext.hex(),
            self.active.hex(),
            self.urgent.hex(),
        );
        rasi.push_str(&format!("    focus:          #{}FF;\n", self.focus.hex()));
        for (index, color) in self.ansi.iter().enumerate() {
            if let Some(color) = color {
                rasi.push_str(&format!("    color{index}:       #{}FF;\n", color.hex()));
            }
        }
        rasi.push_str("}\n");
        std::fs::write(dir.join("colors.rasi"), rasi).context("no se pudo escribir colors.rasi")?;

        let mut css = format!(
            "/* Generado por aspire-bg ({}) — NO EDITAR A MANO */\n@define-color background #{};\n@define-color background-alt #{};\n@define-color foreground #{};\n@define-color selected #{};\n@define-color selectedtext #{};\n@define-color active #{};\n@define-color urgent #{};\n",
            engine.as_str(),
            self.background.hex(),
            self.background_alt.hex(),
            self.foreground.hex(),
            self.selected.hex(),
            self.selectedtext.hex(),
            self.active.hex(),
            self.urgent.hex(),
        );
        for (index, color) in self.ansi.iter().enumerate() {
            if let Some(color) = color {
                css.push_str(&format!("@define-color color{} #{};\n", index, color.hex()));
            }
        }
        std::fs::write(dir.join("colors.css"), css).context("no se pudo escribir colors.css")?;

        // wob: barra de volumen/brillo con el color de acento del sistema.
        let wob_dir = config_dir()?.join("wob");
        std::fs::create_dir_all(&wob_dir)
            .with_context(|| format!("no se pudo crear {}", wob_dir.display()))?;
        let wob_cfg = format!(
            "bar_color={}\nbackground_color={}\nborder_color={}\n",
            self.selected.hex().trim_start_matches('#'),
            self.background.hex().trim_start_matches('#'),
            self.selected.hex().trim_start_matches('#'),
        );
        std::fs::write(wob_dir.join("wob.ini"), wob_cfg).context("no se pudo escribir wob.ini")?;

        crate::favnyr_theme::apply(self)?;

        Ok(())
    }

    /// Aplica la paleta a los componentes compartidos del sistema.
    pub fn apply_system(&self) -> Result<()> {
        self.apply_system_files()?;
        crate::reload::reload_all(&crate::reload::Ctx {
            palette: Some(self),
        });
        Ok(())
    }

    /// Igual que [`Palette::apply_system`] pero sin recargar programas.
    /// La transacción recarga solo cuando todos los pasos han ido bien.
    pub fn apply_system_files(&self) -> Result<()> {
        apply_mango_palette(self)?;
        self.apply_mako()?;
        Ok(())
    }

    fn apply_mako(&self) -> Result<()> {
        let Ok(dir) = config_dir() else { return Ok(()) };
        let path = dir.join("mako/config");
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Ok(());
        };
        let mut section = String::new();
        let mut out = String::with_capacity(text.len() + 64);
        for line in text.lines() {
            let trimmed = line.trim_start();
            if trimmed.starts_with('[') {
                section = trimmed.to_string();
            }
            let critical = section.starts_with("[urgency=critical]");
            let replacement = if let Some(rest) = trimmed.strip_prefix("background-color=") {
                let _ = rest;
                Some(format!("background-color=#{}E6", self.background.hex()))
            } else if trimmed.starts_with("text-color=") {
                Some(format!("text-color=#{}", self.foreground.hex()))
            } else if trimmed.starts_with("border-color=") {
                let color = if critical { self.urgent } else { self.selected };
                Some(format!("border-color=#{}", color.hex()))
            } else if trimmed.starts_with("progress-color=") {
                Some(format!("progress-color=over #{}", self.selected.hex()))
            } else {
                None
            };
            out.push_str(&replacement.unwrap_or_else(|| line.to_string()));
            out.push('\n');
        }
        std::fs::write(&path, out).context("no se pudo escribir la configuración de mako")?;
        Ok(())
    }
}

pub fn apply_mango_palette(palette: &Palette) -> Result<()> {
    let values = mango_configured_colors(palette)?;
    crate::mango_config::apply_mango_colors(&values)
}

pub fn apply_mango_borders(palette: &Palette) -> Result<()> {
    let values = mango_configured_colors(palette)?;
    crate::mango_config::apply_mango_colors(&values[1..])
}

pub fn read_applied_palette() -> Result<Option<Palette>> {
    let path = config_dir()?.join("theme-engine/colors.rasi");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(error).with_context(|| format!("no se pudo leer {}", path.display()))
        }
    };
    let settings = crate::color_settings::ColorSettings::load()?;
    parse_palette_rasi(&text, settings.overrides.focus.as_deref()).map(Some)
}

fn parse_palette_rasi(text: &str, focus_override: Option<&str>) -> Result<Palette> {
    let mut colors = HashMap::new();
    for line in text.lines() {
        let Some((name, value)) = line.trim().split_once(':') else {
            continue;
        };
        let value = value.trim().strip_suffix(';').unwrap_or(value.trim());
        if value.starts_with('#') {
            colors.insert(name.trim().to_string(), value.to_string());
        }
    }

    let color = |name: &str| -> Result<Rgb> {
        let value = colors
            .get(name)
            .with_context(|| format!("falta el color `{name}` en colors.rasi"))?;
        let hex = value.trim_start_matches('#');
        let hex = match hex.len() {
            6 => hex,
            8 => &hex[..6],
            _ => bail!("color inválido para `{name}` en colors.rasi: {value}"),
        };
        Rgb::from_hex(hex).with_context(|| format!("color inválido para `{name}`: {value}"))
    };
    let selected = color("selected")?;
    let focus = if let Some(value) = focus_override {
        Rgb::from_hex(value).with_context(|| format!("color inválido para focus: {value}"))?
    } else if colors.contains_key("focus") {
        color("focus")?
    } else {
        selected
    };
    let mut ansi = [None; 16];
    for (index, slot) in ansi.iter_mut().enumerate() {
        let key = format!("color{index}");
        if colors.contains_key(&key) {
            *slot = Some(color(&key)?);
        }
    }
    Ok(Palette {
        background: color("background")?,
        background_alt: color("background-alt")?,
        foreground: color("foreground")?,
        selected,
        selectedtext: color("selectedtext")?,
        active: color("active")?,
        urgent: color("urgent")?,
        focus,
        ansi,
    })
}

fn mango_color_values(palette: &Palette) -> [(&'static str, u32); 10] {
    let border = palette.background.mix(palette.foreground, 92);
    [
        ("root_color", mango_color(palette.background)),
        ("border_color", mango_color(border)),
        ("focus_color", mango_color(palette.focus)),
        ("drop_color", mango_color(palette.active)),
        ("split_color", mango_color(palette.active)),
        ("maximized_screen_color", mango_color(palette.focus)),
        ("urgent_color", mango_color(palette.urgent)),
        ("scratchpad_color", mango_color(palette.foreground)),
        ("global_color", mango_color(palette.active)),
        ("overlay_color", mango_color(palette.active)),
    ]
}

fn mango_configured_colors(palette: &Palette) -> Result<[(&'static str, u32); 10]> {
    let mut values = mango_color_values(palette);
    if let Some(override_color) = crate::color_settings::ColorSettings::load()?
        .overrides
        .border
    {
        let color = Rgb::from_hex(&override_color).context("color inválido para border")?;
        values[1].1 = mango_color(color);
    }
    Ok(values)
}

fn mango_color(color: Rgb) -> u32 {
    u32::from_be_bytes([color.r, color.g, color.b, u8::MAX])
}

/// Renderiza `templates/<app>.tpl` en Rust y activa el conjunto completo
/// mediante un intercambio atómico de `current`. Devuelve `None` cuando
/// todavía no hay un directorio de plantillas instalado.
pub fn render_templates(tokens: &HashMap<String, String>) -> Result<Option<PathBuf>> {
    let Some(journal) = render_templates_deferred(tokens)? else {
        return Ok(None);
    };
    let current = journal.current().to_path_buf();
    journal.finalize();
    Ok(Some(current))
}

/// Igual que [`render_templates`], pero no borra el render anterior: el
/// llamante debe confirmarlo con [`RenderJournal::finalize`] o deshacerlo
/// con [`RenderJournal::rollback`]. Lo usa la transacción de temas.
pub fn render_templates_deferred(
    tokens: &HashMap<String, String>,
) -> Result<Option<RenderJournal>> {
    let root = config_dir()?.join("theme-engine");
    std::fs::create_dir_all(&root)
        .with_context(|| format!("no se pudo crear {}", root.display()))?;

    let sources = template_sources(&root);
    let include_neovim = crate::color_settings::ColorSettings::load()?
        .applications
        .neovim;
    if sources.is_empty() && !include_neovim {
        return Ok(None);
    }
    render_templates_in_journal(&root, &sources, tokens).map(Some)
}

fn template_sources(root: &Path) -> Vec<PathBuf> {
    let mut sources = Vec::new();
    if let Some(id) = active_theme_id() {
        if let Some(pkg) = crate::themes::find_theme(&id) {
            let td = pkg.root.join("templates");
            if td.is_dir() {
                sources.push(td);
            }
        }
    }
    let global = root.join("templates");
    if global.is_dir() {
        sources.push(global);
    }
    let custom = root.join("loom-targets");
    if custom.is_dir() {
        sources.push(custom);
    }
    sources
}

pub fn template_outputs() -> Result<Vec<String>> {
    let mut outputs = std::collections::BTreeSet::from(["nvim-palette.lua".to_string()]);
    for dir in template_sources(&config_dir()?.join("theme-engine")) {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                if let Some(name) = entry
                    .file_name()
                    .to_str()
                    .and_then(|s| s.strip_suffix(".tpl"))
                    .filter(|name| valid_template_name(name))
                {
                    outputs.insert(name.into());
                }
            }
        }
    }
    Ok(outputs.into_iter().collect())
}

pub fn custom_template_dir() -> Result<PathBuf> {
    Ok(config_dir()?.join("theme-engine/loom-targets"))
}

pub fn validate_custom_template(name: &str, contents: &str) -> Result<()> {
    if !valid_template_name(name)
        || name.len() > 128
        || matches!(
            name,
            "colors.rasi" | "colors.css" | "nvim-palette.lua" | "nvim-colorscheme.lua"
        )
    {
        bail!("nombre reservado o inválido para la salida: {name}");
    }
    let mut tokens = [
        "bg",
        "fg",
        "background",
        "background_alt",
        "foreground",
        "selected",
        "selectedtext",
        "active",
        "urgent",
        "focus",
    ]
    .into_iter()
    .map(|name| (name.into(), "#123456".into()))
    .collect::<HashMap<_, _>>();
    tokens.extend((0..16).map(|index| (format!("color{index}"), "#123456".into())));
    validate_rendered_output(name, &render_template(contents, &tokens)?)
}

/// Journal de un render: permite deshacer el intercambio de `current` y
/// borrar el render nuevo si la aplicación del tema falla después.
#[derive(Debug)]
pub struct RenderJournal {
    root: PathBuf,
    current: PathBuf,
    new_target: PathBuf,
    previous_target: Option<PathBuf>,
}

impl RenderJournal {
    pub fn current(&self) -> &Path {
        &self.current
    }

    /// Confirma el render y elimina el directorio renderizado anterior.
    pub fn finalize(self) {
        if let Some(previous_target) = self.previous_target {
            let previous_path = if previous_target.is_absolute() {
                previous_target
            } else {
                self.root.join(previous_target)
            };
            if let Ok(previous_path) = std::fs::canonicalize(&previous_path) {
                let managed_name = previous_path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(".rendered-"));
                if managed_name
                    && previous_path.parent() == Some(self.root.as_path())
                    && previous_path != self.new_target
                {
                    let _ = remove_render_path(&previous_path);
                }
            }
        }
    }

    /// Devuelve `current` al render anterior y elimina el nuevo.
    pub fn rollback(self) -> Result<()> {
        match self.previous_target {
            Some(target) => {
                let pending = self.root.join(format!(".current-rollback-{}", render_id()));
                create_symlink(&target, &pending).with_context(|| {
                    format!(
                        "no se pudo recrear el enlace temporal {}",
                        pending.display()
                    )
                })?;
                std::fs::rename(&pending, &self.current).with_context(|| {
                    format!("no se pudo restaurar el enlace {}", self.current.display())
                })?;
            }
            None => {
                remove_render_path(&self.current)?;
            }
        }
        remove_render_path(&self.new_target)?;
        Ok(())
    }
}

fn active_theme_id() -> Option<String> {
    let scheme = tinty_scheme()?;
    let after = scheme.split_once('-')?.1;
    let id = after.strip_prefix("aspire-").unwrap_or(after);
    Some(id.to_string())
}

#[cfg(test)]
fn render_templates_in(
    root: &Path,
    sources: &[PathBuf],
    tokens: &HashMap<String, String>,
) -> Result<PathBuf> {
    let journal = render_templates_in_journal_with_targets(root, sources, tokens, false, None)?;
    let current = journal.current().to_path_buf();
    journal.finalize();
    Ok(current)
}

fn render_templates_in_journal(
    root: &Path,
    sources: &[PathBuf],
    tokens: &HashMap<String, String>,
) -> Result<RenderJournal> {
    let neovim_enabled = crate::color_settings::ColorSettings::load()?
        .applications
        .neovim;
    render_templates_in_journal_with_targets(
        root,
        sources,
        tokens,
        neovim_enabled,
        active_theme_id(),
    )
}

fn render_templates_in_journal_with_targets(
    root: &Path,
    sources: &[PathBuf],
    tokens: &HashMap<String, String>,
    neovim_enabled: bool,
    active_theme: Option<String>,
) -> Result<RenderJournal> {
    let root = std::fs::canonicalize(root)
        .with_context(|| format!("no se pudo resolver {}", root.display()))?;
    let current = root.join("current");
    let previous_target = match std::fs::symlink_metadata(&current) {
        Ok(metadata) if metadata.file_type().is_symlink() => Some(
            std::fs::read_link(&current)
                .with_context(|| format!("no se pudo leer el enlace {}", current.display()))?,
        ),
        Ok(_) => bail!(
            "se rehúsa reemplazar {} porque no es un symlink",
            current.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(error)
                .with_context(|| format!("no se pudo inspeccionar {}", current.display()))
        }
    };

    // Recoger .tpl de todas las fuentes, prioridad por orden de `sources`
    // (el primero gana si hay mismo nombre de archivo).
    let settings = crate::color_settings::ColorSettings::load()?;
    let custom_dir = root.join("loom-targets");
    let mut collected: Vec<(String, PathBuf)> = Vec::new();
    let mut skipped_custom = false;
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for src in sources {
        let is_custom = src.canonicalize().is_ok_and(|path| path == custom_dir);
        let Ok(entries) = std::fs::read_dir(src) else {
            continue;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let metadata = match std::fs::symlink_metadata(&path) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if !metadata.file_type().is_file() {
                continue;
            }
            let file_name = match path.file_name().and_then(|n| n.to_str()) {
                Some(n) => n,
                None => continue,
            };
            if !file_name.ends_with(".tpl") {
                continue;
            }
            let output_name = match file_name.strip_suffix(".tpl") {
                Some(n) if valid_template_name(n) => n.to_string(),
                _ => continue,
            };
            if !template_enabled_for_targets(&output_name, neovim_enabled) {
                continue;
            }
            if is_custom && settings.disabled_custom_templates.contains(&output_name) {
                skipped_custom = true;
                continue;
            }
            if !seen.insert(output_name.clone()) {
                continue; // ya aportado por una fuente de mayor prioridad
            }
            collected.push((output_name, path));
        }
    }
    let include_neovim = neovim_enabled && !seen.contains("nvim-palette.lua");
    if collected.is_empty() && !include_neovim && !skipped_custom {
        bail!("no hay plantillas .tpl en las fuentes configuradas");
    }

    let id = render_id();
    let staging = root.join(format!(".staging-{id}"));
    let rendered = root.join(format!(".rendered-{id}"));
    let pending_link = root.join(format!(".current-{id}"));
    std::fs::create_dir(&staging)
        .with_context(|| format!("no se pudo crear staging {}", staging.display()))?;

    let render_result = (|| -> Result<()> {
        let render = |name: &str, input: &str| {
            if let Some(overrides) = settings.template_ansi.get(name) {
                let mut local = tokens.clone();
                for (key, value) in overrides {
                    if key
                        .strip_prefix("color")
                        .and_then(|i| i.parse::<u8>().ok())
                        .is_some_and(|i| i < 16)
                    {
                        let color = Rgb::from_hex(value)
                            .with_context(|| format!("color inválido para {name}/{key}"))?;
                        local.insert(key.clone(), format!("#{}", color.hex()));
                    }
                }
                render_template(input, &local)
            } else {
                render_template(input, tokens)
            }
        };
        for (output_name, source) in &collected {
            let template = std::fs::read_to_string(source)
                .with_context(|| format!("no se pudo leer la plantilla {}", source.display()))?;
            let output = render(output_name, &template)
                .with_context(|| format!("error al renderizar {}", source.display()))?;
            validate_rendered_output(output_name, &output)?;
            std::fs::write(staging.join(output_name), output)
                .with_context(|| format!("no se pudo escribir {} en staging", output_name))?;
        }
        if include_neovim {
            let output = render(
                "nvim-palette.lua",
                include_str!("../templates/nvim-palette.lua.tpl"),
            )
            .context("no se pudo renderizar la plantilla integrada de Neovim")?;
            validate_rendered_output("nvim-palette.lua", &output)?;
            std::fs::write(staging.join("nvim-palette.lua"), output)
                .context("no se pudo escribir nvim-palette.lua")?;
        }
        if !collected.is_empty() || include_neovim {
            validate_staging(&staging)?;
        }
        // include/ del tema activo: copia verbatim (sin tokens).
        if let Some(id) = active_theme {
            if let Some(pkg) = crate::themes::find_theme(&id) {
                let inc = pkg.root.join("include");
                if inc.is_dir() {
                    if let Ok(entries) = std::fs::read_dir(&inc) {
                        for entry in entries.flatten() {
                            let path = entry.path();
                            if path.is_file() {
                                if let Some(name) = path.file_name() {
                                    if !template_enabled_for_targets(
                                        name.to_string_lossy().as_ref(),
                                        neovim_enabled,
                                    ) {
                                        continue;
                                    }
                                    let _ = std::fs::copy(&path, staging.join(name));
                                }
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    })();

    if let Err(error) = render_result {
        remove_render_path(&staging).with_context(|| {
            format!("falló la limpieza de staging después del error: {error:#}")
        })?;
        return Err(error);
    }

    if let Err(error) = std::fs::rename(&staging, &rendered) {
        remove_render_path(&staging)?;
        return Err(error)
            .with_context(|| format!("no se pudo publicar el staging en {}", rendered.display()));
    }
    if let Err(error) = create_symlink(&rendered, &pending_link) {
        remove_render_path(&rendered)?;
        return Err(error).with_context(|| {
            format!(
                "no se pudo crear el symlink temporal {}",
                pending_link.display()
            )
        })?;
    }
    if let Err(error) = std::fs::rename(&pending_link, &current) {
        remove_render_path(&pending_link)?;
        remove_render_path(&rendered)?;
        return Err(error).with_context(|| {
            format!(
                "no se pudo intercambiar atómicamente el symlink {}",
                current.display()
            )
        })?;
    }

    Ok(RenderJournal {
        root: root.to_path_buf(),
        current,
        new_target: rendered,
        previous_target,
    })
}

fn create_symlink(target: &Path, link: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link)
    }
    #[cfg(not(unix))]
    {
        let _ = (target, link);
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "el intercambio de theme-engine/current requiere symlinks Unix",
        ))
    }
}

fn render_id() -> String {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = RENDER_ID.fetch_add(1, Ordering::Relaxed);
    format!("{}-{timestamp}-{sequence}", std::process::id())
}

fn template_enabled_for_targets(name: &str, neovim_enabled: bool) -> bool {
    neovim_enabled || !matches!(name, "nvim-palette.lua" | "nvim-colorscheme.lua")
}

fn valid_template_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
        })
}

fn render_template(template: &str, tokens: &HashMap<String, String>) -> Result<String> {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("${") {
        output.push_str(&rest[..start]);
        let token_start = start + 2;
        let end = rest[token_start..]
            .find('}')
            .map(|offset| token_start + offset)
            .context("token sin llave de cierre `}`")?;
        let name = &rest[token_start..end];
        if name.is_empty() || name.contains("${") || name.contains('{') {
            bail!("sintaxis de token inválida: ${{{name}}}");
        }
        let value = tokens
            .get(name)
            .with_context(|| format!("token no disponible: ${{{name}}}"))?;
        if value.contains('\0') {
            bail!("el valor del token ${{{name}}} contiene NUL");
        }
        output.push_str(value);
        rest = &rest[end + 1..];
    }
    output.push_str(rest);
    if output.contains("${") {
        bail!("la salida contiene tokens sin resolver");
    }
    Ok(output)
}

fn validate_rendered_output(name: &str, output: &str) -> Result<()> {
    if !valid_template_name(name) {
        bail!("nombre de salida no válido: {name}");
    }
    if output.trim().is_empty() {
        bail!("la salida renderizada está vacía: {name}");
    }
    if output.contains('\0') || output.contains("${") {
        bail!("la salida renderizada contiene datos no válidos: {name}");
    }
    Ok(())
}

fn validate_staging(staging: &Path) -> Result<()> {
    let entries = std::fs::read_dir(staging)
        .with_context(|| format!("no se pudo validar staging {}", staging.display()))?;
    let mut count = 0;
    for entry in entries {
        let entry =
            entry.with_context(|| format!("no se pudo leer staging {}", staging.display()))?;
        let metadata = std::fs::symlink_metadata(entry.path())
            .with_context(|| format!("no se pudo inspeccionar {}", entry.path().display()))?;
        if !metadata.file_type().is_file() {
            bail!("el staging contiene una entrada que no es archivo regular");
        }
        let content = std::fs::read_to_string(entry.path())
            .with_context(|| format!("no se pudo validar {}", entry.path().display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        validate_rendered_output(&name, &content)?;
        count += 1;
    }
    if count == 0 {
        bail!("el staging no contiene archivos renderizados");
    }
    Ok(())
}

fn remove_render_path(path: &Path) -> Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_dir() => std::fs::remove_dir_all(path)
            .with_context(|| format!("no se pudo eliminar el directorio {}", path.display())),
        Ok(_) => std::fs::remove_file(path)
            .with_context(|| format!("no se pudo eliminar {}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => {
            Err(error).with_context(|| format!("no se pudo inspeccionar {}", path.display()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_hsl_conversion_round_trips_and_clamps_slider_ranges() {
        let orange = Rgb::from_hex("#d45e2a").unwrap();
        let (hue, saturation, lightness) = orange.to_hsl();
        assert_eq!(Rgb::from_hsl(hue, saturation, lightness), orange);
        assert_eq!(Rgb::from_hsl(0.0, 100.0, 50.0), Rgb { r: 255, g: 0, b: 0 });
        assert_eq!(
            Rgb::from_hsl(120.0, 100.0, 50.0),
            Rgb { r: 0, g: 255, b: 0 }
        );
        assert_eq!(
            Rgb::from_hsl(240.0, 100.0, 50.0),
            Rgb { r: 0, g: 0, b: 255 }
        );
        assert_eq!(Rgb::from_hsl(0.0, 200.0, -10.0), Rgb { r: 0, g: 0, b: 0 });
    }

    #[test]
    fn palette_conversion_exposes_only_the_requested_tinty_slots() {
        let slots = parse_tinty_yaml_slots(include_str!("../tests/fixtures/dracula-base24.yaml"));
        let palette = Palette::from_tinty_slots(&slots).unwrap();
        let base16 = tinty_slots_from_palette(&palette, "base16").unwrap();
        let base24 = tinty_slots_from_palette(&palette, "base24").unwrap();

        assert_eq!(base16.len(), 16);
        assert!(!base16.contains_key("base10"));
        assert_eq!(base24.len(), 24);
        assert!(base24.contains_key("base17"));
        assert!(!base24.contains_key("foreground"));
        assert!(tinty_slots_from_palette(&palette, "base32").is_err());
    }

    #[test]
    fn extracts_an_image_palette_without_installing_a_tinty_scheme() {
        let path =
            std::env::temp_dir().join(format!("aspire-tinty-extract-{}.png", std::process::id()));
        let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([190, 60, 90, 255]));
        image.save(&path).unwrap();
        let options = TintyOptions {
            system: "base16".to_string(),
            variant: "dark".to_string(),
        };

        let palette = extract_tinty_palette_from_image(&path, &options).unwrap();

        assert!(palette.ansi.iter().all(Option::is_some));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn ghostty_theme_renders_background_foreground_and_all_ansi_slots() {
        let ansi = std::array::from_fn(|index| {
            Some(Rgb {
                r: index as u8,
                g: index as u8,
                b: index as u8,
            })
        });
        let palette = Palette {
            background: Rgb::from_hex("#000000").unwrap(),
            background_alt: Rgb::from_hex("#111111").unwrap(),
            foreground: Rgb::from_hex("#ffffff").unwrap(),
            selected: Rgb::from_hex("#444444").unwrap(),
            selectedtext: Rgb::from_hex("#000000").unwrap(),
            active: Rgb::from_hex("#444444").unwrap(),
            urgent: Rgb::from_hex("#ff0000").unwrap(),
            focus: Rgb::from_hex("#444444").unwrap(),
            ansi,
        };

        let rendered = render_ghostty_theme(&palette);

        assert!(rendered
            .starts_with("background = #000000\nforeground = #ffffff\ncursor-color = #040404\n\n"));
        assert!(rendered.contains("palette = 7=#070707\n"));
        assert_eq!(
            rendered
                .lines()
                .filter(|line| line.starts_with("palette = "))
                .count(),
            16
        );
        assert!(rendered.contains("palette = 15=#0f0f0f\n"));
    }

    #[test]
    fn neovim_template_outputs_follow_the_application_target() {
        assert!(template_enabled_for_targets("nvim-palette.lua", true));
        assert!(!template_enabled_for_targets("nvim-palette.lua", false));
        assert!(!template_enabled_for_targets("nvim-colorscheme.lua", false));
        assert!(template_enabled_for_targets("colors.rasi", false));
    }

    fn test_directory() -> PathBuf {
        std::env::temp_dir().join(format!("aspire-core-theme-test-{}", render_id()))
    }

    #[test]
    fn tinty_edits_only_user_copies_and_never_mutates_source_themes() {
        let home = test_directory();
        let source = home
            .join(".local/share/tinted-theming/tinty/custom-schemes/base16/aspire-example.yaml");
        std::fs::create_dir_all(source.parent().unwrap()).unwrap();
        let original = r##"system: "base16"
name: "Aspire example"
author: "Aspire"
variant: "dark"
palette:
  base00: "#112233"
  base01: "#223344"
"##;
        std::fs::write(&source, original).unwrap();

        assert!(edit_tinty_color_in(&home, "base16-aspire-example", "base00", "#abcdef").is_err());
        assert_eq!(std::fs::read_to_string(&source).unwrap(), original);

        let user_scheme = fork_tinty_scheme_in(&home, "base16-aspire-example", "my-theme").unwrap();
        assert_eq!(user_scheme, "base16-user-my-theme");
        let user_copy =
            home.join(".local/share/tinted-theming/tinty/custom-schemes/base16/user-my-theme.yaml");
        let copied = std::fs::read_to_string(&user_copy).unwrap();
        assert!(copied.contains("name: \"Loom user my theme\""));
        assert!(copied.contains("author: \"Loom user\""));
        assert_eq!(std::fs::read_to_string(&source).unwrap(), original);

        edit_tinty_color_in(&home, &user_scheme, "base00", "#abcdef").unwrap();
        assert!(std::fs::read_to_string(&user_copy)
            .unwrap()
            .contains("base00: \"#abcdef\""));
        assert_eq!(std::fs::read_to_string(&source).unwrap(), original);
        assert!(fork_tinty_scheme_in(&home, "base16-aspire-example", "my-theme").is_err());

        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn importing_tinty_scheme_creates_a_unique_validated_user_copy() {
        let home = test_directory();
        let yaml = r##"system: "base16"
name: "Source theme"
palette:
  base00: "#000000"
  base01: "#111111"
  base05: "#eeeeee"
  base08: "#ff0000"
  base0D: "#0000ff"
"##;

        let imported = import_tinty_scheme_in(&home, "My Imported theme", "base16", yaml).unwrap();
        assert_eq!(imported, "base16-user-my-imported-theme");
        let path = home.join(
            ".local/share/tinted-theming/tinty/custom-schemes/base16/user-my-imported-theme.yaml",
        );
        let contents = std::fs::read_to_string(path).unwrap();
        assert!(contents.contains("name: \"My Imported theme\""));
        assert!(contents.contains("author: \"Loom\""));
        assert!(import_tinty_scheme_in(&home, "My Imported theme", "base16", yaml).is_err());
        assert!(import_tinty_scheme_in(&home, "Invalid", "base32", yaml).is_err());

        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn renders_semantic_and_ansi_tokens() {
        let tokens = HashMap::from([
            ("bg".to_string(), "#112233".to_string()),
            ("color15".to_string(), "#aabbcc".to_string()),
        ]);
        assert_eq!(
            render_template("background=${bg}\nlast=${color15}\n", &tokens).unwrap(),
            "background=#112233\nlast=#aabbcc\n"
        );
    }

    #[test]
    fn reads_applied_rasi_palette_and_focus_override() {
        let palette = parse_palette_rasi(
            "* {\n\
             background: #101112FF;\n\
             background-alt: #202122FF;\n\
             foreground: #f0f1f2FF;\n\
             selected: #aabbccFF;\n\
             selectedtext: #010203FF;\n\
             active: #304050FF;\n\
             urgent: #d04050FF;\n\
             color4: #123456FF;\n\
             }\n",
            Some("#654321"),
        )
        .unwrap();
        assert_eq!(palette.background, Rgb::from_hex("#101112").unwrap());
        assert_eq!(palette.focus, Rgb::from_hex("#654321").unwrap());
        assert_eq!(palette.ansi[4], Some(Rgb::from_hex("#123456").unwrap()));
        assert_eq!(palette.ansi[3], None);
    }

    #[test]
    fn rejects_missing_and_malformed_tokens() {
        let tokens = HashMap::new();
        assert!(render_template("x=${unknown}", &tokens)
            .unwrap_err()
            .to_string()
            .contains("token no disponible"));
        assert!(render_template("x=${bg", &tokens)
            .unwrap_err()
            .to_string()
            .contains("sin llave de cierre"));
    }

    #[test]
    fn resolves_file_uri_css_imports_and_percent_encoded_paths() {
        assert_eq!(
            resolve_import_path(
                Path::new("/tmp/waybar"),
                "file:///tmp/theme%20engine/current/colors.css"
            ),
            Some(PathBuf::from("/tmp/theme engine/current/colors.css"))
        );
        assert_eq!(
            resolve_import_path(Path::new("/tmp/waybar"), "colors.css"),
            Some(PathBuf::from("/tmp/waybar/colors.css"))
        );
        assert_eq!(
            resolve_import_path(Path::new("/tmp/waybar"), "file://host/colors.css"),
            None
        );
    }

    #[test]
    fn configured_mango_and_waybar_targets_prevent_duplicate_fallbacks() {
        let targets = toml::from_str::<HashMap<String, TargetCfg>>(
            "[mango]\ncommand = \"mmsg dispatch reload_config\"\n\
             [waybar]\nsignal = \"SIGUSR2\"\nprocess = \"waybar\"\n",
        )
        .unwrap();
        assert!(mango_target_handled(&targets));
        assert!(waybar_target_handled(&targets));

        let no_targets = HashMap::new();
        assert!(!mango_target_handled(&no_targets));
        assert!(!waybar_target_handled(&no_targets));
    }

    #[test]
    fn foot_tinty_colors_dark_ini_usa_mapeo_kitty() {
        let text = std::fs::read_to_string("tests/fixtures/dracula-base24.yaml").unwrap();
        let slots = parse_tinty_yaml_slots(&text);
        let base24 = slots.contains_key("base12");
        let slot = |idx: u8| -> String {
            let key = match idx {
                0 => "base00",
                1 => "base08",
                9 => {
                    if base24 {
                        "base12"
                    } else {
                        "base08"
                    }
                }
                2 => "base0b",
                10 => {
                    if base24 {
                        "base14"
                    } else {
                        "base0b"
                    }
                }
                3 => "base0a",
                11 => {
                    if base24 {
                        "base13"
                    } else {
                        "base0a"
                    }
                }
                4 => "base0d",
                12 => {
                    if base24 {
                        "base16"
                    } else {
                        "base0d"
                    }
                }
                5 => "base0e",
                13 => {
                    if base24 {
                        "base17"
                    } else {
                        "base0e"
                    }
                }
                6 => "base0c",
                14 => {
                    if base24 {
                        "base15"
                    } else {
                        "base0c"
                    }
                }
                7 => "base05",
                8 => "base03",
                15 => "base07",
                _ => "base00",
            };
            slots.get(key).cloned().unwrap_or_default()
        };
        let out = foot_colors_dark_ini(&slot(0), &slot(7), &slot);
        let expected = format!(
            "[colors-dark]\nforeground={}\nbackground={}\nregular0={}\nregular1={}\nregular2={}\nregular3={}\nregular4={}\nregular5={}\nregular6={}\nregular7={}\nbright0={}\nbright1={}\nbright2={}\nbright3={}\nbright4={}\nbright5={}\nbright6={}\nbright7={}\n",
            slot(7),
            slot(0),
            slot(0),
            slot(1),
            slot(2),
            slot(3),
            slot(4),
            slot(5),
            slot(6),
            slot(7),
            slot(8),
            slot(9),
            slot(10),
            slot(11),
            slot(12),
            slot(13),
            slot(14),
            slot(15),
        );
        assert_eq!(out, expected);
        assert!(out.starts_with("[colors-dark]\n"));
        assert!(!out.contains('#'));
        // claves presentes en orden regular0..7 y bright0..7
        assert!(out.contains("regular7="));
        assert!(out.contains("bright7="));
    }

    #[test]
    fn mango_focused_border_uses_tinty_accent_not_base04_or_urgent() {
        let text = std::fs::read_to_string("tests/fixtures/dracula-base24.yaml").unwrap();
        let slots = parse_tinty_yaml_slots(&text);
        let palette = Palette::from_tinty_slots(&slots).unwrap();
        let values = mango_color_values(&palette)
            .into_iter()
            .collect::<HashMap<_, _>>();

        assert_eq!(palette.selected, Rgb::from_hex("#bd93f9").unwrap());
        assert_eq!(values["focus_color"], 0xbd93f9ff);
        assert_eq!(values["urgent_color"], 0xff5555ff);
        assert_ne!(values["focus_color"], values["urgent_color"]);
    }

    #[test]
    fn mango_focused_border_uses_tinty_theme_focus() {
        let palette = Palette {
            background: Rgb::from_hex("#282a36").unwrap(),
            background_alt: Rgb::from_hex("#21222c").unwrap(),
            foreground: Rgb::from_hex("#f8f8f2").unwrap(),
            selected: Rgb::from_hex("#bd93f9").unwrap(),
            selectedtext: Rgb::from_hex("#000000").unwrap(),
            active: Rgb::from_hex("#f8f8f2").unwrap(),
            urgent: Rgb::from_hex("#ff5555").unwrap(),
            focus: Rgb::from_hex("#bd93f9").unwrap(),
            ansi: [None; 16],
        };
        let values = mango_color_values(&palette)
            .into_iter()
            .collect::<HashMap<_, _>>();

        assert_eq!(values["focus_color"], 0xbd93f9ff);
        assert_eq!(values["maximized_screen_color"], 0xbd93f9ff);
        assert_eq!(values["urgent_color"], 0xff5555ff);
        assert_ne!(values["focus_color"], values["urgent_color"]);
    }

    fn write_colors_toml(dir: &Path, body: &str) -> PathBuf {
        let _ = std::fs::create_dir_all(dir);
        let path = dir.join("colors.toml");
        std::fs::write(&path, body).unwrap();
        path
    }

    #[test]
    fn colors_toml_focus_overrides_selected() {
        let dir = test_directory();
        let path = write_colors_toml(
            &dir,
            "background = \"#191724\"\n\
             background_alt = \"#1f1d2e\"\n\
             foreground = \"#e0def4\"\n\
             selected = \"#908caa\"\n\
             selectedtext = \"#191724\"\n\
             active = \"#c4a7e7\"\n\
             urgent = \"#eb6f92\"\n\
             focus = \"#a7c080\"\n",
        );
        let palette = palette_from_colors_toml(&path).unwrap();
        assert_eq!(palette.focus, Rgb::from_hex("#a7c080").unwrap());
        assert_eq!(palette.selected, Rgb::from_hex("#908caa").unwrap());
        let values = mango_color_values(&palette)
            .into_iter()
            .collect::<HashMap<_, _>>();
        assert_eq!(values["focus_color"], 0xa7c080ff);
        assert_eq!(values["maximized_screen_color"], 0xa7c080ff);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn colors_toml_focus_falls_back_to_selected() {
        let dir = test_directory();
        let path = write_colors_toml(
            &dir,
            "background = \"#191724\"\n\
             background_alt = \"#1f1d2e\"\n\
             foreground = \"#e0def4\"\n\
             selected = \"#908caa\"\n\
             selectedtext = \"#191724\"\n\
             active = \"#c4a7e7\"\n\
             urgent = \"#eb6f92\"\n",
        );
        let palette = palette_from_colors_toml(&path).unwrap();
        assert_eq!(palette.focus, Rgb::from_hex("#908caa").unwrap());
        let values = mango_color_values(&palette)
            .into_iter()
            .collect::<HashMap<_, _>>();
        assert_eq!(values["focus_color"], 0x908caaff);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn base24_dracula_canonical_colors() {
        let path = "tests/fixtures/dracula-base24.yaml".to_string();
        let text = std::fs::read_to_string(path).unwrap();
        let slots = parse_tinty_yaml_slots(&text);
        let p = Palette::from_tinty_slots(&slots).unwrap();
        assert_eq!(p.background, Rgb::from_hex("#282a36").unwrap());
        assert_eq!(p.background_alt, Rgb::from_hex("#21222c").unwrap());
        assert_eq!(p.foreground, Rgb::from_hex("#f8f8f2").unwrap());
        assert_eq!(p.selected, Rgb::from_hex("#bd93f9").unwrap());
        assert_eq!(p.active, Rgb::from_hex("#f8f8f2").unwrap());
        assert_eq!(p.urgent, Rgb::from_hex("#ff5555").unwrap());
    }

    #[test]
    fn base16_dracula_canonical_colors() {
        // Use base16 dracula if available; otherwise skip gracefully.
        let path = "tests/fixtures/dracula-base16.yaml".to_string();
        if !std::path::Path::new(&path).is_file() {
            return;
        }
        let text = std::fs::read_to_string(path).unwrap();
        let slots = parse_tinty_yaml_slots(&text);
        let p = Palette::from_tinty_slots(&slots).unwrap();
        assert_eq!(p.background_alt, Rgb::from_hex("#21222c").unwrap());
        assert_eq!(p.selected, Rgb::from_hex("#bd93f9").unwrap());
        assert_eq!(p.urgent, Rgb::from_hex("#ff5555").unwrap());
    }

    #[test]
    fn parses_custom_tinty_yaml_as_data() {
        let slots = parse_tinty_yaml_slots(
            "system: base16\npalette:\n  base00: '#112233'\n  base0F: aabbcc\n  base17: '#778899' # comment\n",
        );
        assert_eq!(slots.get("base00").map(String::as_str), Some("112233"));
        assert_eq!(slots.get("base0f").map(String::as_str), Some("aabbcc"));
        assert_eq!(slots.get("base17").map(String::as_str), Some("778899"));
        assert!(!slots.contains_key("base16"));
    }

    #[test]
    fn swaps_current_atomically_and_preserves_old_on_render_error() {
        let root = test_directory();
        let templates = root.join("templates");
        std::fs::create_dir_all(&templates).unwrap();
        std::fs::write(templates.join("rofi.rasi.tpl"), "background: ${bg};\n").unwrap();
        let first_tokens = HashMap::from([("bg".to_string(), "#112233".to_string())]);

        let current =
            render_templates_in(&root, std::slice::from_ref(&templates), &first_tokens).unwrap();
        let previous = std::fs::read_link(&current).unwrap();
        assert_eq!(
            std::fs::read_to_string(current.join("rofi.rasi")).unwrap(),
            "background: #112233;\n"
        );

        let missing_tokens = HashMap::new();
        assert!(
            render_templates_in(&root, std::slice::from_ref(&templates), &missing_tokens).is_err()
        );
        assert_eq!(std::fs::read_link(&current).unwrap(), previous);

        let next_tokens = HashMap::from([("bg".to_string(), "#445566".to_string())]);
        render_templates_in(&root, std::slice::from_ref(&templates), &next_tokens).unwrap();
        assert_eq!(
            std::fs::read_to_string(current.join("rofi.rasi")).unwrap(),
            "background: #445566;\n"
        );
        assert!(!previous.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn deferred_render_rollback_restores_previous_render() {
        let root = test_directory();
        let templates = root.join("templates");
        std::fs::create_dir_all(&templates).unwrap();
        std::fs::write(templates.join("rofi.rasi.tpl"), "background: ${bg};\n").unwrap();

        let first_tokens = HashMap::from([("bg".to_string(), "#112233".to_string())]);
        let current =
            render_templates_in(&root, std::slice::from_ref(&templates), &first_tokens).unwrap();
        let previous = std::fs::read_link(&current).unwrap();

        let next_tokens = HashMap::from([("bg".to_string(), "#445566".to_string())]);
        let journal = render_templates_in_journal_with_targets(
            &root,
            std::slice::from_ref(&templates),
            &next_tokens,
            false,
            None,
        )
        .unwrap();
        let new_target = std::fs::read_link(&current).unwrap();
        assert_ne!(previous, new_target);
        assert_eq!(
            std::fs::read_to_string(current.join("rofi.rasi")).unwrap(),
            "background: #445566;\n"
        );

        journal.rollback().unwrap();
        assert_eq!(std::fs::read_link(&current).unwrap(), previous);
        assert!(!new_target.exists());
        assert_eq!(
            std::fs::read_to_string(current.join("rofi.rasi")).unwrap(),
            "background: #112233;\n"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// Recarga Waybar con SIGUSR2 tras validar que los @import del style.css activo
/// se resuelven a archivos existentes. Si algún import falta, no recarga.
#[cfg(test)]
fn resolve_import_path(base: &Path, url: &str) -> Option<PathBuf> {
    if let Some(path) = url.strip_prefix("file://") {
        if !path.starts_with('/') {
            return None;
        }
        return percent_decode_path(path).map(PathBuf::from);
    }
    Some(base.join(url))
}

#[cfg(test)]
fn percent_decode_path(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let high = *bytes.get(index + 1)?;
            let low = *bytes.get(index + 2)?;
            decoded.push((hex_digit(high)? << 4) | hex_digit(low)?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

#[cfg(test)]
fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// tinty
// ---------------------------------------------------------------------------

fn tinty_scripts_dir() -> Result<PathBuf> {
    Ok(home()?.join(".local/share/tinted-theming/tinty/repos/tinted-shell/scripts"))
}

fn tinty_custom_scheme_path(scheme: &str) -> Result<Option<PathBuf>> {
    Ok(tinty_custom_scheme_path_in(&home()?, scheme))
}

fn tinty_custom_scheme_path_in(home: &Path, scheme: &str) -> Option<PathBuf> {
    let Some((system @ ("base16" | "base24"), slug)) = scheme.split_once('-') else {
        return None;
    };
    let path = home
        .join(".local/share/tinted-theming/tinty/custom-schemes")
        .join(system)
        .join(format!("{slug}.yaml"));
    path.is_file().then_some(path)
}

fn tinty_yaml_source_path(home: &Path, scheme: &str) -> Result<PathBuf> {
    let (system, slug) = scheme
        .split_once('-')
        .filter(|(system, slug)| matches!(*system, "base16" | "base24") && !slug.is_empty())
        .with_context(|| format!("esquema tinty no válido: {scheme}"))?;
    if let Some(path) = tinty_custom_scheme_path_in(home, scheme) {
        return Ok(path);
    }
    let root = home
        .join(".local/share/tinted-theming/tinty/scheme-repos/schemes")
        .join(system);
    for extension in ["yaml", "yml"] {
        let path = root.join(format!("{slug}.{extension}"));
        if path.is_file() {
            return Ok(path);
        }
    }
    bail!("no se encontró el archivo YAML del esquema {scheme}")
}

fn clean_tinty_value(value: &str) -> String {
    let value = value.trim();
    let value = if let Some(rest) = value.strip_prefix('"') {
        rest.split('"').next().unwrap_or(rest)
    } else {
        value.split_whitespace().next().unwrap_or(value)
    };
    value.trim_start_matches('#').replace('/', "")
}

/// Parsea `color00="27/2e/33"` y referencias `$color01` de los scripts de
/// tinted-shell.
fn parse_tinty_slots(text: &str) -> HashMap<u8, String> {
    let mut raw: HashMap<u8, String> = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("color") else {
            continue;
        };
        let Some((key, value)) = rest.split_once('=') else {
            continue;
        };
        let Ok(idx) = key.trim().parse::<u8>() else {
            continue;
        };
        raw.insert(idx, clean_tinty_value(value));
    }

    fn resolve(idx: u8, raw: &HashMap<u8, String>, depth: u8) -> Option<String> {
        if depth > 6 {
            return None;
        }
        let value = raw.get(&idx)?;
        if let Some(reference) = value.strip_prefix('$') {
            let reference = reference.trim_start_matches('{').trim_end_matches('}');
            let target = reference.strip_prefix("color")?.parse::<u8>().ok()?;
            resolve(target, raw, depth + 1)
        } else {
            Some(value.clone())
        }
    }

    raw.keys()
        .filter_map(|idx| resolve(*idx, &raw, 0).map(|value| (*idx, value)))
        .collect()
}

pub fn parse_tinty_yaml_slots(text: &str) -> HashMap<String, String> {
    let mut slots = HashMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, raw_value)) = trimmed.split_once(':') else {
            continue;
        };
        let key = key.trim().to_lowercase();
        let Some(suffix) = key.strip_prefix("base") else {
            continue;
        };
        if suffix.len() != 2 {
            continue;
        }
        let valid = (suffix.starts_with('0') && suffix.chars().nth(1).unwrap().is_ascii_hexdigit())
            || (suffix.starts_with('1') && "01234567".contains(suffix.chars().nth(1).unwrap()));
        if !valid {
            continue;
        }
        let value = raw_value.trim();
        let value = if value.starts_with('"') || value.starts_with('\'') {
            let quote = value.chars().next().unwrap();
            value[1..].split(quote).next().unwrap_or("")
        } else {
            value.split_whitespace().next().unwrap_or("")
        };
        let value = value.trim().trim_start_matches('#');
        if value.len() != 6 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        slots.insert(key, value.to_lowercase());
    }
    slots
}

fn foot_colors_dark_ini(background: &str, foreground: &str, slot: &dyn Fn(u8) -> String) -> String {
    let mut out = String::from("[colors-dark]\n");
    out.push_str(&format!(
        "foreground={foreground}\nbackground={background}\n"
    ));
    for i in 0..8u8 {
        out.push_str(&format!("regular{i}={}\n", slot(i)));
    }
    for i in 0..8u8 {
        out.push_str(&format!("bright{i}={}\n", slot(8 + i)));
    }
    out
}

fn stderr_tail(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(3)..].join(" | ")
}

/// Extrae la paleta del wallpaper y aplica plantillas + componentes.
#[derive(serde::Deserialize, Default)]
struct ColorsTomlFile {
    #[serde(default)]
    background: String,
    #[serde(default)]
    background_alt: String,
    #[serde(default)]
    foreground: String,
    #[serde(default)]
    selected: String,
    #[serde(default)]
    selectedtext: String,
    #[serde(default)]
    active: String,
    #[serde(default)]
    urgent: String,
    #[serde(default)]
    focus: Option<String>,
    #[serde(default)]
    ansi: std::collections::HashMap<String, String>,
}

/// Lee una paleta explícita desde `colors.toml` del paquete de tema.
pub fn palette_from_colors_toml(path: &Path) -> Result<Palette> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("no se pudo leer {}", path.display()))?;
    let ct: ColorsTomlFile = toml::from_str(&text)
        .with_context(|| format!("colors.toml inválido: {}", path.display()))?;
    let mut ansi = [None; 16];
    for (k, v) in &ct.ansi {
        if let Some(idx) = k
            .strip_prefix("color")
            .and_then(|s| s.trim().parse::<usize>().ok())
        {
            if idx < 16 {
                ansi[idx] = Rgb::from_hex(v);
            }
        }
    }
    let selected = Rgb::from_hex(&ct.selected).context("selected inválido")?;
    // `focus` es opcional: si falta, cae a `selected` (comportamiento previo).
    let focus = ct
        .focus
        .as_deref()
        .map(|v| Rgb::from_hex(v).context("focus inválido"))
        .transpose()?
        .unwrap_or(selected);
    Ok(Palette {
        background: Rgb::from_hex(&ct.background).context("background inválido")?,
        background_alt: Rgb::from_hex(&ct.background_alt).context("background_alt inválido")?,
        foreground: Rgb::from_hex(&ct.foreground).context("foreground inválido")?,
        selected,
        selectedtext: Rgb::from_hex(&ct.selectedtext).unwrap_or(Rgb { r: 0, g: 0, b: 0 }),
        active: Rgb::from_hex(&ct.active).context("active inválido")?,
        urgent: Rgb::from_hex(&ct.urgent).context("urgent inválido")?,
        focus,
        ansi: std::array::from_fn(|i| ansi[i]),
    })
}

/// Escribe los archivos de terminales a partir de la paleta (ansi color0..color15).
pub fn write_tinty_terminals_from_palette(palette: &Palette) -> Result<()> {
    let dir = config_dir()?;
    let targets = crate::color_settings::ColorSettings::load()?.applications;
    let slot = |idx: u8| -> String {
        palette
            .ansi
            .get(idx as usize)
            .and_then(|c| c.map(|x| x.hex()))
            .unwrap_or_default()
    };
    let kitty_dir = dir.join("kitty");
    if targets.kitty && kitty_dir.is_dir() {
        let mut out = format!(
            "background #{}\nforeground #{}\ncursor #{}\n\nwindow_border_width 1\nactive_border_color #{}\ninactive_border_color #{}\n\n",
            palette.background.hex(),
            palette.foreground.hex(),
            slot(4),
            palette.selected.hex(),
            palette.background_alt.hex()
        );
        for i in 0..16u8 {
            out.push_str(&format!("color{i} #{}\n", slot(i)));
        }
        std::fs::write(kitty_dir.join("theme.conf"), out)
            .context("no se pudo escribir kitty/theme.conf")?;
    }
    let alacritty_dir = dir.join("alacritty");
    if targets.alacritty && alacritty_dir.is_dir() {
        let names = [
            "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
        ];
        let mut out = format!(
            "[colors.primary]\nbackground = '#{}'\nforeground = '#{}'\n\n[colors.cursor]\ncursor = '#{}'\n\n[colors.normal]\n",
            palette.background.hex(),
            palette.foreground.hex(),
            slot(4)
        );
        for (i, name) in names.iter().enumerate() {
            out.push_str(&format!("{name} = '#{}'\n", slot(i as u8)));
        }
        out.push_str("\n[colors.bright]\n");
        for (i, name) in names.iter().enumerate() {
            out.push_str(&format!("{name} = '#{}'\n", slot(i as u8 + 8)));
        }
        std::fs::write(alacritty_dir.join("colors.toml"), out)
            .context("no se pudo escribir alacritty/colors.toml")?;
    }
    let foot_dir = dir.join("foot");
    if targets.foot && foot_dir.is_dir() {
        std::fs::write(
            foot_dir.join("colors-dark.ini"),
            foot_colors_dark_ini(&palette.background.hex(), &palette.foreground.hex(), &slot),
        )
        .context("no se pudo escribir foot/colors-dark.ini")?;
    }
    let ghostty_dir = dir.join("ghostty");
    if targets.ghostty && ghostty_dir.join("config").is_file() {
        let themes_dir = ghostty_dir.join("themes");
        std::fs::create_dir_all(&themes_dir)
            .with_context(|| format!("no se pudo crear {}", themes_dir.display()))?;
        std::fs::write(themes_dir.join("aspire"), render_ghostty_theme(palette))
            .context("no se pudo escribir ghostty/themes/aspire")?;
    }
    Ok(())
}

fn render_ghostty_theme(palette: &Palette) -> String {
    let slot = |index: usize| palette.ansi[index].unwrap_or(palette.foreground).hex();
    let mut output = format!(
        "background = #{}\nforeground = #{}\ncursor-color = #{}\n\n",
        palette.background.hex(),
        palette.foreground.hex(),
        slot(4)
    );
    for index in 0..16 {
        output.push_str(&format!("palette = {index}=#{}\n", slot(index)));
    }
    output
}

/// Aplica una paleta de forma transaccional: escribe todos los archivos,
/// renderiza plantillas y recarga una sola vez. Si algo falla, restaura el
/// snapshot y recarga con la paleta anterior.
fn apply_palette_transaction(
    palette: &Palette,
    engine: Engine,
    scheme: Option<&str>,
) -> Result<()> {
    let config = config_dir()?;
    let home_config = home()?.join(".config");
    let state_dir = crate::state::state_dir()?;
    let publication_lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(state_dir.join("palette.lock"))?;
    publication_lock
        .lock()
        .context("no se pudo bloquear la publicación de Aspire")?;
    let mut transaction = crate::transaction::Transaction::new();
    for path in [
        config.join("theme-engine/colors.rasi"),
        config.join("theme-engine/colors.css"),
        config.join("wob/wob.ini"),
        config.join("kitty/theme.conf"),
        config.join("alacritty/colors.toml"),
        config.join("foot/colors-dark.ini"),
        config.join("ghostty/themes/aspire"),
        config.join("mako/config"),
        config.join("favnyr/config.toml"),
        home_config.join("zed/settings.json"),
        home_config.join("Code/User/settings.json"),
        crate::mango_config::active_path()?,
        state_dir.join("active"),
        state_dir.join("tinty-theme"),
    ]
    .into_iter()
    .chain(dirs::data_dir().map(|dir| dir.join("favnyr/themes/aspire-core.toml")))
    {
        if let Ok(target) = std::fs::read_link(&path) {
            let target = path.parent().unwrap_or_else(|| Path::new(".")).join(target);
            transaction.snapshot_file(target.canonicalize().unwrap_or(target))?;
        }
        transaction.snapshot_file(path)?;
    }
    let result = (|| -> Result<()> {
        set_active_engine(engine)?;
        // El esquema activo determina qué plantillas se renderizan.
        if let Some(scheme) = scheme {
            save_tinty_scheme(scheme)?;
        }
        palette.write_files(engine)?;
        write_tinty_terminals_from_palette(palette)?;
        crate::mango_config::apply_colors(&mango_configured_colors(palette)?)?;
        palette.apply_mako()?;
        if let Some(journal) = render_templates_deferred(&palette.template_tokens())? {
            transaction.attach_render(journal);
        }
        crate::editor_targets::apply(palette)
    })();
    if let Err(error) = result {
        return match transaction.rollback() {
            Ok(()) => Err(error),
            Err(rollback) => {
                Err(error.context(format!("falló la restauración de Aspire: {rollback}")))
            }
        };
    }
    transaction.commit();
    crate::reload::reload_all(&crate::reload::Ctx {
        palette: Some(palette),
    });
    Ok(())
}

// ---------------------------------------------------------------------------
// API pública
// ---------------------------------------------------------------------------

/// Extrae una paleta sin instalar un esquema Tinty.
/// Si Tinty está disponible, utiliza su salida YAML; si no, usa el extractor local.
pub fn extract_tinty_palette_from_image(image: &Path, options: &TintyOptions) -> Result<Palette> {
    options.validate()?;
    if !image.is_file() {
        bail!("la imagen no existe: {}", image.display());
    }

    let (input, temporary) = image_with_extension(image)?;
    let output = Command::new("tinty")
        .args(["generate-scheme"])
        .arg(&input)
        .arg("--system")
        .arg(&options.system)
        .arg("--variant")
        .arg(&options.variant)
        .stdin(Stdio::null())
        .output();
    let result = match output {
        Ok(output) if output.status.success() => {
            let yaml = String::from_utf8_lossy(&output.stdout);
            let slots = parse_tinty_yaml_slots(&yaml);
            Palette::from_tinty_slots(&slots)
                .context("Tinty no devolvió una paleta Base16/Base24 completa")
        }
        Ok(output) => Err(anyhow::anyhow!(
            "tinty generate-scheme falló: {}",
            stderr_tail(&output.stderr)
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            crate::native_colors::from_image(image, options)
                .context("Tinty no está instalado y falló el generador local")
        }
        Err(error) => Err(error).context("no se pudo iniciar Tinty"),
    };
    if temporary {
        std::fs::remove_file(&input).with_context(|| {
            format!("no se pudo eliminar la imagen temporal {}", input.display())
        })?;
    }
    result
}

/// Aplica una paleta efímera sin crear ni cambiar el esquema activo de Tinty.
pub fn apply_tinty_palette(palette: &Palette) -> Result<Palette> {
    let mut palette = palette.clone();
    crate::color_settings::ColorSettings::load()?.apply_overrides(&mut palette)?;
    apply_palette_transaction(&palette, Engine::Tinty, None)?;
    Ok(palette)
}

/// Aplica un esquema tinty ya existente (`base16-…` / `base24-…`).
pub fn apply_tinty_scheme(scheme: &str) -> Result<Palette> {
    if !valid_tinty_scheme_name(scheme) {
        bail!("nombre de esquema tinty no válido: {scheme}");
    }
    let slots = if let Some(path) = tinty_custom_scheme_path(scheme)? {
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("no se pudo leer el esquema {}", path.display()))?;
        parse_tinty_yaml_slots(&text)
    } else {
        // Preferir el YAML del repositorio de tinty (baseXX por clave).
        let (system, name) = scheme.split_once('-').unwrap_or(("base24", scheme));
        let repo_path = home()?
            .join(".local/share/tinted-theming/tinty/scheme-repos/schemes")
            .join(system)
            .join(format!("{name}.yaml"));
        if repo_path.is_file() {
            let text = std::fs::read_to_string(&repo_path)
                .with_context(|| format!("no se pudo leer el esquema {}", repo_path.display()))?;
            parse_tinty_yaml_slots(&text)
        } else {
            let script = tinty_scripts_dir()?.join(format!("{scheme}.sh"));
            let text = std::fs::read_to_string(&script).with_context(|| {
                format!(
                    "no encontré el archivo de datos del esquema {} ({})",
                    scheme,
                    script.display()
                )
            })?;
            // Convertir colorXX del script a claves baseXX.
            let raw = parse_tinty_slots(&text);
            let mut slots = HashMap::new();
            let mapping = [
                (0u8, "base00"),
                (1, "base08"),
                (2, "base0b"),
                (3, "base0a"),
                (4, "base0d"),
                (5, "base0e"),
                (6, "base0c"),
                (7, "base05"),
                (8, "base03"),
                (15, "base07"),
                (16, "base09"),
                (17, "base0f"),
                (9, "base12"),
                (10, "base14"),
                (11, "base13"),
                (12, "base16"),
                (13, "base17"),
                (14, "base15"),
            ];
            for (idx, key) in mapping {
                if let Some(v) = raw.get(&idx) {
                    slots.insert(key.to_string(), v.clone());
                }
            }
            // Fallbacks para claves que el script no aporta.
            if !slots.contains_key("base01") {
                if let Some(v) = slots.get("base00") {
                    slots.insert("base01".to_string(), v.clone());
                }
            }
            if !slots.contains_key("base04") {
                if let Some(v) = slots.get("base05") {
                    slots.insert("base04".to_string(), v.clone());
                }
            }
            if !slots.contains_key("base02") {
                if let Some(v) = slots.get("base01") {
                    slots.insert("base02".to_string(), v.clone());
                }
            }
            if !slots.contains_key("base06") {
                if let Some(v) = slots.get("base05") {
                    slots.insert("base06".to_string(), v.clone());
                }
            }
            slots
        }
    };
    let mut palette = Palette::from_tinty_slots(&slots)
        .with_context(|| format!("no se pudieron leer los colores de {scheme}"))?;
    crate::color_settings::ColorSettings::load()?.apply_overrides(&mut palette)?;
    apply_palette_transaction(&palette, Engine::Tinty, Some(scheme))?;
    Ok(palette)
}

fn valid_tinty_scheme_name(scheme: &str) -> bool {
    !scheme.is_empty()
        && scheme
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

pub fn edit_tinty_color(scheme: &str, slot: &str, value: &str) -> Result<PathBuf> {
    edit_tinty_color_in(&home()?, scheme, slot, value)
}

fn edit_tinty_color_in(home: &Path, scheme: &str, slot: &str, value: &str) -> Result<PathBuf> {
    if !valid_tinty_scheme_name(scheme) {
        bail!("nombre de esquema tinty no válido: {scheme}");
    }
    let (system, slug) = scheme
        .split_once('-')
        .filter(|(system, slug)| matches!(*system, "base16" | "base24") && !slug.is_empty())
        .with_context(|| format!("esquema tinty no válido: {scheme}"))?;
    if !slug.starts_with("user-") {
        bail!("el esquema {scheme} pertenece a su fuente; crea primero una copia de usuario");
    }
    let slot_number = slot
        .strip_prefix("base")
        .filter(|suffix| suffix.len() == 2 && suffix.is_ascii())
        .and_then(|suffix| u8::from_str_radix(suffix, 16).ok())
        .filter(|number| *number <= 0x17)
        .with_context(|| format!("slot Tinty no válido: {slot} (base00..base17)"))?;
    let _ = slot_number;
    let color = Rgb::from_hex(value).context("color inválido; usa #RRGGBB")?;
    let source = tinty_custom_scheme_path_in(home, scheme)
        .with_context(|| format!("no se encontró el tema de usuario {scheme}"))?;
    let text = std::fs::read_to_string(&source)
        .with_context(|| format!("no se pudo leer el esquema {}", source.display()))?;
    let updated = replace_tinty_yaml_color(&text, slot, color)?;
    let destination = home
        .join(".local/share/tinted-theming/tinty/custom-schemes")
        .join(system)
        .join(format!("{slug}.yaml"));
    std::fs::create_dir_all(destination.parent().unwrap()).with_context(|| {
        format!(
            "no se pudo crear {}",
            destination.parent().unwrap().display()
        )
    })?;
    let temp = destination.with_extension(format!(
        "yaml.tmp-{}-{}",
        std::process::id(),
        RENDER_ID.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&temp, updated)
        .with_context(|| format!("no se pudo escribir {}", temp.display()))?;
    std::fs::rename(&temp, &destination)
        .with_context(|| format!("no se pudo guardar {}", destination.display()))?;
    Ok(destination)
}

pub fn fork_tinty_scheme(source: &str, user_slug: &str) -> Result<String> {
    fork_tinty_scheme_in(&home()?, source, user_slug)
}

pub fn tinty_scheme_yaml(scheme: &str) -> Result<String> {
    if !valid_tinty_scheme_name(scheme) {
        bail!("nombre de esquema tinty no válido: {scheme}");
    }
    let path = tinty_yaml_source_path(&home()?, scheme)?;
    std::fs::read_to_string(&path)
        .with_context(|| format!("no se pudo leer el esquema {}", path.display()))
}

pub fn import_tinty_scheme(name: &str, system: &str, yaml: &str) -> Result<String> {
    import_tinty_scheme_in(&home()?, name, system, yaml)
}

fn import_tinty_scheme_in(home: &Path, name: &str, system: &str, yaml: &str) -> Result<String> {
    if !matches!(system, "base16" | "base24") {
        bail!("sistema Tinty inválido: {system} (base16|base24)");
    }
    let slots = parse_tinty_yaml_slots(yaml);
    Palette::from_tinty_slots(&slots)
        .context("el archivo no contiene un esquema Base16/Base24 válido")?;

    let slug = sanitize_slug(name);
    let slug = slug.chars().take(40).collect::<String>();
    if slug.is_empty() {
        bail!("el tema necesita un nombre con letras o números");
    }
    let display_name = name.trim();
    let imported = set_tinty_yaml_scalar(
        &set_tinty_yaml_scalar(yaml, "name", display_name),
        "author",
        "Loom",
    );
    let id = format!("{system}-user-{slug}");
    let directory = home
        .join(".local/share/tinted-theming/tinty/custom-schemes")
        .join(system);
    std::fs::create_dir_all(&directory)
        .with_context(|| format!("no se pudo crear {}", directory.display()))?;
    let destination = directory.join(format!("user-{slug}.yaml"));
    let temporary = destination.with_extension(format!(
        "yaml.tmp-{}-{}",
        std::process::id(),
        RENDER_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .with_context(|| format!("no se pudo preparar {}", temporary.display()))?;
    let result: Result<()> = (|| {
        file.write_all(imported.as_bytes())
            .with_context(|| format!("no se pudo escribir {}", temporary.display()))?;
        file.sync_all()
            .with_context(|| format!("no se pudo sincronizar {}", temporary.display()))?;
        std::fs::hard_link(&temporary, &destination).with_context(|| {
            if destination.exists() {
                format!("ya existe el tema de usuario {id}; elige otro nombre")
            } else {
                format!("no se pudo crear {}", destination.display())
            }
        })?;
        Ok(())
    })();
    drop(file);
    let cleanup = std::fs::remove_file(&temporary)
        .with_context(|| format!("no se pudo limpiar {}", temporary.display()));
    match result {
        Ok(()) => {
            cleanup?;
            Ok(id)
        }
        Err(error) => match cleanup {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(error.context(cleanup_error.to_string())),
        },
    }
}

fn fork_tinty_scheme_in(home: &Path, source: &str, user_slug: &str) -> Result<String> {
    if !valid_tinty_scheme_name(source) {
        bail!("nombre de esquema tinty no válido: {source}");
    }
    if user_slug.trim().is_empty()
        || !user_slug
            .chars()
            .any(|character| character.is_ascii_alphanumeric())
        || !user_slug.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | ' ')
        })
    {
        bail!("nombre de tema de usuario inválido: usa letras, números, espacios, guiones o _");
    }
    let (system, _) = source
        .split_once('-')
        .filter(|(system, slug)| matches!(*system, "base16" | "base24") && !slug.is_empty())
        .with_context(|| format!("esquema tinty no válido: {source}"))?;
    let normalized_slug = sanitize_slug(user_slug);
    let user_slug = normalized_slug.chars().take(40).collect::<String>();
    let user_id = format!("{system}-user-{user_slug}");
    let source_path = tinty_yaml_source_path(home, source)?;
    let source_text = std::fs::read_to_string(&source_path)
        .with_context(|| format!("no se pudo leer el esquema {}", source_path.display()))?;
    if parse_tinty_yaml_slots(&source_text).is_empty() {
        bail!("el esquema {source} no contiene una paleta Base16/Base24 válida");
    }
    let display_name = format!(
        "Loom user {}",
        user_slug.replace('-', " ").replace('_', " ")
    );
    let user_text = set_tinty_yaml_scalar(
        &set_tinty_yaml_scalar(&source_text, "name", &display_name),
        "author",
        "Loom user",
    );
    let destination = home
        .join(".local/share/tinted-theming/tinty/custom-schemes")
        .join(system)
        .join(format!("user-{user_slug}.yaml"));
    let parent = destination
        .parent()
        .context("ruta de esquema sin directorio")?;
    std::fs::create_dir_all(parent)
        .with_context(|| format!("no se pudo crear {}", parent.display()))?;
    let temporary = destination.with_extension(format!(
        "yaml.tmp-{}-{}",
        std::process::id(),
        RENDER_ID.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&temporary, user_text)
        .with_context(|| format!("no se pudo preparar {}", temporary.display()))?;
    let link_result = std::fs::hard_link(&temporary, &destination);
    let remove_result = std::fs::remove_file(&temporary);
    if let Err(error) = link_result {
        let _ = remove_result;
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            bail!("ya existe el tema de usuario {user_id}; elige otro nombre");
        }
        return Err(error).with_context(|| format!("no se pudo crear {}", destination.display()));
    }
    remove_result.with_context(|| format!("no se pudo limpiar {}", temporary.display()))?;
    Ok(user_id)
}

fn set_tinty_yaml_scalar(text: &str, key: &str, value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    let replacement = format!("{key}: \"{escaped}\"");
    let mut found = false;
    let mut output = String::with_capacity(text.len() + replacement.len());
    for line in text.lines() {
        if line
            .split_once(':')
            .is_some_and(|(candidate, _)| candidate == key)
        {
            output.push_str(&replacement);
            found = true;
        } else {
            output.push_str(line);
        }
        output.push('\n');
    }
    if !found {
        output.insert_str(0, &format!("{replacement}\n"));
    }
    output
}

fn replace_tinty_yaml_color(text: &str, slot: &str, color: Rgb) -> Result<String> {
    let mut in_palette = false;
    let mut found = false;
    let mut output = String::with_capacity(text.len() + 8);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == "palette:" {
            in_palette = true;
        } else if in_palette && !line.starts_with([' ', '\t']) && !trimmed.is_empty() {
            in_palette = false;
        }
        if in_palette && trimmed.starts_with(slot) {
            if trimmed
                .strip_prefix(slot)
                .is_some_and(|rest| rest.trim_start().starts_with(':'))
            {
                let (prefix, rest) = line
                    .split_once(':')
                    .with_context(|| format!("línea YAML inválida para {slot}"))?;
                let comment = rest.find(" #").map(|index| &rest[index..]).unwrap_or("");
                output.push_str(&format!("{prefix}: \"#{}\"{comment}", color.hex()));
                found = true;
            } else {
                output.push_str(line);
            }
        } else {
            output.push_str(line);
        }
        output.push('\n');
    }
    if !found {
        bail!("el esquema no contiene el slot {slot} dentro de palette");
    }
    Ok(output)
}

/// Convierte un wallpaper en un esquema base16/base24, lo guarda y lo aplica.
pub fn create_tinty_scheme(image: &Path, system: &str) -> Result<String> {
    let settings = crate::color_settings::ColorSettings::load()?;
    let options = TintyOptions {
        system: system.to_string(),
        ..settings.tinty
    };
    create_tinty_scheme_with_options(image, &options)
}

pub fn create_tinty_scheme_with_options(image: &Path, options: &TintyOptions) -> Result<String> {
    options.validate()?;
    if !image.is_file() {
        bail!("el wallpaper no existe: {}", image.display());
    }
    let (input, temporary) = image_with_extension(image)?;

    let raw_stem = image
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "wallpaper".to_string());
    let stem = sanitize_slug(&raw_stem);
    let slug = format!("aspire-{}", stem.chars().take(40).collect::<String>())
        .trim_end_matches('-')
        .to_string();
    let name = format!("Aspire {raw_stem}");

    let output = Command::new("tinty")
        .args([
            "generate-scheme",
            &input.to_string_lossy(),
            "--system",
            &options.system,
            "--variant",
            &options.variant,
            "--slug",
            &slug,
            "--name",
            &name,
            "--save",
        ])
        .stdin(Stdio::null())
        .output();
    if temporary {
        let _ = std::fs::remove_file(&input);
    }
    match output {
        Ok(output) => {
            if !output.status.success() {
                bail!(
                    "tinty generate-scheme falló: {}",
                    stderr_tail(&output.stderr)
                );
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let palette = crate::native_colors::from_image(image, options)
                .context("Tinty no está instalado y falló el generador local")?;
            save_native_tinty_scheme(image, &palette, options, &slug, &name)?;
        }
        Err(error) => return Err(error).context("no se pudo iniciar Tinty"),
    }
    Ok(format!("{}-{slug}", options.system))
}

fn palette_slots(palette: &Palette, system: &str) -> HashMap<String, Rgb> {
    let mut slots: HashMap<String, Rgb> = HashMap::new();
    let neutral = [
        palette.background,
        palette.background.mix(palette.foreground, 88),
        palette.background.mix(palette.foreground, 76),
        palette.background.mix(palette.foreground, 64),
        palette.background.mix(palette.foreground, 48),
        palette.background.mix(palette.foreground, 32),
        palette.background.mix(palette.foreground, 16),
        palette.foreground,
    ];
    for (index, color) in neutral.into_iter().enumerate() {
        slots.insert(format!("base{index:02x}"), color);
    }
    let ansi = |index: usize| palette.ansi[index].unwrap_or(palette.selected);
    for (key, index) in [
        ("base08", 1),
        ("base0a", 3),
        ("base0b", 2),
        ("base0c", 6),
        ("base0d", 4),
        ("base0e", 5),
        ("base0f", 1),
    ] {
        slots.insert(key.to_string(), ansi(index));
    }
    slots.insert("base09".to_string(), ansi(3).mix(ansi(1), 50));
    if system == "base24" {
        for (key, index) in [
            ("base10", 0),
            ("base11", 8),
            ("base12", 9),
            ("base13", 11),
            ("base14", 10),
            ("base15", 14),
            ("base16", 12),
            ("base17", 13),
        ] {
            slots.insert(key.to_string(), ansi(index));
        }
    }
    slots
}

/// Devuelve los slots Base16/Base24 que corresponden a una paleta, sin guardarlos.
pub fn tinty_slots_from_palette(palette: &Palette, system: &str) -> Result<HashMap<String, Rgb>> {
    if !matches!(system, "base16" | "base24") {
        bail!("sistema Tinty inválido: {system} (base16|base24)");
    }
    Ok(palette_slots(palette, system))
}

/// Guarda una paleta completa como esquema de usuario de Tinty.
/// Loom la usa para persistir ajustes de color (modo, saturación, etc.).
pub fn save_tinty_palette(
    palette: &Palette,
    system: &str,
    variant: &str,
    slug: &str,
    name: &str,
) -> Result<String> {
    if !matches!(system, "base16" | "base24") {
        bail!("sistema Tinty inválido: {system} (base16|base24)");
    }
    if !matches!(variant, "dark" | "light") {
        bail!("variante Tinty inválida: {variant} (dark|light)");
    }
    let slug: String = sanitize_slug(slug).chars().take(40).collect();
    if slug.is_empty() {
        bail!("el tema necesita un nombre con letras o números");
    }
    let slots = palette_slots(palette, system);
    let mut yaml = format!(
        "system: \"{}\"\nname: \"{}\"\nauthor: \"Loom\"\ndescription: \"Paleta ajustada en Loom\"\nvariant: \"{}\"\npalette:\n",
        yaml_escape(system),
        yaml_escape(name),
        yaml_escape(variant)
    );
    let mut keys: Vec<_> = slots.keys().collect();
    keys.sort();
    for key in keys {
        yaml.push_str(&format!("  {key}: \"#{}\"\n", slots[key].hex()));
    }

    let dir = home()?
        .join(".local/share/tinted-theming/tinty/custom-schemes")
        .join(system);
    std::fs::create_dir_all(&dir).with_context(|| format!("no se pudo crear {}", dir.display()))?;
    let path = dir.join(format!("user-{slug}.yaml"));
    let temp = dir.join(format!(
        ".user-{slug}.yaml.tmp-{}-{}",
        std::process::id(),
        RENDER_ID.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&temp, yaml)
        .with_context(|| format!("no se pudo escribir {}", temp.display()))?;
    std::fs::rename(&temp, &path)
        .with_context(|| format!("no se pudo publicar el esquema {}", path.display()))?;
    Ok(format!("{system}-user-{slug}"))
}

fn save_native_tinty_scheme(
    image: &Path,
    palette: &Palette,
    options: &TintyOptions,
    slug: &str,
    name: &str,
) -> Result<()> {
    let slots = palette_slots(palette, &options.system);

    let mut yaml = format!(
        "system: \"{}\"\nname: \"{}\"\nauthor: \"Loom\"\ndescription: \"Generado localmente desde {}\"\nvariant: \"{}\"\npalette:\n",
        yaml_escape(&options.system),
        yaml_escape(name),
        yaml_escape(&image.file_name().unwrap_or_default().to_string_lossy()),
        yaml_escape(&options.variant)
    );
    let mut keys: Vec<_> = slots.keys().collect();
    keys.sort();
    for key in keys {
        yaml.push_str(&format!("  {key}: \"#{}\"\n", slots[key].hex()));
    }

    let dir = home()?
        .join(".local/share/tinted-theming/tinty/custom-schemes")
        .join(&options.system);
    std::fs::create_dir_all(&dir).with_context(|| format!("no se pudo crear {}", dir.display()))?;
    let path = dir.join(format!("{slug}.yaml"));
    let temp = dir.join(format!(
        ".{slug}.yaml.tmp-{}-{}",
        std::process::id(),
        RENDER_ID.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&temp, yaml)
        .with_context(|| format!("no se pudo escribir {}", temp.display()))?;
    std::fs::rename(&temp, &path)
        .with_context(|| format!("no se pudo publicar el esquema {}", path.display()))?;
    Ok(())
}

/// Reaplica el esquema Tinty guardado. Devuelve `None` si aún no hay esquema.
pub fn apply_current_colors() -> Result<Option<Palette>> {
    let Some(scheme) = tinty_scheme() else {
        return Ok(None);
    };
    Ok(Some(apply_tinty_scheme(&scheme)?))
}

/// Cambiar el fondo no altera el esquema; generar uno nuevo es una acción explícita.
pub fn on_wallpaper_change(_wallpaper: &Path) -> Result<Option<Palette>> {
    Ok(None)
}

// ---------------------------------------------------------------------------
// Utilidades de imagen
// ---------------------------------------------------------------------------

fn detect_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        Some("png")
    } else if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else if bytes.starts_with(b"BM") {
        Some("bmp")
    } else {
        None
    }
}

/// tinty usa la extensión para elegir decodificador; hay fondos con
/// extensión mentirosa (p. ej. `.jpg` que en realidad es PNG). Si no
/// coincide, se copia a /tmp con la extensión correcta.
fn image_with_extension(path: &Path) -> Result<(PathBuf, bool)> {
    let mut file = std::fs::File::open(path)
        .with_context(|| format!("no se pudo abrir {}", path.display()))?;
    let mut header = [0u8; 16];
    let read = file.read(&mut header).unwrap_or(0);
    let Some(real) = detect_extension(&header[..read]) else {
        return Ok((path.to_path_buf(), false));
    };
    let current = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();
    let same = current == real || (real == "jpg" && current == "jpeg");
    if same {
        return Ok((path.to_path_buf(), false));
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let temporary =
        std::env::temp_dir().join(format!("aspire-bg-{}-{stamp}.{real}", std::process::id()));
    std::fs::copy(path, &temporary)
        .with_context(|| format!("no se pudo preparar {}", path.display()))?;
    Ok((temporary, true))
}

fn sanitize_slug(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if c == '-' || c == '_' || c == ' ' {
            out.push('-');
        }
    }
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    let out = out.trim_matches('-');
    if out.is_empty() {
        "wallpaper".to_string()
    } else {
        out.to_string()
    }
}
