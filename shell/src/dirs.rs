// Aspire Shell configuration lives in ~/.config/aspire-shell.
//   shell.json                     ajustes de la shell (antes de 3.0: ~/.config/aspire-shell.json)
//   style.json, style.<módulo>.json aspecto de los módulos; files.json, shot.json y agents.json contienen sus ajustes
//   scripts/                       módulos de la barra y widgets basados en scripts (antes de 3.0: modules/)
//   themes/, templates/            temas propios y plantillas de recoloración
// `migrate` traslada archivos de versiones antiguas; se ejecuta en cada inicio y, si no hay archivos antiguos, solo hace un par de `stat`.

use std::path::PathBuf;
pub use aspire_px::paths::aspire_dir;

pub fn scripts_dir() -> PathBuf {
    aspire_dir().join("scripts")
}

fn mv(from: &std::path::Path, to: &std::path::Path) {
    if from.exists() && !to.exists() {
        if let Some(d) = to.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::rename(from, to);
    }
}

pub fn migrate() {
    let cfg = aspire_px::paths::config_dir();
    let y = aspire_dir();
    mv(&cfg.join("aspire-shell.json"), &y.join("shell.json"));
    mv(&y.join("modules"), &scripts_dir());
    // Eliminación del tema SDDM: desde la versión 2.6, aspire-greet muestra la pantalla de inicio de sesión.
    // No tocar aspire-cursor: es un directorio de trabajo del instalador (`installer/login.sh`).
    let _ = std::fs::remove_dir_all(aspire_px::paths::cache_dir().join("aspire-shell/sddm-aspire"));
}

/// Compatibilidad con versiones anteriores a la 3.0, que buscan los ajustes y scripts en las ubicaciones antiguas.
/// Se copian, no se mueven, para que una versión nueva siga encontrando los archivos en su lugar.
pub fn back_to_old() {
    let cfg = aspire_px::paths::config_dir();
    let y = aspire_dir();
    let old = cfg.join("aspire-shell.json");
    if !old.exists() {
        let _ = std::fs::copy(y.join("shell.json"), &old);
    }
    if scripts_dir().is_dir() && !y.join("modules").exists() {
        let _ = std::os::unix::fs::symlink("scripts", y.join("modules"));
    }
}
