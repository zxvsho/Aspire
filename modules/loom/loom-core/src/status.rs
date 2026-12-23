//! Resumen del estado de Loom para `loom status`.

use crate::apply::{self, Overrides};
use crate::lookup;
use crate::store::{Config, Store};
use crate::tinty::Tinty;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CurrentStatus {
    pub id: String,
    pub name: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Status {
    pub current: Option<CurrentStatus>,
    pub tinty_available: bool,
    pub tinty_version: Option<String>,
    pub wallpaper: Option<PathBuf>,
    pub own_themes: usize,
    pub favorites: usize,
    pub history: usize,
    pub config: Config,
    pub overrides: Overrides,
    pub warnings: Vec<String>,
}

/// Nunca falla: los problemas parciales se acumulan en `warnings` para que el
/// resumen siga siendo útil con tinty ausente o un archivo roto.
pub fn collect(store: &Store, tinty: &Tinty) -> Status {
    let mut warnings = Vec::new();

    let current = match lookup::current(tinty, store) {
        Ok(current) => current.map(|current| CurrentStatus {
            id: current.theme.id().to_string(),
            name: current.name,
            source: current.theme.source().to_string(),
        }),
        Err(error) => {
            warnings.push(format!("tema actual: {error}"));
            None
        }
    };

    let tinty_available = tinty.is_available();
    let tinty_version = match tinty.version() {
        Ok(version) => Some(version),
        Err(error) => {
            if tinty_available {
                warnings.push(format!("tinty: {error}"));
            }
            None
        }
    };

    let own_themes = match store.list_themes() {
        Ok(themes) => themes.len(),
        Err(error) => {
            warnings.push(format!("temas propios: {error}"));
            0
        }
    };

    let favorites = store.favorites();
    let loaded = store.load_config();
    if let Some(warning) = loaded.warning {
        warnings.push(warning);
    }
    let overrides = match apply::color_overrides() {
        Ok(overrides) => overrides,
        Err(error) => {
            warnings.push(format!("overrides: {error}"));
            Overrides::default()
        }
    };

    Status {
        current,
        tinty_available,
        tinty_version,
        wallpaper: None,
        own_themes,
        favorites: favorites.schemes.len() + favorites.wallpapers.len(),
        history: store.history().len(),
        config: loaded.config,
        overrides,
        warnings,
    }
}
