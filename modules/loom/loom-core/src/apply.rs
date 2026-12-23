//! Aplicación de esquemas e historial.
//!
//! Loom es independiente del entorno: aplica guardando el tema actual (YAML/JSON
//! exportables), ejecutando hooks configurados y delegando el fondo al backend
//! disponible. No depende de Aspire-core ni de un compositor concreto.

use crate::error::{LoomError, Result};
use crate::lookup;
use crate::scheme::Scheme;
use crate::store::{HistoryEntry, HistoryOrigin, Store};
use crate::tinty::Tinty;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Origen del tema que se va a aplicar.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    /// Esquema instalado en tinty, por id (`base16-…`).
    Tinty(String),
    /// Paleta candidata/editada que aún no vive en tinty.
    Palette(Scheme),
}

impl Source {
    pub fn name(&self) -> String {
        match self {
            Self::Tinty(id) => id.clone(),
            Self::Palette(scheme) => scheme.name.clone(),
        }
    }

    fn origin(&self, yaml: &str) -> HistoryOrigin {
        match self {
            Self::Tinty(id) => HistoryOrigin::Tinty { id: id.clone() },
            Self::Palette(_) => HistoryOrigin::Palette { yaml: yaml.to_string() },
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Tinty(_) => "tinty",
            Self::Palette(_) => "paleta",
        }
    }
}

/// Opciones de aplicación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub dry_run: bool,
    /// Añadir la aplicación al historial. Se desactiva al reaplicar el tema
    /// actual (no es un cambio de tema).
    pub record: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { dry_run: false, record: true }
    }
}

/// Resultado de una aplicación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyReport {
    pub name: String,
    pub origin: &'static str,
    pub dry_run: bool,
    pub steps: Vec<String>,
}

/// Publica un tema. Inyectable para pruebas.
pub trait Publisher {
    fn publish_tinty(&self, id: &str) -> Result<()>;
    fn publish_palette(&self, scheme: &Scheme) -> Result<()>;
}

/// Publicador por defecto: exporta el tema y ejecuta hooks.
#[derive(Debug, Default, Clone, Copy)]
pub struct LoomPublisher;

impl Publisher for LoomPublisher {
    fn publish_tinty(&self, id: &str) -> Result<()> {
        let tinty = Tinty::new();
        let scheme = tinty.scheme(id)?;
        publish_scheme(&scheme)
    }
    fn publish_palette(&self, scheme: &Scheme) -> Result<()> {
        publish_scheme(scheme)
    }
}

fn data_dir() -> Result<PathBuf> {
    let base = dirs::data_dir().ok_or_else(|| LoomError::NotFound("directorio de datos XDG".to_string()))?;
    Ok(base.join("loom"))
}

fn config_dir() -> Result<PathBuf> {
    let base = dirs::config_dir().ok_or_else(|| LoomError::NotFound("directorio de configuración XDG".to_string()))?;
    Ok(base.join("loom"))
}

fn write_atomic(path: &Path, contents: &str) -> Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|e| LoomError::io(parent, e))?; }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, contents).map_err(|e| LoomError::io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| LoomError::io(path, e))
}

fn publish_scheme(scheme: &Scheme) -> Result<()> {
    scheme.validate()?;
    let dir = data_dir()?;
    // YAML (fuente de verdad portable)
    write_atomic(&dir.join("current.yaml"), &scheme.to_tinty_yaml())?;
    // JSON export (para waybar/rofi/scripts/etc.)
    let mut map = serde_json::Map::new();
    map.insert("name".into(), serde_json::Value::String(scheme.name.clone()));
    map.insert("slug".into(), serde_json::Value::String(scheme.slug.clone()));
    map.insert("variant".into(), serde_json::Value::String(scheme.variant.as_str().to_string()));
    let mut colors = serde_json::Map::new();
    for (k, v) in scheme.hex_map() { colors.insert(k, serde_json::Value::String(format!("#{}", v))); }
    map.insert("colors".into(), serde_json::Value::Object(colors));
    let mut out = serde_json::to_string_pretty(&serde_json::Value::Object(map)).map_err(|e| LoomError::Serialization(e.to_string()))?;
    out.push('\n');
    write_atomic(&dir.join("current.json"), &out)?;

    // targets integrados (auto-detect o lista explícita en config)
    let cfg_path = config_dir()?.join("config.toml");
    let mut selected: Option<Vec<String>> = None;
    if let Ok(text) = std::fs::read_to_string(&cfg_path) {
        if let Ok(value) = toml::from_str::<toml::Value>(&text) {
            if let Some(arr) = value.get("targets").and_then(|v| v.as_array()) {
                let list: Vec<String> = arr.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
                if !list.is_empty() { selected = Some(list); }
            }
            // hooks configurados (comandos del usuario, independientes del entorno)
            if let Some(hooks) = value.get("hooks").and_then(|v| v.as_array()) {
                for hook in hooks.iter().filter_map(|v| v.as_str()) {
                    let _ = std::process::Command::new("sh")
                        .args(["-c", hook])
                        .env("LOOM_THEME", &scheme.name)
                        .env("LOOM_THEME_SLUG", &scheme.slug)
                        .env("LOOM_THEME_YAML", dir.join("current.yaml"))
                        .env("LOOM_THEME_JSON", dir.join("current.json"))
                        .status();
                }
            }
        }
    }
    let _ = crate::targets::apply_targets(scheme, selected);
    Ok(())
}

pub fn apply_wallpaper(path: &Path, dry_run: bool) -> Result<ApplyReport> {
    let path = path
        .canonicalize()
        .map_err(|error| LoomError::NotFound(format!("{}: {error}", path.display())))?;
    let name = path.to_str().filter(|_| path.is_file()).ok_or_else(|| {
        LoomError::Usage("Selecciona un archivo de imagen con una ruta UTF-8".into())
    })?;
    if !dry_run {
        let mut applied = false;
        let mut last_err = String::new();

        // 1) comando configurado por el usuario (entorno-agnóstico)
        let cfg_path = config_dir().ok().map(|d| d.join("config.toml"));
        if let Some(cfg_path) = cfg_path {
            if let Ok(text) = std::fs::read_to_string(&cfg_path) {
                if let Ok(value) = toml::from_str::<toml::Value>(&text) {
                    if let Some(cmd) = value.get("wallpaper_cmd").and_then(|v| v.as_str()) {
                        let cmd = cmd.replace("{path}", name);
                        let status = std::process::Command::new("sh").args(["-c", &cmd]).status();
                        match status {
                            Ok(s) if s.success() => applied = true,
                            Ok(s) => last_err = format!("wallpaper_cmd salió con {}", s),
                            Err(e) => last_err = format!("wallpaper_cmd: {e}"),
                        }
                    }
                }
            }
        }

        // 2) Aspire Shell si está presente (motor activo de su sesión)
        if !applied && crate::process::command_exists("aspire-shell") {
            let output = crate::process::run_command("aspire-shell", &["wallpaper", name], Duration::from_secs(10))?;
            if output.success() { applied = true; } else { last_err = format!("aspire-shell: {}", output.stderr_tail(4)); }
        }
        // 3) backends comunes por entorno (auto-detección)
        if !applied {
            if crate::process::command_exists("swww") {
                let _ = crate::process::run_command("swww", &["img", name], Duration::from_secs(10));
                applied = true;
            } else if crate::process::command_exists("awww") {
                let _ = crate::process::run_command("awww", &["img", name], Duration::from_secs(10));
                applied = true;
            } else if crate::process::command_exists("swaybg") {
                let _ = crate::process::run_command("pkill", &["-x", "swaybg"], Duration::from_secs(2));
                let _ = std::process::Command::new("swaybg")
                    .args(["-i", name, "-m", "fill"])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
                applied = true;
            } else if !last_err.is_empty() {
                return Err(LoomError::Engine(last_err));
            } else {
                return Err(LoomError::MissingDependency("no hay backend de fondo (configura wallpaper_cmd o instala swww/swaybg)".into()));
            }
        }
        let _ = applied;
    }
    Ok(ApplyReport {
        name: name.into(),
        origin: "fondo",
        dry_run,
        steps: vec![format!("{}: {name}", if dry_run { "simulado: aplicar fondo" } else { "fondo aplicado" })],
    })
}

/// Compat: "bordes" ya no es específico de Mango; reaplica el tema (exporta/hooks).
pub fn apply_borders(scheme: &Scheme, dry_run: bool) -> Result<ApplyReport> {
    if dry_run {
        return Ok(ApplyReport { name: scheme.name.clone(), origin: "paleta", dry_run: true, steps: vec!["simulado: aplicar tema".into()] });
    }
    publish_scheme(scheme)?;
    Ok(ApplyReport { name: scheme.name.clone(), origin: "paleta", dry_run: false, steps: vec!["tema aplicado (exportado)".into()] })
}

pub fn apply_desktop(source: &Source, options: Options, store: &Store, wallpaper: Option<&Path>) -> Result<ApplyReport> {
    let Some(wallpaper) = wallpaper else { return apply(source, options, store); };
    if options.dry_run {
        let mut report = apply(source, options, store)?;
        report.steps.extend(apply_wallpaper(wallpaper, true)?.steps);
        return Ok(report);
    }
    let _lock = crate::store::lock_file(&store.paths().data.join("desktop.lock"))?;
    apply_desktop_locked(source, options, store, wallpaper)
}

fn resolve_scheme(source: &Source) -> Result<Scheme> {
    match source {
        Source::Palette(scheme) => Ok(scheme.clone()),
        Source::Tinty(id) => Tinty::new().scheme(id),
    }
}

fn apply_desktop_locked(source: &Source, options: Options, store: &Store, wallpaper: &Path) -> Result<ApplyReport> {
    let scheme = resolve_scheme(source)?;
    scheme.validate()?;
    let wallpaper_report = apply_wallpaper(wallpaper, false)?;
    let mut report = apply_with(&LoomPublisher, source, Options { record: false, ..options }, store)?;
    report.steps.extend(wallpaper_report.steps);
    if options.record {
        store.push_history(HistoryEntry {
            timestamp: Store::now(),
            name: source.name(),
            origin: HistoryOrigin::Desktop {
                yaml: scheme.to_tinty_yaml(),
                wallpaper: wallpaper_report.name.into(),
                previous_wallpaper: None,
            },
        })?;
        report.steps.push("historial actualizado".into());
    }
    Ok(report)
}

pub fn apply(source: &Source, options: Options, store: &Store) -> Result<ApplyReport> {
    let _lock = (!options.dry_run)
        .then(|| crate::store::lock_file(&store.paths().data.join("desktop.lock")))
        .transpose()?;
    apply_with(&LoomPublisher, source, options, store)
}


#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Overrides {
    pub semantic: std::collections::BTreeMap<String, String>,
    pub ansi: std::collections::BTreeMap<String, String>,
}
pub fn color_overrides() -> Result<Overrides> { Ok(Overrides::default()) }

pub fn apply_with(publisher: &dyn Publisher, source: &Source, options: Options, store: &Store) -> Result<ApplyReport> {
    if let Source::Palette(scheme) = source { scheme.validate()?; }
    let mut steps = Vec::new();
    if options.dry_run {
        steps.push(format!("simulado: aplicar {} `{}`", source.kind(), source.name()));
    } else {
        match source {
            Source::Tinty(id) => publisher.publish_tinty(id)?,
            Source::Palette(scheme) => publisher.publish_palette(scheme)?,
        }
        steps.push(format!("aplicado {} `{}` (current.yaml/json exportado)", source.kind(), source.name()));
        if options.record {
            let yaml = resolve_scheme(source).map(|s| s.to_tinty_yaml()).unwrap_or_default();
            store.push_history(HistoryEntry { timestamp: Store::now(), name: source.name(), origin: source.origin(&yaml) })?;
            steps.push("historial actualizado".to_string());
        }
    }
    Ok(ApplyReport { name: source.name(), origin: source.kind(), dry_run: options.dry_run, steps })
}

pub fn apply_current(tinty: &Tinty, options: Options, store: &Store) -> Result<ApplyReport> {
    apply_current_with(&LoomPublisher, tinty, options, store)
}

pub fn apply_current_with(publisher: &dyn Publisher, tinty: &Tinty, options: Options, store: &Store) -> Result<ApplyReport> {
    let current = lookup::current(tinty, store)?.ok_or_else(|| {
        LoomError::NotFound("no hay un tema activo; elige uno con `loom theme use <tema>`".to_string())
    })?;
    if options.dry_run { current.theme.load(tinty)?; }
    let source = match current.theme {
        lookup::ThemeRef::Tinty(id) => Source::Tinty(id),
        lookup::ThemeRef::Own(scheme) => Source::Palette(scheme),
    };
    apply_with(publisher, &source, options, store)
}

pub fn revert(steps_back: usize, store: &Store) -> Result<ApplyReport> {
    let _lock = crate::store::lock_file(&store.paths().data.join("desktop.lock"))?;
    revert_with(&LoomPublisher, steps_back, store)
}

pub fn revert_with(publisher: &dyn Publisher, steps_back: usize, store: &Store) -> Result<ApplyReport> {
    let target = store.revert_target(steps_back)?;
    let source = match &target.origin {
        HistoryOrigin::Tinty { id } => Source::Tinty(id.clone()),
        HistoryOrigin::Palette { yaml } | HistoryOrigin::Desktop { yaml, .. } => {
            Source::Palette(Scheme::from_tinty_yaml(yaml)?)
        }
    };
    // si el historial tenía fondo, reaplicarlo también
    if let HistoryOrigin::Desktop { wallpaper, .. } = &target.origin {
        let mut report = apply_with(publisher, &source, Options::default(), store)?;
        if wallpaper.is_file() {
            let w = apply_wallpaper(wallpaper, false)?;
            report.steps.extend(w.steps);
        }
        return Ok(report);
    }
    apply_with(publisher, &source, Options::default(), store)
}

// --- stubs de compatibilidad (legado Aspire) ---
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ConnectedTarget { pub id: String, pub label: String, pub connection: String, pub managed: bool }
pub struct ApplicationTargets;
impl ApplicationTargets { pub const NAMES: &[&str] = &[]; }
pub const DESKTOP_ROLES: &[&str] = &[];
pub fn desktop_roles() -> Vec<&'static str> { vec![] }
pub fn update_color_override(_role: &str, _value: Option<String>) -> Result<()> { Err(LoomError::Usage("no disponible en modo independiente; usa hooks/export".into())) }
pub fn set_color_override(_role: &str, _value: Option<String>) -> Result<()> { Err(LoomError::Usage("no disponible en modo independiente; usa hooks/export".into())) }
pub fn set_template_override(_output: &str, _index: usize, _color: Option<crate::color::Rgb>) -> Result<()> { Err(LoomError::Usage("no disponible en modo independiente; usa hooks/export".into())) }
pub fn publish_color_override(_role: &str, _color: Option<crate::color::Rgb>, _fallback: &Scheme) -> Result<()> { Err(LoomError::Usage("no disponible en modo independiente; usa hooks/export".into())) }
pub fn set_custom_target(_name: &str, _enabled: bool) -> Result<()> { Err(LoomError::Usage("no disponible en modo independiente; usa hooks/export".into())) }
pub fn import_custom_target(_path: &std::path::Path) -> Result<()> { Err(LoomError::Usage("no disponible en modo independiente; usa hooks/export".into())) }
pub fn template_overrides() -> Result<Vec<(String, [String; 16])>> { Ok(vec![]) }
pub fn custom_targets() -> Result<Vec<(String, bool)>> { Ok(vec![]) }
pub fn connected_targets() -> Result<Vec<ConnectedTarget>> { Ok(vec![]) }
pub fn application_targets() -> Result<serde_json::Value> { Ok(serde_json::json!({})) }
pub fn set_application_target(_target: &str, _enabled: bool) -> Result<()> { Err(LoomError::Usage("no disponible en modo independiente; usa hooks/export".into())) }
