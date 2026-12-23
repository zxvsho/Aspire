// `aspire-shell clean`: elimina la caché de compilación (target de la shell). Puede ocupar varios GB y solo se necesita para compilar:
// los binarios instalados no dependen de ella y `aspire-shell update` la reconstruirá cuando haga falta.
// `aspire-shell doctor` también muestra su tamaño.

use crate::cmd::Sty;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Devuelve las cachés de compilación como (etiqueta, ruta).
fn targets(all: bool) -> Vec<(String, PathBuf)> {
    let base = aspire_px::paths::cache_dir().join("aspire-shell");
    let mut v = vec![
        (crate::tf!("сборка шелла", "shell build", "compilação do shell"), base.join("target")),
        (crate::tf!("сборка выпуска", "release build", "compilação de lançamento"), base.join("dist-target")),
        (crate::tf!("архивы бинарей", "prebuilt downloads", "downloads pré-compilados"), base.join("prebuilt")),
        (crate::tf!("загрузки бинарей", "prebuilt staging", "arquivos temporários"), base.join("prebuilt-dl")),
    ];
    if all {
        v.extend([
            (crate::tf!("миниатюры", "thumbnails", "miniaturas"), base.join("thumbs")),
            (crate::tf!("тексты песен", "lyrics cache", "cache de letras"), base.join("lyrics")),
        ]);
    }
    v
}

/// Calcula el espacio ocupado en disco en bloques, como du; no sigue enlaces simbólicos.
pub fn size(p: &Path) -> u64 {
    let (mut total, mut stack) = (0u64, vec![p.to_path_buf()]);
    while let Some(d) = stack.pop() {
        let Ok(m) = std::fs::symlink_metadata(&d) else { continue };
        total += m.blocks() * 512;
        if m.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&d) {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        }
    }
    total
}

pub fn human(b: u64) -> String {
    if b >= 1 << 30 {
        crate::tf!("{:.1} ГБ", "{:.1} GB", "{:.1} GB", b as f64 / (1u64 << 30) as f64)
    } else {
        crate::tf!("{:.0} МБ", "{:.0} MB", "{:.0} MB", b as f64 / (1u64 << 20) as f64)
    }
}

/// Devuelve el tamaño total de las cachés de compilación existentes (para doctor).
pub fn total() -> u64 {
    targets(false).iter().filter(|t| t.1.exists()).map(|t| size(&t.1)).sum()
}

pub fn run(y: &Sty, a: &[&str]) -> i32 {
    let (dry, force, all) = (a.contains(&"--dry-run") || a.contains(&"-n"), a.contains(&"--force"), a.contains(&"--all"));
    if let Some(bad) = a.iter().find(|x| !["--dry-run", "-n", "--force", "--all"].contains(x)) {
        eprintln!(" {} {}", y.bad("✕"), crate::tf!("не понял: {} (aspire-shell clean [--dry-run] [--force] [--all])", "unknown option: {} (aspire-shell clean [--dry-run] [--force] [--all])", "opção desconhecida: {} (aspire-shell clean [--dry-run] [--force] [--all])", bad));
        return 2;
    }
    // La actualización compila directamente en estos directorios.
    let Some(_lock) = crate::update::lock() else {
        eprintln!(" {} {}", y.bad("✕"), crate::tf!("обновление уже идёт", "an update is already running", "uma atualização já está em andamento"));
        return 1;
    };
    y.section(&crate::tf!("кеш сборки", "build cache", "cache de compilação"));
    let (mut freed, mut found) = (0u64, false);
    let _ = force;
    for (what, p) in targets(all) {
        if !p.exists() {
            continue;
        }
        found = true;
        let sz = size(&p);
        let line = |mark: String, note: &str| println!("   {mark} {:<22}{:>9}  {}", what, human(sz), y.dim(note));
        if dry {
            line(y.dim("·"), &crate::tf!("будет удалено", "would be removed", "seria removido"));
        } else {
            match std::fs::remove_dir_all(&p) {
                Ok(()) => {
                    freed += sz;
                    line(y.ok("✓"), &crate::tf!("удалено", "removed", "removido"));
                }
                Err(e) => line(y.bad("✕"), &e.to_string()),
            }
        }
    }
    if !found {
        println!("   {} {}", y.ok("✓"), crate::tf!("кеша нет, чистить нечего", "no cache, nothing to clean", "sem cache, nada para limpar"));
    } else if !dry && freed > 0 {
        println!("\n {} {}", y.ok("✓"), crate::tf!("освобождено {}; следующее обновление соберёт заново", "freed {}; the next update rebuilds", "{} liberados; a próxima atualização recompila", human(freed)));
    }
    println!();
    0
}
