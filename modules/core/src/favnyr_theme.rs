use crate::theme_engine::{Palette, Rgb};
use anyhow::{bail, Context, Result};
use std::fs::{self, OpenOptions, Permissions};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const THEME_FILE: &str = "aspire-core.toml";
const THEME_ID: &str = "user:aspire-core.toml";
const GENERATED_MARKER: &str = "# Generado por aspire-core; los cambios manuales se reemplazan.\n";

/// Roles de interfaz compartidos con el tema generado para Favnyr.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppearanceColors {
    pub background: Rgb,
    pub surface: Rgb,
    pub toolbar: Rgb,
    pub foreground: Rgb,
    pub border: Rgb,
    pub accent_background: Rgb,
    pub accent_foreground: Rgb,
    pub muted: Rgb,
    pub danger: Rgb,
}

const APPEARANCE_ROLES: [&str; 9] = [
    "background",
    "surface",
    "toolbar",
    "foreground",
    "border",
    "accent_background",
    "accent_foreground",
    "disk_normal",
    "danger",
];

/// Usa el tema de Aspire, en la variante de apariencia de Favnyr.
/// Si no está publicado, deriva los mismos roles desde la paleta de Aspire.
pub fn load_aspire_colors() -> Option<AppearanceColors> {
    let appearance = dirs::config_dir()
        .and_then(|dir| fs::read_to_string(dir.join("favnyr/config.toml")).ok())
        .and_then(|text| text.parse::<toml_edit::DocumentMut>().ok())
        .and_then(|config| match config.get("theme")?.as_str()? {
            "light" => Some("light"),
            "dark" => Some("dark"),
            _ => None,
        });
    if let Some(text) = dirs::data_dir()
        .and_then(|dir| fs::read_to_string(dir.join("favnyr/themes").join(THEME_FILE)).ok())
    {
        let variant = appearance.unwrap_or("dark");
        if let Some(colors) = parse_appearance(&text, variant) {
            return Some(colors);
        }
    }
    let palette = crate::theme_engine::read_applied_palette().ok().flatten()?;
    let dark = luminance(palette.background) <= luminance(palette.foreground);
    let wants_dark = appearance.map_or(dark, |variant| variant == "dark");
    let (background, foreground) = if wants_dark == dark {
        (palette.background, palette.foreground)
    } else {
        (palette.foreground, palette.background)
    };
    Some(appearance_colors(background, foreground, &palette))
}

fn parse_appearance(text: &str, variant: &str) -> Option<AppearanceColors> {
    let document = text.parse::<toml_edit::DocumentMut>().ok()?;
    let colors = document.get(variant)?.get("colors")?;
    let pick = |role| Rgb::from_hex(colors.get(role)?.as_str()?);
    Some(AppearanceColors {
        background: pick("background")?,
        surface: pick("surface")?,
        toolbar: pick("toolbar")?,
        foreground: pick("foreground")?,
        border: pick("border")?,
        accent_background: pick("accent_background")?,
        accent_foreground: pick("accent_foreground")?,
        muted: pick("disk_normal")?,
        danger: pick("danger")?,
    })
}

fn appearance_colors(background: Rgb, foreground: Rgb, palette: &Palette) -> AppearanceColors {
    AppearanceColors {
        background,
        surface: palette.background_alt,
        toolbar: palette.background_alt,
        foreground,
        border: palette.background_alt,
        accent_background: palette.selected,
        accent_foreground: contrast(palette.selected),
        muted: slot(palette, 8, palette.background_alt),
        danger: slot(palette, 1, palette.urgent),
    }
}

pub(crate) fn apply(palette: &Palette) -> Result<()> {
    let Some(config_dir) = dirs::config_dir() else {
        return Ok(());
    };
    let config_path = config_dir.join("favnyr/config.toml");
    match fs::symlink_metadata(&config_path) {
        Ok(metadata) if metadata.file_type().is_file() => {}
        Ok(_) => bail!(
            "se rehúsa modificar la configuración de Favnyr porque no es un archivo regular: {}",
            config_path.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(error)
                .with_context(|| format!("no se pudo inspeccionar {}", config_path.display()))
        }
    }

    let Some(data_dir) = dirs::data_dir() else {
        bail!("no se pudo resolver el directorio de datos de Favnyr");
    };
    sync_theme(&config_path, &data_dir.join("favnyr/themes"), palette)
}

fn sync_theme(config_path: &Path, themes_dir: &Path, palette: &Palette) -> Result<()> {
    let config = fs::read_to_string(&config_path)
        .with_context(|| format!("no se pudo leer {}", config_path.display()))?;
    let updated_config = select_generated_theme(&config, palette_appearance(palette))?;

    fs::create_dir_all(themes_dir)
        .with_context(|| format!("no se pudo crear {}", themes_dir.display()))?;

    let theme_path = themes_dir.join(THEME_FILE);
    write_generated_theme(&theme_path, &render_theme(palette))?;
    if updated_config != config {
        let permissions = fs::metadata(&config_path)
            .with_context(|| format!("no se pudo consultar {}", config_path.display()))?
            .permissions();
        atomic_write(&config_path, updated_config.as_bytes(), Some(permissions))?;
    }
    Ok(())
}

fn select_generated_theme(config: &str, appearance: &str) -> Result<String> {
    let mut document = config
        .parse::<toml_edit::DocumentMut>()
        .context("la configuración de Favnyr no es TOML válido")?;
    if document.get("theme_id").and_then(toml_edit::Item::as_str) != Some(THEME_ID) {
        document["theme_id"] = toml_edit::value(THEME_ID);
    }
    if document.get("theme").and_then(toml_edit::Item::as_str) != Some(appearance) {
        document["theme"] = toml_edit::value(appearance);
    }
    Ok(document.to_string())
}

fn write_generated_theme(path: &Path, contents: &str) -> Result<()> {
    let permissions = match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => {
            let existing = fs::read_to_string(path)
                .with_context(|| format!("no se pudo leer {}", path.display()))?;
            if !existing.starts_with(GENERATED_MARKER) {
                bail!(
                    "se rehúsa sobrescribir un tema de Favnyr que no generó Aspire: {}",
                    path.display()
                );
            }
            Some(metadata.permissions())
        }
        Ok(_) => bail!(
            "se rehúsa reemplazar el tema de Favnyr porque no es un archivo regular: {}",
            path.display()
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(error)
                .with_context(|| format!("no se pudo inspeccionar {}", path.display()))
        }
    };
    let generated = format!("{GENERATED_MARKER}{contents}");
    atomic_write(path, generated.as_bytes(), permissions)
}

fn atomic_write(path: &Path, contents: &[u8], permissions: Option<Permissions>) -> Result<()> {
    let parent = path
        .parent()
        .context("la ruta de escritura no tiene directorio padre")?;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("el nombre de archivo no es válido")?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temporary = parent.join(format!(".{name}.{}.{}.tmp", std::process::id(), nonce));

    let result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .with_context(|| format!("no se pudo crear {}", temporary.display()))?;
        if let Some(permissions) = permissions {
            file.set_permissions(permissions).with_context(|| {
                format!("no se pudieron preservar permisos de {}", path.display())
            })?;
        }
        file.write_all(contents)
            .with_context(|| format!("no se pudo escribir {}", temporary.display()))?;
        file.sync_all()
            .with_context(|| format!("no se pudo sincronizar {}", temporary.display()))?;
        drop(file);
        fs::rename(&temporary, path)
            .with_context(|| format!("no se pudo publicar {}", path.display()))?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn palette_appearance(palette: &Palette) -> &'static str {
    if luminance(palette.background) <= luminance(palette.foreground) {
        "dark"
    } else {
        "light"
    }
}

fn render_theme(palette: &Palette) -> String {
    let dark_is_current = palette_appearance(palette) == "dark";
    let (dark_background, dark_foreground) = if dark_is_current {
        (palette.background, palette.foreground)
    } else {
        (palette.foreground, palette.background)
    };
    let (light_background, light_foreground) = (dark_foreground, dark_background);

    let mut output = String::from("schema_version = 1\n\n");
    write_appearance(
        &mut output,
        "light",
        light_background,
        light_foreground,
        palette,
        !dark_is_current,
    );
    write_appearance(
        &mut output,
        "dark",
        dark_background,
        dark_foreground,
        palette,
        dark_is_current,
    );
    output
}

fn write_appearance(
    output: &mut String,
    name: &str,
    background: Rgb,
    foreground: Rgb,
    palette: &Palette,
    is_current: bool,
) {
    let chrome = appearance_colors(background, foreground, palette);
    let red = chrome.danger;
    let green = slot(palette, 2, palette.active);
    let yellow = slot(palette, 3, palette.selected);
    let blue = slot(palette, 4, palette.selected);
    let magenta = slot(palette, 5, palette.selected);
    let cyan = slot(palette, 6, palette.selected);
    let muted = chrome.muted;
    let bright_magenta = slot(palette, 13, magenta);
    let alternate = if is_current {
        palette.background_alt
    } else {
        palette.background_alt
    };

    output.push_str(&format!(
        "[{name}.opacity]\nhidden = 0.56\nage = 0.18\n\n[{name}.colors]\n"
    ));
    for (role, color) in APPEARANCE_ROLES.into_iter().zip([
        chrome.background,
        chrome.surface,
        chrome.toolbar,
        chrome.foreground,
        chrome.border,
        chrome.accent_background,
        chrome.accent_foreground,
        chrome.muted,
        chrome.danger,
    ]) {
        output.push_str(&format!("{role} = \"#{}\"\n", color.hex()));
    }
    for (role, color) in [
        ("alternate_background", alternate),
        ("danger_foreground", contrast(red)),
        ("success", green),
        ("warning", yellow),
        ("extension", blue),
        ("disk_normal_foreground", foreground),
        ("disk_warning_foreground", contrast(yellow)),
        ("disk_critical_foreground", contrast(red)),
        ("toast_success", background.mix(green, 90)),
        ("toast_info", background.mix(palette.selected, 90)),
        ("toast_danger", background.mix(red, 90)),
        ("tooltip_background", foreground),
        ("tooltip_foreground", background),
        ("shadow", Rgb { r: 0, g: 0, b: 0 }),
        ("file_application", green),
        ("file_archive", yellow),
        ("file_audio", magenta),
        ("file_document", cyan),
        ("file_image", red),
        ("file_video", blue),
        ("file_registry", muted),
        ("folder_default", yellow),
        ("folder_red", red),
        ("folder_green", green),
        ("folder_teal", cyan),
        ("folder_blue", blue),
        ("folder_violet", magenta),
        ("folder_pink", bright_magenta),
        ("folder_slate", muted),
        ("age_hour", red),
        ("age_hours", yellow),
        ("age_day", yellow),
        ("age_week", green),
        ("age_month", cyan),
        ("age_year", blue),
        ("age_older", muted),
        ("folder_red_foreground", contrast(red)),
        ("folder_green_foreground", contrast(green)),
        ("folder_teal_foreground", contrast(cyan)),
        ("folder_blue_foreground", contrast(blue)),
        ("folder_violet_foreground", contrast(magenta)),
        ("folder_pink_foreground", contrast(bright_magenta)),
        ("folder_slate_foreground", contrast(muted)),
    ] {
        output.push_str(&format!("{role} = \"#{}\"\n", color.hex()));
    }
    output.push_str(&format!(
        "track = \"{}\"\ndisk_warning = \"{}\"\ndisk_critical = \"{}\"\nmodal_overlay = \"#00000073\"\n\n",
        rgba(background.mix(foreground, 78), 0x38),
        rgba(yellow, 0x88),
        rgba(red, 0x88),
    ));
}

fn slot(palette: &Palette, index: usize, fallback: Rgb) -> Rgb {
    palette.ansi[index].unwrap_or(fallback)
}

fn rgba(color: Rgb, alpha: u8) -> String {
    format!("#{}{:02x}", color.hex(), alpha)
}

fn luminance(color: Rgb) -> f32 {
    fn linear(channel: u8) -> f32 {
        let value = channel as f32 / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

fn contrast(color: Rgb) -> Rgb {
    let luminance = luminance(color);
    let black_ratio = (luminance + 0.05) / 0.05;
    let white_ratio = 1.05 / (luminance + 0.05);
    if black_ratio >= white_ratio {
        Rgb { r: 0, g: 0, b: 0 }
    } else {
        Rgb {
            r: 255,
            g: 255,
            b: 255,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_palette() -> Palette {
        let dark = Rgb::from_hex("#111827").unwrap();
        let light = Rgb::from_hex("#e5e7eb").unwrap();
        let colors = [
            "#111827", "#f87171", "#34d399", "#fbbf24", "#60a5fa", "#c084fc", "#22d3ee", "#e5e7eb",
            "#64748b", "#f87171", "#34d399", "#fbbf24", "#60a5fa", "#c084fc", "#22d3ee", "#f8fafc",
        ];
        Palette {
            background: dark,
            background_alt: Rgb::from_hex("#1f2937").unwrap(),
            foreground: light,
            selected: Rgb::from_hex("#60a5fa").unwrap(),
            selectedtext: Rgb { r: 0, g: 0, b: 0 },
            active: light,
            urgent: Rgb::from_hex("#f87171").unwrap(),
            focus: Rgb::from_hex("#60a5fa").unwrap(),
            ansi: colors.map(|color| Some(Rgb::from_hex(color).unwrap())),
        }
    }

    #[test]
    fn generated_theme_is_valid_and_maps_both_appearances() {
        let rendered = render_theme(&sample_palette());
        let parsed: toml::Value = toml::from_str(&rendered).unwrap();
        let light = parsed["light"]["colors"].as_table().unwrap();
        let dark = parsed["dark"]["colors"].as_table().unwrap();

        assert_eq!(light["background"].as_str(), Some("#e5e7eb"));
        assert_eq!(light["foreground"].as_str(), Some("#111827"));
        assert_eq!(dark["background"].as_str(), Some("#111827"));
        assert_eq!(dark["foreground"].as_str(), Some("#e5e7eb"));
        assert_eq!(dark["accent_background"].as_str(), Some("#60a5fa"));
        assert_eq!(dark["modal_overlay"].as_str(), Some("#00000073"));
        assert_eq!(dark["track"].as_str().unwrap().len(), 9);
    }

    #[test]
    fn selecting_generated_theme_preserves_other_preferences_and_comments() {
        let source = "# keep this note\nlanguage = \"es\"\ntheme = \"light\"\ntheme_id = \"builtin:fluvy\"\n";
        let updated = select_generated_theme(source, "dark").unwrap();
        assert!(updated.contains("# keep this note"));
        assert!(updated.contains("language = \"es\""));
        assert!(updated.contains("theme = \"dark\""));
        assert!(updated.contains("theme_id = \"user:aspire-core.toml\""));
        assert_eq!(
            select_generated_theme(&updated, "dark").unwrap(),
            updated,
            "no reescribir la configuración si ya está seleccionada"
        );
    }

    #[test]
    fn sync_creates_the_theme_and_selects_it_without_losing_other_config() {
        let root = std::env::temp_dir().join(format!(
            "aspire-favnyr-sync-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let config_dir = root.join("config/favnyr");
        let themes_dir = root.join("data/favnyr/themes");
        fs::create_dir_all(&config_dir).unwrap();
        let config = config_dir.join("config.toml");
        fs::write(
            &config,
            "# user's note\nlanguage = \"es\"\ntheme = \"light\"\ntheme_id = \"builtin:fluvy\"\n",
        )
        .unwrap();

        sync_theme(&config, &themes_dir, &sample_palette()).unwrap();

        let saved_config = fs::read_to_string(&config).unwrap();
        assert!(saved_config.contains("# user's note"));
        assert!(saved_config.contains("theme_id = \"user:aspire-core.toml\""));
        assert!(saved_config.contains("theme = \"dark\""));
        let saved_theme = fs::read_to_string(themes_dir.join(THEME_FILE)).unwrap();
        assert!(saved_theme.starts_with(GENERATED_MARKER));
        let parsed: toml::Value = toml::from_str(&saved_theme[GENERATED_MARKER.len()..]).unwrap();
        assert_eq!(parsed["schema_version"].as_integer(), Some(1));

        let mut palette = sample_palette();
        std::mem::swap(&mut palette.background, &mut palette.foreground);
        sync_theme(&config, &themes_dir, &palette).unwrap();
        assert!(fs::read_to_string(&config)
            .unwrap()
            .contains("theme = \"light\""));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refuses_to_overwrite_a_non_generated_theme() {
        let root = std::env::temp_dir().join(format!(
            "aspire-favnyr-theme-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let theme = root.join(THEME_FILE);
        fs::write(&theme, "schema_version = 1\n").unwrap();

        assert!(write_generated_theme(&theme, &render_theme(&sample_palette())).is_err());
        assert_eq!(fs::read_to_string(&theme).unwrap(), "schema_version = 1\n");
        fs::remove_dir_all(root).unwrap();
    }
}
