//! `loom status`: resumen de tema, fondo, targets e historial.

use crate::output::Out;
use loom_core::error::Result;
use loom_core::status;
use loom_core::store::Store;
use loom_core::tinty::Tinty;
use serde_json::json;

pub(crate) fn status_command(out: &Out, store: &Store, tinty: &Tinty) -> Result<()> {
    let status = status::collect(store, tinty);
    for warning in &status.warnings {
        out.warn(warning);
    }

    if out.json {
        let overrides = json!({
            "semantic": &status.overrides.semantic,
            "ansi": &status.overrides.ansi,
        });
        return out.json(&json!({
            "current": &status.current,
            "tinty": {
                "available": status.tinty_available,
                "version": &status.tinty_version,
            },
            "wallpaper": &status.wallpaper,
            "own_themes": status.own_themes,
            "favorites": status.favorites,
            "history": status.history,
            "targets": &status.config.targets,
            "live": status.config.live,
            "wallpaper_folder": &status.config.wallpaper_folder,
            "overrides": overrides,
        }));
    }

    match &status.current {
        Some(current) => out.data(format!(
            "tema:      {} ({} · {})",
            current.name, current.source, current.id
        )),
        None => out.data("tema:      ninguno"),
    }
    match &status.tinty_version {
        Some(version) => out.data(format!("tinty:     {version}")),
        None => out.data("tinty:     no disponible"),
    }
    match &status.wallpaper {
        Some(path) => out.data(format!("fondo:     {}", path.display())),
        None => out.data("fondo:     ninguno"),
    }
    out.data(format!("propios:   {}", status.own_themes));
    out.data(format!("favoritos: {}", status.favorites));
    out.data(format!("historial: {}", status.history));
    if status.config.targets.is_empty() {
        out.data("targets:   (ninguno)");
    } else {
        out.data(format!("targets:   {}", status.config.targets.join(", ")));
    }
    out.data(format!(
        "live:      {}",
        if status.config.live { "sí" } else { "no" }
    ));
    out.data(format!(
        "overrides: {} semánticos, {} ANSI",
        status.overrides.semantic.len(),
        status.overrides.ansi.len()
    ));
    Ok(())
}
