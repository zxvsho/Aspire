//! Transacción de aplicación de temas: snapshot barato + rollback.
//!
//! El objetivo es que `apply_package` sea «todo o nada»: antes de tocar
//! nada se guarda el contenido de los archivos pequeños que se van a
//! reescribir y el estado (motor, esquema, fuente, iconos, fondo). Si
//! algún paso falla, se restaura todo y se recargan los programas con el
//! tema anterior.
//!
//! El snapshot es en memoria y solo copia archivos de configuración
//! pequeños (unos pocos KB), así que no afecta de forma perceptible a la
//! velocidad de aplicación.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

#[derive(Debug)]
enum Entry {
    /// Archivo regular: `content == None` significa que no existía.
    File {
        path: PathBuf,
        content: Option<Vec<u8>>,
        mode: Option<u32>,
    },
    /// Enlace simbólico: `target == None` significa que no existía.
    Symlink {
        path: PathBuf,
        target: Option<PathBuf>,
    },
}

#[derive(Debug)]
struct Gsetting {
    schema: String,
    key: String,
    value: Option<String>,
}

pub struct Transaction {
    entries: Vec<Entry>,
    seen: std::collections::HashSet<PathBuf>,
    gsettings: Vec<Gsetting>,
    render: Option<crate::theme_engine::RenderJournal>,
}

impl Default for Transaction {
    fn default() -> Self {
        Self::new()
    }
}

impl Transaction {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            seen: std::collections::HashSet::new(),
            gsettings: Vec::new(),
            render: None,
        }
    }

    /// Guarda el estado actual de una ruta (archivo regular, symlink o
    /// inexistente). Llamarlo dos veces con la misma ruta no duplica.
    pub fn snapshot_file(&mut self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref().to_path_buf();
        if !self.seen.insert(path.clone()) {
            return Ok(());
        }
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                let target =
                    Some(std::fs::read_link(&path).with_context(|| {
                        format!("no se pudo leer el enlace {}", path.display())
                    })?);
                self.entries.push(Entry::Symlink { path, target });
            }
            Ok(meta) if meta.file_type().is_file() => {
                let content = Some(std::fs::read(&path).with_context(|| {
                    format!("no se pudo guardar el estado de {}", path.display())
                })?);
                let mode = file_mode(&meta);
                self.entries.push(Entry::File {
                    path,
                    content,
                    mode,
                });
            }
            Ok(_) => {
                // Directorio u otro tipo: no lo tocamos ni lo borramos en
                // un rollback. Se marca como visto para no repetirlo.
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.entries.push(Entry::File {
                    path,
                    content: None,
                    mode: None,
                })
            }
            Err(error) => {
                return Err(error)
                    .with_context(|| format!("no se pudo inspeccionar {}", path.display()))
            }
        }
        Ok(())
    }

    /// Guarda el valor actual de una clave de `gsettings`.
    pub fn snapshot_gsetting(&mut self, schema: &str, key: &str) {
        let value = std::process::Command::new("gsettings")
            .args(["get", schema, key])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .filter(|value| !value.is_empty());
        self.gsettings.push(Gsetting {
            schema: schema.to_string(),
            key: key.to_string(),
            value,
        });
    }

    /// Adjunta el journal del render de plantillas para poder deshacerlo.
    pub fn attach_render(&mut self, journal: crate::theme_engine::RenderJournal) {
        self.render = Some(journal);
    }

    /// Confirma la transacción: conserva los cambios y limpia los
    /// renders antiguos que ya no hacen falta.
    pub fn commit(mut self) {
        if let Some(journal) = self.render.take() {
            journal.finalize();
        }
    }

    /// Deshace todos los cambios guardados. Intenta restaurar todo aunque
    /// algún paso falle y devuelve el primer error encontrado.
    pub fn rollback(mut self) -> Result<()> {
        let mut first_error: Option<anyhow::Error> = None;

        for entry in self.entries.drain(..).rev() {
            let result = match entry {
                Entry::File {
                    path,
                    content,
                    mode,
                } => restore_file(&path, content, mode),
                Entry::Symlink { path, target } => restore_symlink(&path, target),
            };
            if let Err(error) = result {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }

        if let Some(journal) = self.render.take() {
            if let Err(error) = journal.rollback() {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }

        for setting in &self.gsettings {
            if let Some(value) = &setting.value {
                let _ = std::process::Command::new("gsettings")
                    .args(["set", &setting.schema, &setting.key, value])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
        }

        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

fn restore_file(path: &Path, content: Option<Vec<u8>>, mode: Option<u32>) -> Result<()> {
    match content {
        Some(bytes) => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("no se pudo crear {}", parent.display()))?;
            }
            // Quita un symlink/archivo previo para no escribir a través de él.
            if std::fs::symlink_metadata(path).is_ok() {
                let _ = std::fs::remove_file(path);
            }
            std::fs::write(path, bytes)
                .with_context(|| format!("no se pudo restaurar {}", path.display()))?;
            #[cfg(unix)]
            if let Some(mode) = mode {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
            }
            Ok(())
        }
        None => {
            match std::fs::symlink_metadata(path) {
                Ok(meta) if meta.file_type().is_dir() => std::fs::remove_dir_all(path)
                    .with_context(|| format!("no se pudo eliminar {}", path.display()))?,
                Ok(_) => std::fs::remove_file(path)
                    .with_context(|| format!("no se pudo eliminar {}", path.display()))?,
                Err(_) => {}
            }
            Ok(())
        }
    }
}

fn restore_symlink(path: &Path, target: Option<PathBuf>) -> Result<()> {
    match target {
        Some(target) => {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).ok();
            }
            match std::fs::symlink_metadata(path) {
                Ok(meta) if meta.file_type().is_dir() => {
                    let _ = std::fs::remove_dir_all(path);
                }
                Ok(_) => {
                    let _ = std::fs::remove_file(path);
                }
                Err(_) => {}
            }
            #[cfg(unix)]
            std::os::unix::fs::symlink(&target, path)
                .with_context(|| format!("no se pudo restaurar el enlace {}", path.display()))?;
            Ok(())
        }
        None => {
            match std::fs::symlink_metadata(path) {
                Ok(meta) if meta.file_type().is_dir() => {
                    let _ = std::fs::remove_dir_all(path);
                }
                Ok(_) => {
                    let _ = std::fs::remove_file(path);
                }
                Err(_) => {}
            }
            Ok(())
        }
    }
}

#[cfg(unix)]
fn file_mode(meta: &std::fs::Metadata) -> Option<u32> {
    use std::os::unix::fs::PermissionsExt;
    Some(meta.permissions().mode())
}

#[cfg(not(unix))]
fn file_mode(_meta: &std::fs::Metadata) -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir() -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("aspire-tx-{}-{stamp}", std::process::id()))
    }

    #[test]
    fn restores_files_symlinks_and_absent_paths() {
        let dir = test_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.conf");
        std::fs::write(&file, b"old").unwrap();
        let link = dir.join("link");
        std::os::unix::fs::symlink("/tmp/target", &link).unwrap();
        let absent = dir.join("new.conf");

        let mut tx = Transaction::new();
        tx.snapshot_file(&file).unwrap();
        tx.snapshot_file(&link).unwrap();
        tx.snapshot_file(&absent).unwrap();

        std::fs::write(&file, b"new").unwrap();
        std::fs::remove_file(&link).unwrap();
        std::fs::write(&absent, b"created").unwrap();

        tx.rollback().unwrap();

        assert_eq!(std::fs::read(&file).unwrap(), b"old");
        assert_eq!(
            std::fs::read_link(&link).unwrap(),
            PathBuf::from("/tmp/target")
        );
        assert!(!absent.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
