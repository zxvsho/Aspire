//! Almacén propio de Loom: configuración, temas, favoritos e historial.
//!
//! Rutas XDG (`~/.config/loom`, `~/.local/share/loom`, `~/.cache/loom`),
//! escritura atómica (tmp + rename) y preservación de claves desconocidas con
//! `toml_edit`. Un archivo roto se lee como valores por defecto pero **nunca se
//! pisa automáticamente**.

use crate::error::{LoomError, Result};
use crate::scheme::{slugify, Scheme};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TEMP_ID: AtomicU64 = AtomicU64::new(0);
const HISTORY_LIMIT: usize = 100;

/// Raíces XDG de Loom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
    pub cache: PathBuf,
}

impl Paths {
    pub fn from_env() -> Result<Self> {
        let config = dirs::config_dir()
            .ok_or_else(|| LoomError::NotFound("directorio de configuración XDG".to_string()))?;
        let data = dirs::data_dir()
            .ok_or_else(|| LoomError::NotFound("directorio de datos XDG".to_string()))?;
        let cache = dirs::cache_dir()
            .ok_or_else(|| LoomError::NotFound("directorio de caché XDG".to_string()))?;
        Ok(Self {
            config: config.join("loom"),
            data: data.join("loom"),
            cache: cache.join("loom"),
        })
    }

    /// Raíces bajo un directorio base (tests).
    pub fn at(base: impl AsRef<Path>) -> Self {
        let base = base.as_ref();
        Self {
            config: base.join("config"),
            data: base.join("data"),
            cache: base.join("cache"),
        }
    }
}

/// Preferencias de Loom.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub wallhaven_api_key: Option<String>,
    pub wallpaper_folder: Option<PathBuf>,
    pub targets: Vec<String>,
    pub live: bool,
}

/// Resultado de cargar la configuración: valores y aviso si el archivo estaba roto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigLoad {
    pub config: Config,
    pub warning: Option<String>,
}

/// Favoritos de esquemas (ids de tinty o slugs propios) y fondos.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Favorites {
    pub schemes: Vec<String>,
    pub wallpapers: Vec<PathBuf>,
}

/// Entrada del historial de aplicaciones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub timestamp: u64,
    pub name: String,
    pub origin: HistoryOrigin,
}

/// De dónde salió el tema aplicado, para poder revertir sin depender del estado
/// actual de tinty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HistoryOrigin {
    Tinty {
        id: String,
    },
    Palette {
        yaml: String,
    },
    Desktop {
        yaml: String,
        wallpaper: PathBuf,
        previous_wallpaper: Option<PathBuf>,
    },
}

/// Almacén de Loom.
#[derive(Debug, Clone)]
pub struct Store {
    paths: Paths,
}

impl Store {
    pub fn new() -> Result<Self> {
        Ok(Self {
            paths: Paths::from_env()?,
        })
    }

    pub fn with_paths(paths: Paths) -> Self {
        Self { paths }
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    // ------------------------------------------------------------------
    // Configuración
    // ------------------------------------------------------------------

    pub fn config_path(&self) -> PathBuf {
        self.paths.config.join("config.toml")
    }

    /// Carga la configuración. Nunca escribe: si el TOML está roto devuelve
    /// los valores por defecto y un aviso.
    pub fn load_config(&self) -> ConfigLoad {
        let path = self.config_path();
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return ConfigLoad {
                    config: Config::default(),
                    warning: None,
                };
            }
            Err(error) => {
                return ConfigLoad {
                    config: Config::default(),
                    warning: Some(format!("no se pudo leer {}: {error}", path.display())),
                };
            }
        };
        match toml::from_str::<Config>(&text) {
            Ok(config) => ConfigLoad {
                config,
                warning: None,
            },
            Err(error) => ConfigLoad {
                config: Config::default(),
                warning: Some(format!(
                    "configuración inválida en {}: {error}",
                    path.display()
                )),
            },
        }
    }

    /// Actualiza las preferencias bajo el mismo bloqueo para GUI y CLI.
    pub fn update_config(&self, edit: impl FnOnce(&mut Config) -> Result<()>) -> Result<Config> {
        let _lock = lock_file(&self.config_path().with_extension("lock"))?;
        let loaded = self.load_config();
        if let Some(message) = loaded.warning {
            return Err(LoomError::InvalidConfig {
                path: self.config_path(),
                message,
            });
        }
        let mut config = loaded.config;
        edit(&mut config)?;
        self.save_config(&config)?;
        Ok(config)
    }

    /// Guarda la configuración conservando claves desconocidas. Si el archivo
    /// existente está roto, se niega a escribir para no destruirlo.
    pub fn save_config(&self, config: &Config) -> Result<()> {
        let path = self.config_path();
        let existing = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(LoomError::io(&path, error)),
        };

        let mut document = if existing.trim().is_empty() {
            toml_edit::DocumentMut::new()
        } else {
            existing
                .parse::<toml_edit::DocumentMut>()
                .map_err(|error| LoomError::InvalidConfig {
                    path: path.clone(),
                    message: error.to_string(),
                })?
        };

        match config.wallhaven_api_key.as_deref().map(str::trim) {
            Some(key) if !key.is_empty() => {
                document["wallhaven_api_key"] = toml_edit::value(key);
            }
            _ => {
                document.as_table_mut().remove("wallhaven_api_key");
            }
        }
        match &config.wallpaper_folder {
            Some(folder) => {
                document["wallpaper_folder"] =
                    toml_edit::value(folder.to_string_lossy().into_owned());
            }
            None => {
                document.as_table_mut().remove("wallpaper_folder");
            }
        }
        let mut targets = toml_edit::Array::new();
        for target in &config.targets {
            targets.push(target.as_str());
        }
        document["targets"] = toml_edit::value(targets);
        document["live"] = toml_edit::value(config.live);

        atomic_write(&path, document.to_string().as_bytes())
    }

    // ------------------------------------------------------------------
    // Temas propios ("Míos")
    // ------------------------------------------------------------------

    pub fn themes_dir(&self) -> PathBuf {
        self.paths.data.join("themes")
    }

    /// Lista los temas propios válidos (los YAML rotos se omiten sin borrarlos).
    pub fn list_themes(&self) -> Result<Vec<Scheme>> {
        let directory = self.themes_dir();
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(LoomError::io(&directory, error)),
        };
        let mut themes = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| LoomError::io(&directory, error))?;
            let path = entry.path();
            if !is_yaml(&path) {
                continue;
            }
            if let Ok(scheme) = load_scheme_file(&path) {
                themes.push(scheme);
            }
        }
        themes.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(themes)
    }

    /// Ruta del YAML de un tema propio. Valida el slug antes de construirla.
    pub fn theme_path(&self, slug: &str) -> Result<PathBuf> {
        if !valid_slug(slug) {
            return Err(LoomError::InvalidScheme(format!("slug no válido: {slug}")));
        }
        Ok(self.themes_dir().join(format!("{slug}.yaml")))
    }

    /// Guarda (o reemplaza) un tema propio. Devuelve la ruta escrita.
    pub fn save_theme(&self, scheme: &Scheme) -> Result<PathBuf> {
        scheme.validate()?;
        let path = self.theme_path(&scheme.slug)?;
        atomic_write(&path, scheme.to_tinty_yaml().as_bytes())?;
        Ok(path)
    }

    /// Publica un nuevo YAML completo sin reemplazar otro escritor concurrente.
    pub fn create_theme(&self, scheme: &Scheme) -> Result<PathBuf> {
        scheme.validate()?;
        let path = self.theme_path(&scheme.slug)?;
        atomic_write_with(&path, scheme.to_tinty_yaml().as_bytes(), false)?;
        Ok(path)
    }

    pub fn load_theme(&self, slug: &str) -> Result<Scheme> {
        let path = self.theme_path(slug)?;
        let text = fs::read_to_string(&path).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => {
                LoomError::NotFound(format!("el tema propio `{slug}` no existe"))
            }
            _ => LoomError::io(&path, error),
        })?;
        Scheme::from_tinty_yaml(&text)
    }

    pub fn delete_theme(&self, slug: &str) -> Result<()> {
        let path = self.theme_path(slug)?;
        fs::remove_file(&path).map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => {
                LoomError::NotFound(format!("el tema propio `{slug}` no existe"))
            }
            _ => LoomError::io(&path, error),
        })
    }

    /// Importa un YAML base16/base24 y lo guarda en "Míos" sin sobrescribir.
    pub fn import_theme(&self, path: &Path) -> Result<Scheme> {
        let mut scheme = load_scheme_file(path)?;
        scheme.slug = loom_theme_slug(&scheme.slug)?;
        self.create_theme(&scheme)?;
        Ok(scheme)
    }

    /// Exporta un tema propio a `path`.
    pub fn export_theme(&self, slug: &str, path: &Path) -> Result<()> {
        let scheme = self.load_theme(slug)?;
        atomic_write(path, scheme.to_tinty_yaml().as_bytes())
    }

    /// Exporta una candidata sin reemplazar un YAML existente.
    pub fn export_candidate(scheme: &Scheme, path: &Path) -> Result<()> {
        scheme.validate()?;
        atomic_write_with(path, scheme.to_tinty_yaml().as_bytes(), false)
    }

    // ------------------------------------------------------------------
    // Favoritos
    // ------------------------------------------------------------------

    pub fn favorites_path(&self) -> PathBuf {
        self.paths.config.join("favorites.toml")
    }

    pub fn favorites(&self) -> Favorites {
        load_toml_or_default(&self.favorites_path())
    }

    /// Alterna un esquema favorito; devuelve `true` si quedó añadido.
    pub fn toggle_favorite_scheme(&self, id: &str) -> Result<bool> {
        let _lock = lock_file(&self.favorites_path().with_extension("lock"))?;
        let mut favorites = self.favorites();
        let added = toggle(&mut favorites.schemes, id.to_string(), |value| {
            value.as_str() == id
        });
        self.save_favorites(&favorites)?;
        Ok(added)
    }

    /// Alterna un fondo favorito; devuelve `true` si quedó añadido.
    pub fn toggle_favorite_wallpaper(&self, path: &Path) -> Result<bool> {
        let _lock = lock_file(&self.favorites_path().with_extension("lock"))?;
        let mut favorites = self.favorites();
        let added = toggle(&mut favorites.wallpapers, path.to_path_buf(), |value| {
            value.as_path() == path
        });
        self.save_favorites(&favorites)?;
        Ok(added)
    }

    fn save_favorites(&self, favorites: &Favorites) -> Result<()> {
        let text = toml::to_string_pretty(favorites)
            .map_err(|error| LoomError::Serialization(error.to_string()))?;
        atomic_write(&self.favorites_path(), text.as_bytes())
    }

    // ------------------------------------------------------------------
    // Historial
    // ------------------------------------------------------------------

    pub fn history_path(&self) -> PathBuf {
        self.paths.data.join("history.json")
    }

    /// Historial completo, del más antiguo al más reciente.
    pub fn history(&self) -> Vec<HistoryEntry> {
        let path = self.history_path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Vec::new();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn push_history(&self, entry: HistoryEntry) -> Result<()> {
        let _lock = lock_file(&self.history_path().with_extension("lock"))?;
        let mut entries = self.history();
        entries.push(entry);
        if entries.len() > HISTORY_LIMIT {
            let excess = entries.len() - HISTORY_LIMIT;
            entries.drain(0..excess);
        }
        let text = serde_json::to_string_pretty(&entries)
            .map_err(|error| LoomError::Serialization(error.to_string()))?;
        atomic_write(&self.history_path(), text.as_bytes())
    }

    /// Entrada a la que hay que volver: `steps_back = 1` es el tema anterior al
    /// último aplicado.
    pub fn revert_target(&self, steps_back: usize) -> Result<HistoryEntry> {
        let entries = self.history();
        let index = entries
            .len()
            .checked_sub(steps_back)
            .and_then(|len| len.checked_sub(1))
            .ok_or_else(|| {
                LoomError::NotFound("no hay historial suficiente para revertir".to_string())
            })?;
        Ok(entries[index].clone())
    }

    /// Marca de tiempo actual en segundos desde la época.
    pub fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or_default()
    }
}

fn is_yaml(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("yaml") | Some("yml")
    )
}

pub(crate) fn lock_file(path: &Path) -> Result<fs::File> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| LoomError::io(parent, error))?;
    }
    let file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|error| LoomError::io(path, error))?;
    file.lock().map_err(|error| LoomError::io(path, error))?;
    Ok(file)
}

/// El slug debe ser un nombre simple: sin separadores de ruta ni `..`.
pub fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && !slug.contains("..")
        && slug
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

/// Normaliza un nombre nuevo de tema propio con el prefijo acordado `loom-`.
pub fn loom_theme_slug(value: &str) -> Result<String> {
    let value = value.trim().to_ascii_lowercase();
    let base = value.strip_prefix("loom-").unwrap_or(&value);
    let normalized = slugify(base);
    if normalized == "esquema" && base.trim().is_empty() {
        return Err(LoomError::Usage(
            "el slug del tema no puede estar vacío".to_string(),
        ));
    }
    let max_base_len = 64_usize.saturating_sub("loom-".len());
    let base = normalized.chars().take(max_base_len).collect::<String>();
    let base = base.trim_end_matches('-');
    if base.is_empty() {
        return Err(LoomError::Usage(
            "el slug del tema no contiene letras o números ASCII".to_string(),
        ));
    }
    Ok(format!("loom-{base}"))
}

fn load_scheme_file(path: &Path) -> Result<Scheme> {
    let text = fs::read_to_string(path).map_err(|error| LoomError::io(path, error))?;
    Scheme::from_tinty_yaml(&text)
}

fn load_toml_or_default<T: for<'de> Deserialize<'de> + Default>(path: &Path) -> T {
    let Ok(text) = fs::read_to_string(path) else {
        return T::default();
    };
    toml::from_str(&text).unwrap_or_default()
}

fn toggle<T, F>(items: &mut Vec<T>, value: T, matches: F) -> bool
where
    T: Clone,
    F: Fn(&T) -> bool,
{
    if let Some(index) = items.iter().position(matches) {
        items.remove(index);
        false
    } else {
        items.push(value);
        true
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    atomic_write_with(path, bytes, true)
}

fn atomic_write_with(path: &Path, bytes: &[u8], replace: bool) -> Result<()> {
    let directory = path.parent().ok_or_else(|| LoomError::InvalidConfig {
        path: path.to_path_buf(),
        message: "la ruta no tiene directorio padre".to_string(),
    })?;
    fs::create_dir_all(directory).map_err(|error| LoomError::io(directory, error))?;

    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "loom".to_string());
    let temporary = directory.join(format!(
        ".{file_name}.tmp-{}-{}",
        std::process::id(),
        TEMP_ID.fetch_add(1, Ordering::Relaxed)
    ));

    let result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| LoomError::io(&temporary, error))?;
        file.write_all(bytes)
            .map_err(|error| LoomError::io(&temporary, error))?;
        file.sync_all()
            .map_err(|error| LoomError::io(&temporary, error))?;
        if replace {
            fs::rename(&temporary, path).map_err(|error| LoomError::io(path, error))?;
        } else {
            fs::hard_link(&temporary, path).map_err(|error| match error.kind() {
                std::io::ErrorKind::AlreadyExists => LoomError::Conflict(format!(
                    "ya existe el tema {}; elige otro nombre",
                    path.display()
                )),
                _ => LoomError::io(path, error),
            })?;
            fs::remove_file(&temporary).map_err(|error| LoomError::io(&temporary, error))?;
        }
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgb;
    use crate::scheme::{System, Variant};
    use std::collections::BTreeMap;
    use std::os::unix::fs::PermissionsExt;

    fn scheme(slug: &str) -> Scheme {
        let mut colors = BTreeMap::new();
        for slot in System::Base16.slots() {
            colors.insert((*slot).to_string(), Rgb::new(0x10, 0x20, 0x30));
        }
        Scheme {
            name: "Tema de prueba".to_string(),
            slug: slug.to_string(),
            author: "Loom".to_string(),
            description: String::new(),
            system: System::Base16,
            variant: Variant::Dark,
            colors,
        }
    }

    fn store() -> (tempfile::TempDir, Store) {
        let directory = tempfile::tempdir().expect("tempdir");
        let store = Store::with_paths(Paths::at(directory.path()));
        (directory, store)
    }

    #[test]
    fn config_roundtrip_preserves_unknown_keys() {
        let (directory, store) = store();
        fs::create_dir_all(&store.paths().config).expect("config dir");
        fs::write(
            store.config_path(),
            "clave_desconocida = 42\nlive = false\n",
        )
        .expect("config inicial");

        let loaded = store.load_config();
        assert!(loaded.warning.is_none());
        assert!(!loaded.config.live);

        let config = Config {
            wallhaven_api_key: Some("secreta".to_string()),
            wallpaper_folder: Some(PathBuf::from("/tmp/fondos")),
            targets: vec!["kitty".to_string(), "waybar".to_string()],
            live: true,
        };
        store.save_config(&config).expect("guardar config");

        let text = fs::read_to_string(store.config_path()).expect("leer config");
        assert!(text.contains("clave_desconocida = 42"));
        assert!(text.contains("wallhaven_api_key = \"secreta\""));
        assert_eq!(store.load_config().config, config);
        drop(directory);
    }

    #[test]
    fn broken_config_is_not_overwritten_on_load() {
        let (directory, store) = store();
        fs::create_dir_all(&store.paths().config).expect("config dir");
        let broken = "esto = [no es toml";
        fs::write(store.config_path(), broken).expect("config rota");

        let loaded = store.load_config();
        assert!(loaded.warning.is_some());
        assert_eq!(loaded.config, Config::default());
        assert_eq!(
            fs::read_to_string(store.config_path()).expect("leer"),
            broken
        );

        let error = store
            .save_config(&Config::default())
            .expect_err("no debe sobrescribir");
        assert!(matches!(error, LoomError::InvalidConfig { .. }));
        assert_eq!(
            fs::read_to_string(store.config_path()).expect("leer"),
            broken
        );
        drop(directory);
    }

    #[test]
    fn themes_roundtrip_and_skip_broken_files() {
        let (directory, store) = store();
        let written = store.save_theme(&scheme("mi-tema")).expect("guardar tema");
        assert_eq!(written, store.themes_dir().join("mi-tema.yaml"));

        let loaded = store.load_theme("mi-tema").expect("cargar tema");
        assert_eq!(loaded.name, "Tema de prueba");

        fs::write(store.themes_dir().join("roto.yaml"), "palette: [").expect("yaml roto");
        let themes = store.list_themes().expect("listar");
        assert_eq!(themes.len(), 1);
        assert!(store.themes_dir().join("roto.yaml").is_file());

        store.delete_theme("mi-tema").expect("borrar");
        assert!(matches!(
            store.load_theme("mi-tema"),
            Err(LoomError::NotFound(_))
        ));
        drop(directory);
    }

    #[test]
    fn import_refuses_to_overwrite_a_theme() {
        let (directory, store) = store();
        let source = directory.path().join("importado.yaml");
        fs::write(&source, scheme("importado").to_tinty_yaml()).expect("yaml de origen");

        let imported = store.import_theme(&source).expect("importar");
        assert_eq!(imported.slug, "loom-importado");
        assert!(store.theme_path("loom-importado").expect("ruta").is_file());

        let error = store.import_theme(&source).expect_err("no debe pisar");
        assert!(matches!(error, LoomError::Conflict(_)));
        drop(directory);
    }

    #[test]
    fn rejects_path_traversal_in_slugs() {
        let (directory, store) = store();
        assert!(store.load_theme("../../etc/passwd").is_err());
        assert!(store.delete_theme("../x").is_err());
        assert!(!valid_slug("con espacios"));
        assert!(valid_slug("mi-tema_2"));
        drop(directory);
    }

    #[test]
    fn new_theme_slugs_use_the_loom_prefix_and_limit() {
        assert_eq!(loom_theme_slug("My Theme").expect("slug"), "loom-my-theme");
        assert_eq!(
            loom_theme_slug("loom-existing").expect("slug"),
            "loom-existing"
        );
        assert_eq!(loom_theme_slug(&"a".repeat(90)).expect("slug").len(), 64);
    }

    #[test]
    fn favorites_toggle() {
        let (directory, store) = store();
        assert!(store.toggle_favorite_scheme("base16-x").expect("añadir"));
        assert!(!store.toggle_favorite_scheme("base16-x").expect("quitar"));
        assert!(store.favorites().schemes.is_empty());

        assert!(store
            .toggle_favorite_wallpaper(Path::new("/tmp/fondo.png"))
            .expect("añadir fondo"));
        assert_eq!(
            store.favorites().wallpapers,
            vec![PathBuf::from("/tmp/fondo.png")]
        );
        drop(directory);
    }

    #[test]
    fn history_push_and_revert_target() {
        let (directory, store) = store();
        for (index, name) in ["A", "B", "C"].iter().enumerate() {
            store
                .push_history(HistoryEntry {
                    timestamp: index as u64,
                    name: (*name).to_string(),
                    origin: HistoryOrigin::Tinty {
                        id: format!("base16-{name}"),
                    },
                })
                .expect("historial");
        }
        assert_eq!(store.history().len(), 3);
        assert_eq!(store.revert_target(1).expect("revertir").name, "B");
        assert_eq!(store.revert_target(2).expect("revertir").name, "A");
        assert!(matches!(
            store.revert_target(3),
            Err(LoomError::NotFound(_))
        ));
        drop(directory);
    }

    #[test]
    fn read_only_data_dir_fails_without_panicking() {
        let (directory, store) = store();
        let directory_path = store.themes_dir();
        fs::create_dir_all(&directory_path).expect("themes dir");
        let mut permissions = fs::metadata(&directory_path)
            .expect("metadata")
            .permissions();
        permissions.set_mode(0o555);
        fs::set_permissions(&directory_path, permissions).expect("permisos ro");

        let result = store.save_theme(&scheme("bloqueado"));
        assert!(result.is_err());

        let mut permissions = fs::metadata(&directory_path)
            .expect("metadata")
            .permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&directory_path, permissions).expect("permisos rw");
        drop(directory);
    }
}
