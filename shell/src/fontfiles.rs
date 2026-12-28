use crate::app::{App, Msg, SKind};
use std::path::{Path, PathBuf};
use std::process::Command;

const FONT_EXTENSIONS: &[&str] = &["ttf", "otf", "ttc", "otc", "otb", "pcf", "bdf"];
const MAX_FONT_BYTES: u64 = 64 * 1024 * 1024;

fn is_font_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| FONT_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}

fn safe_name(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let clean: String = name
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') { ch } else { '_' })
        .collect();
    (!clean.is_empty() && clean != "." && clean != ".." && clean.len() <= 180).then_some(clean)
}

fn available_path(dir: &Path, name: &str) -> PathBuf {
    let original = dir.join(name);
    if std::fs::symlink_metadata(&original).is_err() {
        return original;
    }
    let path = Path::new(name);
    let stem = path.file_stem().and_then(|part| part.to_str()).unwrap_or("font");
    let ext = path.extension().and_then(|part| part.to_str()).unwrap_or("ttf");
    for suffix in 2..=999 {
        let candidate = dir.join(format!("{stem}-{suffix}.{ext}"));
        if std::fs::symlink_metadata(&candidate).is_err() {
            return candidate;
        }
    }
    dir.join(format!("font-{}.{}", std::process::id(), ext))
}

fn install(path: &Path) -> Result<String, String> {
    let metadata = std::fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !metadata.file_type().is_file() || metadata.file_type().is_symlink() {
        return Err("el elemento elegido no es un archivo regular".into());
    }
    if metadata.len() == 0 || metadata.len() > MAX_FONT_BYTES {
        return Err("el archivo debe tener entre 1 byte y 64 MiB".into());
    }
    if !is_font_file(path) {
        return Err("formato no compatible: elige TTF, OTF, TTC, OTB, PCF o BDF".into());
    }
    let checked = Command::new("fc-scan")
        .args(["--format", "%{family[0]}|%{style[0]}"])
        .arg(path)
        .output()
        .map_err(|error| format!("fc-scan: {error}"))?;
    let details = String::from_utf8_lossy(&checked.stdout);
    let Some((family, style)) = details.trim().split_once('|') else {
        return Err("Fontconfig no reconoce el archivo como fuente".into());
    };
    if !checked.status.success() || family.trim().is_empty() {
        return Err("Fontconfig no reconoce el archivo como fuente".into());
    }
    let dir = crate::config::home().join(".local/share/fonts/aspire-shell");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let name = safe_name(path).ok_or_else(|| "nombre de archivo no válido".to_string())?;
    let target = available_path(&dir, &name);
    std::fs::copy(path, &target).map_err(|error| error.to_string())?;
    let cached = Command::new("fc-cache").args(["-f"]).arg(&dir).status().is_ok_and(|status| status.success());
    if !cached {
        let _ = std::fs::remove_file(&target);
        return Err("no se pudo actualizar la caché de Fontconfig".into());
    }
    let style = style.trim();
    Ok(if style.is_empty() || style.eq_ignore_ascii_case("regular") { family.trim().into() } else { format!("{} ({style})", family.trim()) })
}

impl App {
    pub(crate) fn font_files_ask(&mut self) {
        let from = crate::config::home().join("Downloads");
        let tx = self.tx.clone();
        let title = crate::tf!("добавить файл шрифта", "Add font file", "Adicionar arquivo de fonte");
        let filter = "Font files|*.ttf;*.otf;*.ttc;*.otc;*.otb;*.pcf;*.bdf";
        std::thread::spawn(move || {
            let result = crate::proc::files_pick("open", &from, &["--title", &title, "--filter", filter])
                .map_or_else(|| Ok(String::new()), |path| install(Path::new(&path)));
            let _ = tx.send(Msg::FontFiles(result));
        });
    }

    pub(crate) fn font_files_done(&mut self, result: Result<String, String>) {
        match result {
            Ok(name) if !name.is_empty() => {
                crate::fonttab::invalidate_installed();
                self.st.font_previews.borrow_mut().clear();
                self.st.font_files_note = format!("{}: {name}", crate::tf!("добавлен", "Added", "Adicionada"));
            }
            Err(error) => self.st.font_files_note = format!("{}: {error}", crate::tf!("ошибка", "Error", "Erro")),
            _ => {}
        }
        self.dirty(&SKind::Modal);
    }
}

#[cfg(test)]
mod tests {
    use super::{is_font_file, safe_name};
    use std::path::Path;

    #[test]
    fn own_font_filter_accepts_font_formats_and_rejects_other_files() {
        for extension in ["ttf", "OTF", "ttc", "otc", "otb", "pcf", "bdf"] {
            assert!(is_font_file(Path::new(&format!("font.{extension}"))));
        }
        assert!(!is_font_file(Path::new("font.zip")));
        assert!(!is_font_file(Path::new("font.png")));
    }

    #[test]
    fn own_font_filename_cannot_escape_the_font_directory() {
        assert_eq!(safe_name(Path::new("../../my font.ttf")).as_deref(), Some("my_font.ttf"));
        assert_eq!(safe_name(Path::new("..")), None);
    }
}