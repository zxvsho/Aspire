//! Presentación de resultados: texto humano, JSON y avisos.

use loom_core::error::{LoomError, Result};
use serde_json::Value;
use std::io::Write;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Out {
    pub(crate) json: bool,
    pub(crate) quiet: bool,
    pub(crate) verbose: bool,
}

impl Out {
    /// Dato principal de un comando de lectura: nunca se silencia con --quiet.
    pub(crate) fn data(&self, text: impl AsRef<str>) {
        emit(text.as_ref());
    }

    pub(crate) fn info(&self, text: impl AsRef<str>) {
        if !self.quiet {
            emit(text.as_ref());
        }
    }

    pub(crate) fn detail(&self, text: impl AsRef<str>) {
        if self.verbose && !self.quiet {
            emit(text.as_ref());
        }
    }

    pub(crate) fn warn(&self, text: impl AsRef<str>) {
        if !self.quiet {
            eprintln!("loom: aviso: {}", text.as_ref());
        }
    }

    pub(crate) fn json(&self, value: &Value) -> Result<()> {
        let text = serde_json::to_string_pretty(value)
            .map_err(|error| LoomError::Serialization(error.to_string()))?;
        emit(&text);
        Ok(())
    }
}

pub(crate) fn emit(text: &str) {
    let mut stdout = std::io::stdout().lock();
    let _ = writeln!(stdout, "{text}");
}

pub(crate) fn emit_raw(text: &str) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(text.as_bytes());
    let _ = stdout.flush();
}
