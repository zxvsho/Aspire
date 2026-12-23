//! `loom theme …`: listar, elegir, copiar, editar, importar y exportar temas.

use crate::cli::ThemeCommand;
use crate::commands::apply::emit_report;
use crate::commands::util::parse_color;
use crate::output::{emit_raw, Out};
use loom_core::apply::{self, Options, Source};
use loom_core::error::{LoomError, Result};
use loom_core::lookup::{self, ThemeRef};
use loom_core::scheme::display_key;
use loom_core::store::{loom_theme_slug, Store};
use loom_core::tinty::Tinty;
use serde_json::{json, Value};
use std::path::Path;

pub(crate) fn theme_command(
    out: &Out,
    store: &Store,
    tinty: &Tinty,
    action: ThemeCommand,
) -> Result<()> {
    match action {
        ThemeCommand::List => theme_list(out, store, tinty),
        ThemeCommand::Current => theme_current(out, store, tinty),
        ThemeCommand::Use { name } => theme_use(out, store, tinty, &name),
        ThemeCommand::Copy { source, slug } => theme_copy(out, store, tinty, &source, &slug),
        ThemeCommand::Edit {
            source,
            slot,
            color,
        } => theme_edit(out, store, tinty, &source, &slot, &color),
        ThemeCommand::Rename { slug, name } => theme_rename(out, store, &slug, &name),
        ThemeCommand::Delete { slug } => theme_delete(out, store, &slug),
        ThemeCommand::Import { path } => theme_import(out, store, &path),
        ThemeCommand::Export { slug, path } => theme_export(out, store, &slug, path.as_deref()),
        ThemeCommand::Fav { id } => theme_fav(out, store, tinty, &id),
    }
}

fn theme_list(out: &Out, store: &Store, tinty: &Tinty) -> Result<()> {
    let installed = match tinty.list_all() {
        Ok(list) => list,
        Err(error) => {
            out.warn(format!(
                "no se pudieron listar los esquemas de tinty: {error}"
            ));
            Vec::new()
        }
    };
    let own = store.list_themes()?;
    let favorites = store.favorites().schemes;
    let current = lookup::current(tinty, store).ok().flatten();
    let current_id = current
        .as_ref()
        .map(|current| (current.theme.source(), current.theme.id().to_string()));

    out.detail(format!(
        "{} esquemas de tinty, {} temas propios",
        installed.len(),
        own.len()
    ));

    if out.json {
        let mut rows = Vec::new();
        for summary in &installed {
            rows.push(json!({
                "id": summary.id,
                "name": summary.name,
                "author": summary.author,
                "slug": summary.slug,
                "system": summary.system.as_str(),
                "variant": summary.variant.as_str(),
                "source": "tinty",
                "favorite": favorites.iter().any(|favorite| favorite == &summary.id),
                "current": current_id.as_ref().is_some_and(|(source, id)| {
                    *source == "tinty" && id == &summary.id
                }),
            }));
        }
        for scheme in &own {
            rows.push(json!({
                "id": scheme.slug,
                "name": scheme.name,
                "author": scheme.author,
                "slug": scheme.slug,
                "system": scheme.system.as_str(),
                "variant": scheme.variant.as_str(),
                "source": "own",
                "favorite": favorites.iter().any(|favorite| favorite == &scheme.slug),
                "current": current_id.as_ref().is_some_and(|(source, id)| {
                    *source == "own" && id == &scheme.slug
                }),
            }));
        }
        return out.json(&Value::Array(rows));
    }

    let id_width = installed
        .iter()
        .map(|summary| summary.id.chars().count())
        .chain(own.iter().map(|scheme| scheme.slug.chars().count()))
        .max()
        .unwrap_or(0)
        .max(4);
    let name_width = installed
        .iter()
        .map(|summary| summary.name.chars().count())
        .chain(own.iter().map(|scheme| scheme.name.chars().count()))
        .max()
        .unwrap_or(0)
        .max(4);

    for summary in &installed {
        let marker = is_current(&current_id, "tinty", &summary.id);
        let favorite = is_favorite(&favorites, &summary.id);
        out.data(format!(
            "{marker} {:<id_width$}  {:<name_width$}  [tinty]{favorite}",
            summary.id,
            summary.name,
            id_width = id_width,
            name_width = name_width,
            marker = marker,
            favorite = favorite_marker(favorite),
        ));
    }
    for scheme in &own {
        let marker = is_current(&current_id, "own", &scheme.slug);
        let favorite = is_favorite(&favorites, &scheme.slug);
        out.data(format!(
            "{marker} {:<id_width$}  {:<name_width$}  [mío]{favorite}",
            scheme.slug,
            scheme.name,
            id_width = id_width,
            name_width = name_width,
            marker = marker,
            favorite = favorite_marker(favorite),
        ));
    }
    Ok(())
}

fn is_current(current: &Option<(&'static str, String)>, source: &str, id: &str) -> &'static str {
    if current
        .as_ref()
        .is_some_and(|(current_source, current_id)| *current_source == source && current_id == id)
    {
        "*"
    } else {
        " "
    }
}

fn is_favorite(favorites: &[String], id: &str) -> bool {
    favorites.iter().any(|favorite| favorite == id)
}

fn favorite_marker(favorite: bool) -> &'static str {
    if favorite {
        " [fav]"
    } else {
        ""
    }
}

fn theme_current(out: &Out, store: &Store, tinty: &Tinty) -> Result<()> {
    let current = lookup::current(tinty, store)?;
    if out.json {
        let value = match current {
            Some(current) => json!({
                "id": current.theme.id(),
                "name": current.name,
                "source": current.theme.source(),
            }),
            None => Value::Null,
        };
        return out.json(&value);
    }
    match current {
        Some(current) => out.data(current.name),
        None => out.data("ninguno"),
    }
    Ok(())
}

fn theme_use(out: &Out, store: &Store, tinty: &Tinty, name: &str) -> Result<()> {
    let theme = lookup::resolve(name, tinty, store)?;
    let source = match theme {
        ThemeRef::Tinty(id) => Source::Tinty(id),
        ThemeRef::Own(scheme) => Source::Palette(scheme),
    };
    let report = apply::apply(&source, Options::default(), store)?;
    emit_report(out, &report)
}

fn theme_copy(out: &Out, store: &Store, tinty: &Tinty, source: &str, slug: &str) -> Result<()> {
    let slug = loom_theme_slug(slug)?;
    let theme = lookup::resolve(source, tinty, store)?;
    let mut scheme = theme.load(tinty)?;
    let destination = store.theme_path(&slug)?;
    if destination.exists() {
        return Err(LoomError::Conflict(format!(
            "ya existe el tema propio `{slug}`"
        )));
    }
    scheme.slug = slug;
    let path = store.save_theme(&scheme)?;

    if out.json {
        return out.json(&json!({
            "slug": scheme.slug,
            "name": scheme.name,
            "path": path,
        }));
    }
    out.info(format!(
        "guardado {} como `{}`",
        path.display(),
        scheme.slug
    ));
    Ok(())
}

fn theme_edit(
    out: &Out,
    store: &Store,
    tinty: &Tinty,
    source: &str,
    slot: &str,
    color: &str,
) -> Result<()> {
    let color = parse_color(color)?;
    let theme = lookup::resolve(source, tinty, store)?;
    let mut scheme = theme.load(tinty)?;
    scheme.set_color(slot, color)?;

    let duplicated = matches!(theme, ThemeRef::Tinty(_));
    if duplicated {
        let base = if scheme.slug.is_empty() {
            "tema".to_string()
        } else {
            scheme.slug.clone()
        };
        let slug = loom_theme_slug(&base)?;
        if store.theme_path(&slug)?.exists() {
            return Err(LoomError::Conflict(format!(
                "ya existe el tema propio `{slug}`; bórralo o usa `theme copy`"
            )));
        }
        scheme.slug = slug;
    }

    let path = store.save_theme(&scheme)?;
    if out.json {
        return out.json(&json!({
            "slug": scheme.slug,
            "name": scheme.name,
            "path": path,
            "duplicated": duplicated,
        }));
    }
    out.info(format!(
        "{} {} en `{}`",
        if duplicated {
            "duplicado y editado"
        } else {
            "editado"
        },
        display_key(slot),
        scheme.slug
    ));
    Ok(())
}

fn theme_rename(out: &Out, store: &Store, slug: &str, name: &str) -> Result<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(LoomError::Usage(
            "el nombre nuevo no puede estar vacío".to_string(),
        ));
    }
    let mut scheme = store.load_theme(slug)?;
    scheme.name = name.to_string();
    let path = store.save_theme(&scheme)?;

    if out.json {
        return out.json(&json!({ "slug": scheme.slug, "name": scheme.name, "path": path }));
    }
    out.info(format!("renombrado `{}` a «{}»", scheme.slug, scheme.name));
    Ok(())
}

fn theme_delete(out: &Out, store: &Store, slug: &str) -> Result<()> {
    store.delete_theme(slug)?;
    if out.json {
        return out.json(&json!({ "deleted": slug }));
    }
    out.info(format!("borrado el tema propio `{slug}`"));
    Ok(())
}

fn theme_import(out: &Out, store: &Store, path: &Path) -> Result<()> {
    let scheme = store.import_theme(path)?;
    let destination = store.theme_path(&scheme.slug)?;
    if out.json {
        return out.json(&json!({
            "slug": scheme.slug,
            "name": scheme.name,
            "path": destination,
        }));
    }
    out.info(format!(
        "importado «{}» como `{}`",
        scheme.name, scheme.slug
    ));
    Ok(())
}

fn theme_export(out: &Out, store: &Store, slug: &str, path: Option<&Path>) -> Result<()> {
    let scheme = store.load_theme(slug)?;
    let yaml = scheme.to_tinty_yaml();
    match path {
        Some(path) => {
            store.export_theme(slug, path)?;
            if out.json {
                return out.json(&json!({
                    "slug": scheme.slug,
                    "name": scheme.name,
                    "path": path,
                }));
            }
            out.info(format!("exportado `{}` a {}", scheme.slug, path.display()));
        }
        None => {
            if out.json {
                return out.json(&json!({ "slug": scheme.slug, "yaml": yaml }));
            }
            emit_raw(&yaml);
        }
    }
    Ok(())
}

fn theme_fav(out: &Out, store: &Store, tinty: &Tinty, id: &str) -> Result<()> {
    let theme = lookup::resolve(id, tinty, store)?;
    let canonical = theme.id().to_string();
    let added = store.toggle_favorite_scheme(&canonical)?;
    if out.json {
        return out.json(&json!({ "id": canonical, "favorite": added }));
    }
    out.info(if added {
        format!("`{canonical}` añadido a favoritos")
    } else {
        format!("`{canonical}` quitado de favoritos")
    });
    Ok(())
}
