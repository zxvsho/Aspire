//! Cliente de tinty con timeout propio.
//!
//! No se inventan flags: los subcomandos y argumentos usados aquí se
//! verificaron contra `tinty --help` (tinty 0.35.0).

use crate::color::Rgb;
use crate::error::{LoomError, Result};
use crate::process::{self, CommandOutput, EXTERNAL_TIMEOUT};
use crate::scheme::{Scheme, System, Variant};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

/// Resumen de un esquema instalado en tinty (`tinty list --json`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemeSummary {
    pub id: String,
    pub name: String,
    pub author: String,
    pub slug: String,
    pub system: System,
    pub variant: Variant,
}

/// Cliente del binario `tinty`.
#[derive(Debug, Clone)]
pub struct Tinty {
    program: String,
    timeout: Duration,
    output_limit: usize,
    data_dir: Option<std::path::PathBuf>,
}

const JSON_OUTPUT_LIMIT: usize = 8 * 1024 * 1024;

impl Default for Tinty {
    fn default() -> Self {
        Self::new()
    }
}

impl Tinty {
    pub fn new() -> Self {
        Self {
            program: "tinty".to_string(),
            timeout: EXTERNAL_TIMEOUT,
            output_limit: JSON_OUTPUT_LIMIT,
            data_dir: dirs::data_dir(),
        }
    }

    /// Cliente con otro binario (tests o instalaciones no estándar).
    pub fn with_program(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            timeout: EXTERNAL_TIMEOUT,
            output_limit: JSON_OUTPUT_LIMIT,
            data_dir: dirs::data_dir(),
        }
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn with_output_limit(mut self, limit: usize) -> Self {
        self.output_limit = limit;
        self
    }

    /// Fija el directorio de datos de tinty (el que contiene
    /// `tinted-theming/tinty`). Útil para tests con un HOME temporal.
    pub fn with_data_dir(mut self, data_dir: impl Into<std::path::PathBuf>) -> Self {
        self.data_dir = Some(data_dir.into());
        self
    }

    /// ¿Está tinty disponible en `PATH` (o en la ruta absoluta indicada)?
    pub fn is_available(&self) -> bool {
        let path = Path::new(&self.program);
        if path.is_absolute() {
            return path.is_file();
        }
        process::which(&self.program).is_some()
    }

    /// Versión informada por `tinty --version`.
    pub fn version(&self) -> Result<String> {
        let output = self.run(&["--version"])?;
        Ok(output.stdout.trim().to_string())
    }

    /// Esquemas instalados, incluidos los del repositorio.
    pub fn list(&self) -> Result<Vec<SchemeSummary>> {
        self.list_with(&["list", "--json"])
    }

    /// Esquemas personalizados (`tinty list --json --custom-schemes`).
    pub fn list_custom(&self) -> Result<Vec<SchemeSummary>> {
        self.list_with(&["list", "--json", "--custom-schemes"])
    }

    /// Todos los esquemas: repositorio + personalizados.
    ///
    /// Los personalizados se identifican por el nombre del archivo (lo que
    /// `tinty list --custom-schemes` muestra y lo que `aspire-core` resuelve),
    /// no por el slug interno del YAML: tinty puede repetir un slug del
    /// repositorio y entonces el id del JSON apuntaría al esquema equivocado.
    pub fn list_all(&self) -> Result<Vec<SchemeSummary>> {
        let mut all = self.list()?;
        for summary in self.custom_summaries()? {
            if !all.iter().any(|existing| existing.id == summary.id) {
                all.push(summary);
            }
        }
        all.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(all)
    }

    fn custom_summaries(&self) -> Result<Vec<SchemeSummary>> {
        Ok(self
            .custom_schemes()?
            .into_iter()
            .map(|(id, scheme)| summary_from_scheme(id, scheme))
            .collect())
    }

    fn custom_schemes(&self) -> Result<Vec<(String, Scheme)>> {
        let mut schemes = Vec::new();
        for id in self.list_custom_names()? {
            if let Ok(scheme) = self.scheme(&id) {
                schemes.push((id, scheme));
            }
        }
        Ok(schemes)
    }

    /// Catálogo con colores ya incluidos por Tinty en la respuesta JSON.
    pub fn list_previews(&self) -> Result<Vec<(SchemeSummary, Vec<Rgb>)>> {
        let mut previews: std::collections::BTreeMap<_, _> = self
            .read_list(&["list", "--json"])?
            .into_iter()
            .map(|mut row| {
                let colors = std::mem::take(&mut row.palette);
                let summary = row.into_summary();
                let rgb = summary
                    .system
                    .slots()
                    .iter()
                    .map(|slot| {
                        colors
                            .get(*slot)
                            .and_then(|color| Rgb::from_hex(&color.hex_str))
                    })
                    .collect::<Option<Vec<_>>>()
                    .or_else(|| {
                        self.scheme(&summary.id)
                            .ok()
                            .map(|scheme| scheme_colors(&scheme))
                    })
                    .unwrap_or_default();
                (summary.id.clone(), (summary, rgb))
            })
            .collect();
        // Tinty devuelve un error al listar personalizados si nunca se creó
        // su carpeta; el catálogo del repositorio sigue disponible.
        if self
            .data_root()
            .is_ok_and(|root| root.join("custom-schemes").exists())
        {
            for (id, scheme) in self.custom_schemes()? {
                let colors = scheme_colors(&scheme);
                let summary = summary_from_scheme(id, scheme);
                previews.insert(summary.id.clone(), (summary, colors));
            }
        }
        Ok(previews.into_values().collect())
    }

    /// Ids de esquemas personalizados tal y como los lista `tinty apply`
    /// (`tinty list --custom-schemes`), basados en el nombre del archivo.
    pub fn list_custom_names(&self) -> Result<Vec<String>> {
        let output = self.run(&["list", "--custom-schemes"])?;
        Ok(output
            .stdout
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect())
    }

    /// Ruta del YAML de un esquema instalado (custom o repositorio).
    pub fn scheme_path(&self, id: &str) -> Result<std::path::PathBuf> {
        let (system_raw, name) = id.split_once('-').ok_or_else(|| {
            LoomError::InvalidScheme(format!("id de esquema tinty no válido: {id}"))
        })?;
        let system = System::parse(system_raw).ok_or_else(|| {
            LoomError::InvalidScheme(format!("sistema tinty no soportado en `{id}`"))
        })?;
        if !valid_scheme_name(name) {
            return Err(LoomError::InvalidScheme(format!(
                "nombre de esquema no válido en `{id}`"
            )));
        }
        let root = self.data_root()?;

        let custom = root
            .join("custom-schemes")
            .join(system.as_str())
            .join(format!("{name}.yaml"));
        if custom.is_file() {
            return Ok(custom);
        }

        let repository = root
            .join("scheme-repos")
            .join("schemes")
            .join(system.as_str())
            .join(format!("{name}.yaml"));
        if repository.is_file() {
            return Ok(repository);
        }

        // Los ids de `list --json --custom-schemes` usan el slug interno del
        // YAML, que puede no coincidir con el nombre del archivo.
        let directory = root.join("custom-schemes").join(system.as_str());
        if let Ok(entries) = std::fs::read_dir(&directory) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|extension| extension.to_str()) != Some("yaml") {
                    continue;
                }
                if path.file_stem().and_then(|stem| stem.to_str()) == Some(name) {
                    return Ok(path);
                }
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                if let Ok(scheme) = Scheme::from_tinty_yaml(&text) {
                    if scheme.slug == name {
                        return Ok(path);
                    }
                }
            }
        }

        Err(LoomError::NotFound(format!(
            "esquema tinty no encontrado: {id}"
        )))
    }

    /// Carga el YAML de un esquema instalado.
    pub fn scheme(&self, id: &str) -> Result<Scheme> {
        let path = self.scheme_path(id)?;
        let text = std::fs::read_to_string(&path).map_err(|error| LoomError::io(&path, error))?;
        Scheme::from_tinty_yaml(&text)
    }

    fn data_root(&self) -> Result<std::path::PathBuf> {
        self.data_dir
            .as_ref()
            .map(|directory| directory.join("tinted-theming").join("tinty"))
            .ok_or_else(|| {
                LoomError::NotFound(
                    "no se pudo determinar el directorio de datos de tinty".to_string(),
                )
            })
    }

    /// Esquema aplicado actualmente, si lo hay.
    pub fn current(&self) -> Result<Option<String>> {
        let output = self.run(&["current"])?;
        let name = output.stdout.trim();
        Ok(if name.is_empty() {
            None
        } else {
            Some(name.to_string())
        })
    }

    /// Genera un esquema desde una imagen sin guardarlo en tinty.
    pub fn generate(&self, image: &Path, system: System, variant: Variant) -> Result<Scheme> {
        if !image.is_file() {
            return Err(LoomError::NotFound(format!(
                "la imagen no existe: {}",
                image.display()
            )));
        }
        let image = image.to_string_lossy();
        let output = self.run(&[
            "generate-scheme",
            image.as_ref(),
            "--system",
            system.as_str(),
            "--variant",
            variant.as_str(),
        ])?;
        Scheme::from_tinty_yaml(&output.stdout)
    }

    /// Aplica un esquema por nombre (`tinty apply <esquema>`).
    pub fn apply(&self, scheme: &str) -> Result<()> {
        if !valid_scheme_name(scheme) {
            return Err(LoomError::InvalidScheme(format!(
                "nombre de esquema no válido: {scheme}"
            )));
        }
        self.run(&["apply", scheme])?;
        Ok(())
    }

    /// Detalle de un esquema (`tinty info <esquema>`).
    pub fn info(&self, scheme: &str) -> Result<String> {
        if !valid_scheme_name(scheme) {
            return Err(LoomError::InvalidScheme(format!(
                "nombre de esquema no válido: {scheme}"
            )));
        }
        Ok(self.run(&["info", scheme])?.stdout)
    }

    fn run(&self, args: &[&str]) -> Result<CommandOutput> {
        process::run_checked_with_limit(&self.program, args, self.timeout, self.output_limit)
    }

    fn list_with(&self, args: &[&str]) -> Result<Vec<SchemeSummary>> {
        Ok(self
            .read_list(args)?
            .into_iter()
            .map(JsonScheme::into_summary)
            .collect())
    }

    fn read_list(&self, args: &[&str]) -> Result<Vec<JsonScheme>> {
        let output = self.run(args)?;
        if output.truncated {
            return Err(LoomError::OutputTooLarge {
                program: self.program.clone(),
                limit: self.output_limit,
            });
        }
        serde_json::from_str(&output.stdout).map_err(|error| {
            LoomError::Serialization(format!("respuesta de tinty list --json: {error}"))
        })
    }
}

fn scheme_colors(scheme: &Scheme) -> Vec<Rgb> {
    scheme
        .system
        .slots()
        .iter()
        .filter_map(|slot| scheme.get(slot))
        .collect()
}

fn summary_from_scheme(id: String, scheme: Scheme) -> SchemeSummary {
    SchemeSummary {
        id,
        name: scheme.name,
        author: scheme.author,
        slug: scheme.slug,
        system: scheme.system,
        variant: scheme.variant,
    }
}

#[derive(Debug, Deserialize)]
struct JsonScheme {
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    system: String,
    #[serde(default)]
    variant: String,
    #[serde(default)]
    palette: HashMap<String, JsonColor>,
}

#[derive(Debug, Deserialize)]
struct JsonColor {
    #[serde(default)]
    hex_str: String,
}

impl JsonScheme {
    fn into_summary(self) -> SchemeSummary {
        SchemeSummary {
            id: self.id,
            name: self.name,
            author: self.author,
            slug: self.slug,
            system: System::parse(&self.system).unwrap_or(System::Base16),
            variant: Variant::parse(&self.variant).unwrap_or(Variant::Dark),
        }
    }
}

/// Los nombres de tinty solo admiten ASCII alfanumérico, `-` y `_`.
pub fn valid_scheme_name(scheme: &str) -> bool {
    !scheme.is_empty()
        && scheme
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const GENERATED: &str = r##"
system: "base16"
name: "Generado"
slug: "generado"
author: "Tinty"
variant: "dark"
palette:
  base00: "#101010"
  base01: "#202020"
  base02: "#303030"
  base03: "#404040"
  base04: "#505050"
  base05: "#f0f0f0"
  base06: "#ffffff"
  base07: "#ffffff"
  base08: "#ff0000"
  base09: "#ff8800"
  base0A: "#ffff00"
  base0B: "#00ff00"
  base0C: "#00ffff"
  base0D: "#0088ff"
  base0E: "#ff00ff"
  base0F: "#884400"
"##;

    fn fake_tinty(directory: &Path, body: &str) -> String {
        let path = directory.join("tinty-fake");
        std::fs::write(&path, body).expect("escribir el script");
        let mut permissions = std::fs::metadata(&path)
            .expect("metadata del script")
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).expect("permisos del script");
        path.to_string_lossy().into_owned()
    }

    fn success_script() -> String {
        format!(
            "#!/bin/sh\ncase \"$1\" in\n  --version) echo 'tinty 9.9.9' ;;\n  list) printf '[{{\"id\":\"base16-x\",\"name\":\"X\",\"author\":\"A\",\"system\":\"base16\",\"variant\":\"dark\",\"slug\":\"x\"}}]' ;;\n  current) echo 'base16-x' ;;\n  apply) echo \"aplicado $2\" ;;\n  info) echo 'detalle' ;;\n  generate-scheme) cat <<'YAML'\n{GENERATED}\nYAML\n  ;;\nesac\n"
        )
    }

    #[test]
    fn reports_version_list_and_current() {
        let directory = tempfile::tempdir().expect("tempdir");
        let program = fake_tinty(directory.path(), &success_script());
        let tinty = Tinty::with_program(&program);

        assert!(tinty.is_available());
        assert_eq!(tinty.version().expect("versión"), "tinty 9.9.9");

        let schemes = tinty.list().expect("lista");
        assert_eq!(schemes.len(), 1);
        assert_eq!(schemes[0].id, "base16-x");
        assert_eq!(schemes[0].system, System::Base16);

        assert_eq!(
            tinty.current().expect("actual"),
            Some("base16-x".to_string())
        );
    }

    #[test]
    fn repository_previews_use_json_without_custom_schemes_or_yaml() {
        let directory = tempfile::tempdir().unwrap();
        let palette = System::Base16
            .slots()
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                (
                    slot,
                    serde_json::json!({"hex_str": format!("#{index:06x}")}),
                )
            })
            .collect::<HashMap<_, _>>();
        let json =
            serde_json::json!([{"id": "base16-test", "system": "base16", "palette": palette}]);
        let script =
            format!("#!/bin/sh\n[ \"$2\" = --json ] || exit 1\ncat <<'JSON'\n{json}\nJSON\n");
        let tinty = Tinty::with_program(fake_tinty(directory.path(), &script))
            .with_data_dir(directory.path());
        let previews = tinty.list_previews().unwrap();
        assert_eq!(previews[0].0.id, "base16-test");
        assert_eq!(previews[0].1.len(), 16);
        assert_eq!(previews[0].1[15], Rgb::new(0, 0, 15));
    }

    #[test]
    fn generates_and_applies_a_scheme() {
        let directory = tempfile::tempdir().expect("tempdir");
        let program = fake_tinty(directory.path(), &success_script());
        let tinty = Tinty::with_program(&program);
        let image = directory.path().join("fondo.png");
        std::fs::write(&image, b"no importa").expect("imagen de prueba");

        let scheme = tinty
            .generate(&image, System::Base16, Variant::Dark)
            .expect("esquema generado");
        assert_eq!(scheme.name, "Generado");
        assert_eq!(scheme.colors.len(), 16);

        tinty.apply("base16-x").expect("aplicar");
        assert!(matches!(
            tinty.apply("nombre con espacios"),
            Err(LoomError::InvalidScheme(_))
        ));
    }

    #[test]
    fn missing_binary_is_reported() {
        let tinty = Tinty::with_program("/no/existe/tinty-xyz");
        assert!(!tinty.is_available());
        assert!(matches!(
            tinty.version(),
            Err(LoomError::MissingDependency(_))
        ));
    }

    #[test]
    fn timeout_is_reported() {
        let directory = tempfile::tempdir().expect("tempdir");
        let program = fake_tinty(directory.path(), "#!/bin/sh\nsleep 5\n");
        let tinty = Tinty::with_program(&program).with_timeout(Duration::from_millis(120));
        assert!(matches!(tinty.version(), Err(LoomError::Timeout { .. })));
    }

    #[test]
    fn invalid_json_is_a_serialization_error() {
        let directory = tempfile::tempdir().expect("tempdir");
        let program = fake_tinty(directory.path(), "#!/bin/sh\necho 'no es json'\n");
        let tinty = Tinty::with_program(&program);
        match tinty.list() {
            Err(LoomError::Serialization(_)) => {}
            other => panic!("se esperaba Serialization, se obtuvo {other:?}"),
        }
    }

    #[test]
    fn parses_json_larger_than_the_default_process_limit() {
        let directory = tempfile::tempdir().expect("tempdir");
        let json_path = directory.path().join("schemes.json");
        let mut json = String::from("[");
        for index in 0..1200 {
            if index > 0 {
                json.push(',');
            }
            json.push_str(&format!(
                "{{\"id\":\"base16-{index:04}\",\"name\":\"Esquema {index}\",\"author\":\"A\",\"system\":\"base16\",\"variant\":\"dark\",\"slug\":\"s{index}\"}}"
            ));
        }
        json.push(']');
        while json.len() < 1_300_000 {
            json.push(' ');
        }
        std::fs::write(&json_path, &json).expect("json grande");

        let script = format!("#!/bin/sh\ncat \"{}\"\n", json_path.display());
        let program = fake_tinty(directory.path(), &script);
        let tinty = Tinty::with_program(&program);
        let schemes = tinty.list().expect("debe leer más de 1 MiB");
        assert_eq!(schemes.len(), 1200);
    }

    #[test]
    fn truncated_json_is_reported_as_output_too_large() {
        let directory = tempfile::tempdir().expect("tempdir");
        let script = format!("#!/bin/sh\nprintf '[{{\"id\":\"{}\"}}]'\n", "x".repeat(200));
        let program = fake_tinty(directory.path(), &script);
        let tinty = Tinty::with_program(&program).with_output_limit(64);
        assert!(matches!(
            tinty.list(),
            Err(LoomError::OutputTooLarge { .. })
        ));
    }

    #[test]
    fn resolves_custom_and_repository_scheme_paths() {
        let directory = tempfile::tempdir().expect("tempdir");
        let root = directory.path().join("tinted-theming").join("tinty");
        let custom_dir = root.join("custom-schemes").join("base16");
        std::fs::create_dir_all(&custom_dir).expect("custom dir");
        let custom_yaml = GENERATED.replace("\"generado\"", "\"otro-slug\"");
        std::fs::write(custom_dir.join("mi-custom.yaml"), custom_yaml).expect("custom yaml");
        let repository_dir = root.join("scheme-repos").join("schemes").join("base16");
        std::fs::create_dir_all(&repository_dir).expect("repo dir");
        std::fs::write(repository_dir.join("repo.yaml"), GENERATED).expect("repo yaml");

        let tinty = Tinty::with_program("/bin/true").with_data_dir(directory.path());
        assert_eq!(
            tinty
                .scheme_path("base16-mi-custom")
                .expect("custom directo"),
            custom_dir.join("mi-custom.yaml")
        );
        assert_eq!(
            tinty
                .scheme_path("base16-otro-slug")
                .expect("custom por slug"),
            custom_dir.join("mi-custom.yaml")
        );
        assert_eq!(
            tinty.scheme_path("base16-repo").expect("repositorio"),
            repository_dir.join("repo.yaml")
        );
        assert!(matches!(
            tinty.scheme_path("base16-no-existe"),
            Err(LoomError::NotFound(_))
        ));
        assert!(matches!(
            tinty.scheme_path("tinted8-x"),
            Err(LoomError::InvalidScheme(_))
        ));
        assert_eq!(
            tinty.scheme("base16-repo").expect("cargar").name,
            "Generado"
        );
    }

    #[test]
    fn lists_custom_ids_from_plain_output() {
        let directory = tempfile::tempdir().expect("tempdir");
        let program = fake_tinty(
            directory.path(),
            "#!/bin/sh\nif [ \"$2\" = \"--custom-schemes\" ]; then printf 'base16-a\\nbase24-b\\n'; else exit 4; fi\n",
        );
        let tinty = Tinty::with_program(&program);
        assert_eq!(
            tinty.list_custom_names().expect("ids"),
            vec!["base16-a".to_string(), "base24-b".to_string()]
        );
    }

    #[test]
    fn list_all_adds_custom_schemes_by_filename_id() {
        let directory = tempfile::tempdir().expect("tempdir");
        let root = directory.path().join("tinted-theming").join("tinty");
        let repository = root.join("scheme-repos").join("schemes").join("base16");
        std::fs::create_dir_all(&repository).expect("repo dir");
        std::fs::write(
            repository.join("repo.yaml"),
            GENERATED.replace("\"Generado\"", "\"Repositorio\""),
        )
        .expect("repo yaml");

        let custom = root.join("custom-schemes").join("base16");
        std::fs::create_dir_all(&custom).expect("custom dir");
        std::fs::write(
            custom.join("aspire-x.yaml"),
            GENERATED
                .replace("\"generado\"", "\"x-theme\"")
                .replace("\"Generado\"", "\"X Theme\""),
        )
        .expect("custom yaml");

        let json = r#"[{"id":"base16-repo","name":"Repositorio","author":"A","system":"base16","variant":"dark","slug":"repo"}]"#;
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n  list) if [ \"$2\" = \"--json\" ]; then printf '%s' '{json}'; else printf 'base16-aspire-x\\n'; fi ;;\n  *) exit 9 ;;\nesac\n"
        );
        let program = fake_tinty(directory.path(), &script);
        let tinty = Tinty::with_program(&program).with_data_dir(directory.path());

        let all = tinty.list_all().expect("lista completa");
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, "base16-aspire-x");
        assert_eq!(all[0].name, "X Theme");
        assert_eq!(all[0].slug, "x-theme");
        assert_eq!(all[1].id, "base16-repo");
    }

    #[test]
    fn rejects_unsafe_scheme_names() {
        assert!(valid_scheme_name("base16-gruvbox-dark-hard"));
        assert!(valid_scheme_name("aspire_rose-pine"));
        assert!(!valid_scheme_name("../../etc/passwd"));
        assert!(!valid_scheme_name("con espacios"));
        assert!(!valid_scheme_name(""));
    }
}
