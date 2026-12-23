//! `loom apply` y `loom revert`: publican el tema activo o el anterior.

use crate::cli::{ApplyArgs, Only};
use crate::output::Out;
use loom_core::apply::{self, ApplyReport, Options};
use loom_core::error::{LoomError, Result};
use loom_core::store::Store;
use loom_core::tinty::Tinty;
use serde_json::json;

pub(crate) fn apply_command(
    out: &Out,
    store: &Store,
    tinty: &Tinty,
    args: ApplyArgs,
) -> Result<()> {
    let options = Options {
        dry_run: args.dry_run,
        record: false,
    };
    let report = match (args.only, args.wallpaper.as_deref()) {
        (Some(Only::Wallpaper), Some(path)) => apply::apply_wallpaper(path, args.dry_run)?,
        (Some(Only::Wallpaper), None) => {
            return Err(LoomError::Usage("Indica el archivo con --wallpaper".into()))
        }
        (Some(Only::Palette | Only::Borders), Some(_)) => {
            return Err(LoomError::Usage(
                "--wallpaper no se combina con --only paleta o bordes".into(),
            ))
        }
        (Some(Only::Borders), None) | (None, Some(_)) => {
            let current = loom_core::lookup::current(tinty, store)?
                .ok_or_else(|| LoomError::NotFound("No hay un tema activo".into()))?;
            let scheme = current.theme.load(tinty)?;
            if let Some(path) = args.wallpaper.as_deref() {
                apply::apply_desktop(
                    &apply::Source::Palette(scheme),
                    Options {
                        record: true,
                        ..options
                    },
                    store,
                    Some(path),
                )?
            } else {
                apply::apply_borders(&scheme, args.dry_run)?
            }
        }
        _ => apply::apply_current(tinty, options, store)?,
    };
    emit_report(out, &report)
}

pub(crate) fn revert_command(out: &Out, store: &Store, steps: usize) -> Result<()> {
    if steps == 0 {
        return Err(LoomError::Usage(
            "`loom revert` necesita un número mayor que cero".to_string(),
        ));
    }
    let report = apply::revert(steps, store)?;
    emit_report(out, &report)
}

pub(crate) fn emit_report(out: &Out, report: &ApplyReport) -> Result<()> {
    if out.json {
        return out.json(&json!({
            "name": report.name,
            "origin": report.origin,
            "dry_run": report.dry_run,
            "steps": report.steps,
        }));
    }
    for step in &report.steps {
        out.info(step);
    }
    Ok(())
}
