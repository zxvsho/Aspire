use loom_core::scheme::{Scheme, Variant};
use loom_core::store::{Favorites, Store};
use loom_core::tinty::{SchemeSummary, Tinty};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct ThemeEntry {
    pub id: String,
    pub name: String,
    pub system: String,
    pub source: String,
    pub variant: Variant,
    pub colors: Vec<loom_core::color::Rgb>,
}

#[derive(Clone)]
pub struct Catalog {
    pub themes: Vec<ThemeEntry>,
    pub presets: Vec<usize>,
    pub local_paths: Vec<PathBuf>,
    pub folder: PathBuf,
    pub favorites: Favorites,
    pub catalog_warning: String,
}

pub fn load() -> Result<Catalog, String> {
    let store = Store::new().map_err(|error| error.to_string())?;
    let favorites = store.favorites();
    let mut themes = Vec::new();
    let own = store.list_themes().map_err(|error| error.to_string())?;
    for scheme in own {
        themes.push(from_scheme(scheme, "Loom"));
    }

    let tinty = Tinty::new();
    let mut catalog_warning = String::new();
    if tinty.is_available() {
        match tinty.list_previews() {
            Ok(summaries) => {
                for (summary, colors) in summaries {
                    themes.push(from_summary(summary, colors));
                }
            }
            Err(error) => catalog_warning = format!("Catálogo de Tinty no disponible: {error}"),
        }
    }
    themes.sort_by(|left, right| {
        left.name
            .to_ascii_lowercase()
            .cmp(&right.name.to_ascii_lowercase())
    });

    let folder = wallpaper_folder(&store);
    let local_paths = list_images(&folder)?;
    let presets = preset_indices(&themes);
    Ok(Catalog {
        themes,
        presets,
        local_paths,
        folder,
        favorites,
        catalog_warning,
    })
}

fn preset_indices(themes: &[ThemeEntry]) -> Vec<usize> {
    let mut presets: Vec<_> = themes
        .iter()
        .enumerate()
        .filter(|(_, theme)| theme.source == "Loom")
        .map(|(index, _)| index)
        .take(39)
        .collect();
    for slug in [
        "nord",
        "dracula",
        "tokyo-night-dark",
        "catppuccin-mocha",
        "gruvbox-dark",
        "one-dark",
        "monokai",
        "palenight",
        "rose-pine",
        "everforest",
        "osaka-jade",
        "kanagawa",
        "nightfox",
        "ayu-mirage",
        "oceanicnext",
        "solarized-dark",
        "gruvbox-material-dark-medium",
        "material",
        "onedark",
        "horizon-dark",
        "ayu-dark",
        "tokyo-night-moon",
        "catppuccin-latte",
        "solarized-light",
        "nord-light",
    ] {
        if presets.len() == 39 {
            break;
        }
        if let Some(index) = ["base24-", "base16-"].into_iter().find_map(|prefix| {
            let id = format!("{prefix}{slug}");
            themes.iter().position(|theme| {
                theme.source == "tinty" && theme.id == id && !theme.colors.is_empty()
            })
        }) {
            presets.push(index);
        }
    }
    presets
}

impl Catalog {
    pub fn add_theme(&mut self, theme: ThemeEntry) {
        self.themes.push(theme);
        self.presets = preset_indices(&self.themes);
    }
}

pub fn from_scheme(scheme: Scheme, source: &str) -> ThemeEntry {
    let colors = scheme
        .system
        .slots()
        .iter()
        .filter_map(|slot| scheme.get(slot))
        .collect();
    ThemeEntry {
        id: scheme.slug,
        name: scheme.name,
        system: scheme.system.as_str().to_string(),
        source: source.to_string(),
        variant: scheme.variant,
        colors,
    }
}

fn from_summary(summary: SchemeSummary, colors: Vec<loom_core::color::Rgb>) -> ThemeEntry {
    ThemeEntry {
        id: summary.id,
        name: summary.name,
        system: summary.system.as_str().to_string(),
        source: String::from("tinty"),
        variant: summary.variant,
        colors,
    }
}

fn wallpaper_folder(store: &Store) -> PathBuf {
    if let Some(folder) = store.load_config().config.wallpaper_folder {
        return folder;
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        // Preferir la carpeta configurada en Aspire Shell (wallDir en shell.json)
        let shell_cfg = home.join(".config/aspire-shell/shell.json");
        if let Ok(contents) = fs::read_to_string(shell_cfg) {
            // lectura mínima sin depender de serde_json en este crate
            if let Some(pos) = contents.find("\"wallDir\"") {
                let rest = &contents[pos + 9..];
                if let Some(colon) = rest.find(':') {
                    let after = rest[colon + 1..].trim_start();
                    if let Some(stripped) = after.strip_prefix('"') {
                        if let Some(end) = stripped.find('"') {
                            let dir = &stripped[..end];
                            let path = PathBuf::from(dir);
                            if path.is_absolute() {
                                return path;
                            }
                        }
                    }
                }
            }
        }
        return home.join("Imágenes/Fondos");
    }
    PathBuf::from("Imágenes/Fondos")
}

pub fn list_images(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("{}: {error}", folder.display())),
    };
    let mut images = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("{}: {error}", folder.display()))?;
        let path = entry.path();
        if !path.is_file() || !is_image(&path) {
            continue;
        }
        images.push(path);
    }
    sort_images(&mut images, 0);
    Ok(images)
}

pub fn sort_images(images: &mut [PathBuf], mode: u8) {
    match mode {
        1 => images.sort_by_key(|path| {
            std::fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .ok()
        }),
        2 => images.sort_by_key(|path| {
            std::cmp::Reverse(
                std::fs::metadata(path)
                    .map(|metadata| metadata.len())
                    .unwrap_or_default(),
            )
        }),
        _ => images.sort_by_key(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_ascii_lowercase())
        }),
    }
}

pub fn is_image(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_filter_accepts_supported_extensions_case_insensitively() {
        assert!(is_image(Path::new("one.PNG")));
        assert!(is_image(Path::new("two.webp")));
        assert!(!is_image(Path::new("notes.txt")));
    }
}
