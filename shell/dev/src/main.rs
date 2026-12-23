// Herramientas de desarrollo del repositorio (no se instalan): tools/check.sh y
// tools/qa.sh las invocan como `aspire-dev <comando>`.
//
//   aspire-dev check-docs [-v]            comprueba que las versiones inglesa y rusa de los documentos coincidan
//   aspire-dev check-i18n [CARPETA …]     verifica que cada cadena rusa tenga traducción
//   aspire-dev i18n-todo CÓDIGO [CARPETA] enumera las cadenas sin traducir de un idioma (installer es la carpeta del instalador)
//   aspire-dev i18n-add CÓDIGO ARCHIVO [CARPETA] añade traducciones «número<TAB>texto» a la tabla del idioma
//   aspire-dev readme-art [#acento]       genera imágenes para el README

mod art;
mod docs;
mod i18n;
#[path = "../../src/recolor_data.rs"]
#[allow(dead_code)]
mod recolor_data;
#[path = "../../src/recolor_math.rs"]
#[allow(dead_code)]
mod recolor_math;

use std::path::PathBuf;

/// Busca la raíz del repositorio en el directorio del binario o en el directorio actual.
pub fn root() -> PathBuf {
    let from = |p: PathBuf| p.ancestors().find(|d| d.join("install.sh").is_file() && d.join("shell/Cargo.toml").is_file()).map(PathBuf::from);
    std::env::current_exe().ok().and_then(from).or_else(|| std::env::current_dir().ok().and_then(from)).unwrap_or_else(|| PathBuf::from("."))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or(&[]);
    std::process::exit(match args.first().map(String::as_str) {
        Some("check-docs") => docs::run(rest),
        Some("check-i18n") => i18n::run(rest),
        Some("i18n-todo") => i18n::todo(rest),
        Some("i18n-add") => i18n::add(rest),
        Some("readme-art") => art::run(rest),
        _ => {
            eprintln!("aspire-dev: check-docs [-v] | check-i18n [DIR…] | i18n-todo CODE [DIR|installer] | i18n-add CODE FILE [DIR|installer] | readme-art [#accent]");
            2
        }
    });
}
