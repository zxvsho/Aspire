//! Resolución de nombres de tema entre tinty y «Míos».
//!
//! Acepta un id de tinty (`base16-gruvbox-dark-hard`), un slug o un nombre, y
//! devuelve un único tema. Si la coincidencia parcial es ambigua se enumeran
//! las candidatas en vez de elegir una al azar.

use crate::error::{LoomError, Result};
use crate::scheme::Scheme;
use crate::store::{HistoryOrigin, Store};
use crate::tinty::{SchemeSummary, Tinty};

/// Referencia a un tema sin cargar su YAML.
#[derive(Debug, Clone, PartialEq)]
pub enum ThemeRef {
    /// Esquema instalado en tinty, por id.
    Tinty(String),
    /// Tema propio de Loom, ya cargado.
    Own(Scheme),
}

impl ThemeRef {
    pub fn id(&self) -> &str {
        match self {
            Self::Tinty(id) => id,
            Self::Own(scheme) => &scheme.slug,
        }
    }

    pub fn source(&self) -> &'static str {
        match self {
            Self::Tinty(_) => "tinty",
            Self::Own(_) => "own",
        }
    }

    /// Carga el esquema completo (los propios ya vienen cargados).
    pub fn load(&self, tinty: &Tinty) -> Result<Scheme> {
        match self {
            Self::Tinty(id) => tinty.scheme(id),
            Self::Own(scheme) => Ok(scheme.clone()),
        }
    }

    pub fn from_origin(origin: &HistoryOrigin) -> Result<Self> {
        match origin {
            HistoryOrigin::Tinty { id } => Ok(Self::Tinty(id.clone())),
            HistoryOrigin::Palette { yaml } | HistoryOrigin::Desktop { yaml, .. } => {
                Ok(Self::Own(Scheme::from_tinty_yaml(yaml)?))
            }
        }
    }
}

/// Tema activo según Loom: el último aplicado o, si nunca aplicó, el actual de
/// tinty.
#[derive(Debug, Clone, PartialEq)]
pub struct CurrentTheme {
    pub theme: ThemeRef,
    pub name: String,
}

pub fn current(tinty: &Tinty, store: &Store) -> Result<Option<CurrentTheme>> {
    if let Some(entry) = store.history().last() {
        return Ok(Some(CurrentTheme {
            theme: ThemeRef::from_origin(&entry.origin)?,
            name: entry.name.clone(),
        }));
    }
    Ok(tinty.current()?.map(|id| CurrentTheme {
        name: id.clone(),
        theme: ThemeRef::Tinty(id),
    }))
}

/// Resuelve una consulta contra los temas propios y los de tinty.
pub fn resolve(query: &str, tinty: &Tinty, store: &Store) -> Result<ThemeRef> {
    let query = query.trim();
    if query.is_empty() {
        return Err(LoomError::InvalidScheme(
            "el nombre del tema no puede estar vacío".to_string(),
        ));
    }

    let own = store.list_themes()?;
    if let Some(scheme) = own.iter().find(|scheme| scheme.slug == query) {
        return Ok(ThemeRef::Own(scheme.clone()));
    }

    let installed = match tinty.list_all() {
        Err(LoomError::MissingDependency(_)) if !own.is_empty() => Vec::new(),
        result => result?,
    };
    if let Some(summary) = installed.iter().find(|summary| summary.id == query) {
        return Ok(ThemeRef::Tinty(summary.id.clone()));
    }
    if let Some(summary) = installed
        .iter()
        .find(|summary| !summary.slug.is_empty() && summary.slug == query)
    {
        return Ok(ThemeRef::Tinty(summary.id.clone()));
    }

    let lower = query.to_ascii_lowercase();
    let mut matches = exact_matches(&lower, &own, &installed);
    if matches.is_empty() {
        matches = partial_matches(&lower, &own, &installed);
    }
    deduplicate(&mut matches);

    match matches.len() {
        0 => Err(LoomError::NotFound(format!(
            "ningún tema coincide con `{query}`"
        ))),
        1 => Ok(matches.remove(0)),
        _ => Err(ambiguous(query, &matches)),
    }
}

fn exact_matches(lower: &str, own: &[Scheme], installed: &[SchemeSummary]) -> Vec<ThemeRef> {
    let mut matches = Vec::new();
    for scheme in own {
        if scheme.slug.to_ascii_lowercase() == lower || scheme.name.to_ascii_lowercase() == lower {
            matches.push(ThemeRef::Own(scheme.clone()));
        }
    }
    for summary in installed {
        if summary.id.to_ascii_lowercase() == lower
            || summary.slug.to_ascii_lowercase() == lower
            || summary.name.to_ascii_lowercase() == lower
        {
            matches.push(ThemeRef::Tinty(summary.id.clone()));
        }
    }
    matches
}

fn partial_matches(lower: &str, own: &[Scheme], installed: &[SchemeSummary]) -> Vec<ThemeRef> {
    let mut matches = Vec::new();
    for scheme in own {
        if scheme.slug.to_ascii_lowercase().contains(lower)
            || scheme.name.to_ascii_lowercase().contains(lower)
        {
            matches.push(ThemeRef::Own(scheme.clone()));
        }
    }
    for summary in installed {
        if summary.id.to_ascii_lowercase().contains(lower)
            || summary.slug.to_ascii_lowercase().contains(lower)
            || summary.name.to_ascii_lowercase().contains(lower)
        {
            matches.push(ThemeRef::Tinty(summary.id.clone()));
        }
    }
    matches
}

fn deduplicate(matches: &mut Vec<ThemeRef>) {
    let mut seen = std::collections::HashSet::new();
    matches.retain(|theme| seen.insert((theme.source(), theme.id().to_string())));
}

fn ambiguous(query: &str, matches: &[ThemeRef]) -> LoomError {
    let candidates = matches
        .iter()
        .take(8)
        .map(|theme| format!("{} ({})", theme.id(), theme.source()))
        .collect::<Vec<_>>()
        .join(", ");
    let suffix = if matches.len() > 8 { ", …" } else { "" };
    LoomError::Ambiguous {
        query: query.to_string(),
        candidates: format!("{candidates}{suffix}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgb;
    use crate::scheme::{System, Variant};
    use crate::store::Paths;
    use std::collections::BTreeMap;
    use std::os::unix::fs::PermissionsExt;

    fn own_scheme(slug: &str, name: &str) -> Scheme {
        let mut colors = BTreeMap::new();
        for slot in System::Base16.slots() {
            colors.insert((*slot).to_string(), Rgb::new(0x10, 0x20, 0x30));
        }
        Scheme {
            name: name.to_string(),
            slug: slug.to_string(),
            author: "Loom".to_string(),
            description: String::new(),
            system: System::Base16,
            variant: Variant::Dark,
            colors,
        }
    }

    fn fake_tinty(directory: &std::path::Path) -> String {
        let path = directory.join("tinty-fake");
        let json = r#"[
            {"id":"base16-gruvbox-dark-hard","name":"Gruvbox Dark Hard","author":"A","system":"base16","variant":"dark","slug":"gruvbox-dark-hard"},
            {"id":"base24-rose-pine","name":"Rosé Pine","author":"B","system":"base24","variant":"dark","slug":"rose-pine"},
            {"id":"base16-otro-rose","name":"Otro Rosé","author":"C","system":"base16","variant":"light","slug":"otro-rose"}
        ]"#;
        let body = format!(
            "#!/bin/sh\ncase \"$1\" in\n  list) printf '%s' '{json}' ;;\n  current) echo 'base16-gruvbox-dark-hard' ;;\n  *) exit 9 ;;\nesac\n"
        );
        std::fs::write(&path, body).expect("escribir el script");
        let mut permissions = std::fs::metadata(&path)
            .expect("metadata del script")
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).expect("permisos del script");
        path.to_string_lossy().into_owned()
    }

    fn fixture() -> (tempfile::TempDir, Store, Tinty) {
        let directory = tempfile::tempdir().expect("tempdir");
        let store = Store::with_paths(Paths::at(directory.path()));
        store
            .save_theme(&own_scheme("mi-tema", "Mi Tema"))
            .expect("tema propio");
        let tinty =
            Tinty::with_program(fake_tinty(directory.path())).with_data_dir(directory.path());
        (directory, store, tinty)
    }

    #[test]
    fn resolves_exact_own_slug_and_tinty_ids() {
        let (_directory, store, tinty) = fixture();
        assert_eq!(
            resolve("mi-tema", &tinty, &store).expect("propio"),
            ThemeRef::Own(own_scheme("mi-tema", "Mi Tema"))
        );
        assert_eq!(
            resolve("base16-gruvbox-dark-hard", &tinty, &store).expect("tinty"),
            ThemeRef::Tinty("base16-gruvbox-dark-hard".to_string())
        );
        assert_eq!(
            resolve("gruvbox-dark-hard", &tinty, &store).expect("slug tinty"),
            ThemeRef::Tinty("base16-gruvbox-dark-hard".to_string())
        );
    }

    #[test]
    fn resolves_unique_partial_and_rejects_ambiguity() {
        let (_directory, store, tinty) = fixture();
        assert_eq!(
            resolve("MI-TEMA", &tinty, &store).expect("sin distinguir mayúsculas"),
            ThemeRef::Own(own_scheme("mi-tema", "Mi Tema"))
        );
        assert_eq!(
            resolve("gruvbox", &tinty, &store).expect("parcial único"),
            ThemeRef::Tinty("base16-gruvbox-dark-hard".to_string())
        );
        assert!(matches!(
            resolve("rose", &tinty, &store),
            Err(LoomError::Ambiguous { .. })
        ));
        assert!(matches!(
            resolve("no-existe", &tinty, &store),
            Err(LoomError::NotFound(_))
        ));
    }

    #[test]
    fn current_prefers_history_then_tinty() {
        let (_directory, store, tinty) = fixture();
        assert_eq!(
            current(&tinty, &store)
                .expect("actual")
                .expect("tinty actual")
                .name,
            "base16-gruvbox-dark-hard"
        );

        store
            .push_history(crate::store::HistoryEntry {
                timestamp: 1,
                name: "Mi Tema".to_string(),
                origin: HistoryOrigin::Palette {
                    yaml: own_scheme("mi-tema", "Mi Tema").to_tinty_yaml(),
                },
            })
            .expect("historial");
        let current = current(&tinty, &store).expect("actual").expect("histórico");
        assert_eq!(current.name, "Mi Tema");
        assert_eq!(current.theme.source(), "own");
    }

    #[test]
    fn loads_the_scheme_of_each_kind() {
        let (directory, store, tinty) = fixture();
        let tinty_root = directory
            .path()
            .join("tinted-theming")
            .join("tinty")
            .join("scheme-repos")
            .join("schemes")
            .join("base16");
        std::fs::create_dir_all(&tinty_root).expect("dir tinty");
        std::fs::write(
            tinty_root.join("gruvbox-dark-hard.yaml"),
            own_scheme("gruvbox-dark-hard", "Gruvbox").to_tinty_yaml(),
        )
        .expect("yaml tinty");

        let theme = resolve("gruvbox", &tinty, &store).expect("resolver");
        let scheme = theme.load(&tinty).expect("cargar");
        assert_eq!(scheme.slug, "gruvbox-dark-hard");
    }
}
