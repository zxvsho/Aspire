//! Aplicación de esquemas e historial.
//!
//! Loom mantiene temas YAML locales y delega su activación y los fondos a
//! Aspire Shell.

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
    /// Esquema heredado instalado en Tinty; Aspire Shell lo aplica tras cargarlo.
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

fn write_atomic(path: &Path, contents: &str) -> Result<()> {
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).map_err(|e| LoomError::io(parent, e))?; }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, contents).map_err(|e| LoomError::io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| LoomError::io(path, e))
}

fn apply_with_shell(shell: &Path, yaml: &Path) -> Result<()> {
    let shell = shell.to_string_lossy();
    let yaml = yaml.to_string_lossy();
    crate::process::run_checked(
        shell.as_ref(),
        &["theme", "yaml", yaml.as_ref()],
        Duration::from_secs(15),
    )
    .map_err(|error| LoomError::Engine(format!("Aspire Shell no pudo aplicar la paleta: {error}")))?;
    Ok(())
}

fn publish_scheme(scheme: &Scheme) -> Result<()> {
    scheme.validate()?;
    let dir = data_dir()?;
    // YAML portable que Aspire Shell consume directamente.
    write_atomic(&dir.join("current.yaml"), &scheme.to_tinty_yaml())?;

    // Aspire Shell es el único componente que aplica la paleta.
    let yaml = dir.join("current.yaml");
    let aspire_shell = dirs::home_dir()
        .map(|home| home.join(".local/bin/aspire-shell"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| std::path::PathBuf::from("aspire-shell"));
    apply_with_shell(&aspire_shell, &yaml)?;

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
        let aspire_shell = dirs::home_dir()
            .map(|home| home.join(".local/bin/aspire-shell"))
            .filter(|candidate| candidate.is_file())
            .unwrap_or_else(|| std::path::PathBuf::from("aspire-shell"));
        let output = crate::process::run_command(
            aspire_shell.to_string_lossy().as_ref(),
            &["wallpaper", name],
            Duration::from_secs(10),
        )?;
        if !output.success() {
            return Err(LoomError::Engine(format!("Aspire Shell: {}", output.stderr_tail(4))));
        }
    }
    Ok(ApplyReport {
        name: name.into(),
        origin: "fondo",
        dry_run,
        steps: vec![format!("{}: {name}", if dry_run { "simulado: aplicar fondo" } else { "fondo aplicado" })],
    })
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
        steps.push(format!("aplicado {} `{}` (current.yaml exportado)", source.kind(), source.name()));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_apply_reports_aspire_shell_failures() {
        let error = apply_with_shell(Path::new("/bin/false"), Path::new("/tmp/theme with spaces.yaml"))
            .expect_err("un fallo de Aspire Shell no debe parecer una aplicación exitosa");
        assert!(error.to_string().contains("Aspire Shell no pudo aplicar la paleta"));
    }
}
