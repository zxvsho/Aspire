//! Errores tipados de `loom-core`.

use std::path::PathBuf;

/// Error de Loom. Todo el crate devuelve este tipo; `anyhow` solo se usa en
/// los binarios, nunca aquí.
#[derive(Debug, thiserror::Error)]
pub enum LoomError {
    #[error("falta la dependencia externa `{0}`")]
    MissingDependency(String),

    #[error("el comando `{program}` superó el tiempo límite de {millis} ms")]
    Timeout { program: String, millis: u64 },

    #[error("el comando `{program}` falló (estado {status}): {stderr}")]
    CommandFailed {
        program: String,
        status: i32,
        stderr: String,
    },

    #[error("la salida de `{program}` superó el límite de {limit} bytes")]
    OutputTooLarge { program: String, limit: usize },

    #[error("esquema inválido: {0}")]
    InvalidScheme(String),

    #[error("paleta inválida: {0}")]
    InvalidPalette(String),

    #[error("no se encontró: {0}")]
    NotFound(String),

    #[error("`{query}` coincide con varios temas: {candidates}")]
    Ambiguous { query: String, candidates: String },

    #[error("{0}")]
    Conflict(String),

    #[error("{0}")]
    Usage(String),

    #[error("error de red: {0}")]
    Network(String),

    #[error("configuración inválida en {path}: {message}")]
    InvalidConfig { path: PathBuf, message: String },

    #[error("no se pudo leer o escribir {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error(transparent)]
    IoPlain(#[from] std::io::Error),

    #[error("no se pudo (de)serializar: {0}")]
    Serialization(String),

    #[error("el motor de temas falló: {0}")]
    Engine(String),

    #[error("{0}")]
    Other(String),
}

impl LoomError {
    /// Adjunta la ruta a un error de E/S.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}

pub type Result<T> = std::result::Result<T, LoomError>;
