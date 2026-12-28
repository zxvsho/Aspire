// Configuración de aspire-shot: ~/.config/aspire-shell/shot.json (la vista — aparte, style.json y style.shot.json).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use aspire_px::paths;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Cfg {
    /// carpeta de capturas; vacía — «Imágenes/Screenshots»
    pub dir: String,
    pub copy: bool,
    pub save: bool,
    pub loupe: bool,
    pub notify: bool,
    /// preferencia del shell, que se conserva al guardar la configuración
    pub capture_panels: bool,
    /// segundos del temporizador (botón ◷)
    pub delay: u32,
    /// space — listo al pulsar espacio o enter; instant — en cuanto se suelta la rueda
    pub confirm: String,
    /// inicio del nombre del archivo
    pub prefix: String,
}

impl Default for Cfg {
    fn default() -> Cfg {
        Cfg { dir: String::new(), copy: true, save: true, loupe: true, notify: true, capture_panels: false, delay: 3, confirm: "space".into(), prefix: "aspire".into() }
    }
}

fn path() -> PathBuf {
    paths::config_dir().join("aspire-shell/shot.json")
}

impl Cfg {
    pub fn load() -> Cfg {
        std::fs::read_to_string(path()).ok().map(|t| paths::lenient_json(&t)).unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = paths::write_atomic(&path(), &(serde_json::to_string_pretty(self).unwrap_or_default() + "\n"));
    }

    pub fn folder(&self) -> PathBuf {
        let d = self.dir.trim();
        if d.is_empty() {
            paths::pictures().join("Screenshots")
        } else {
            paths::expand(d)
        }
    }

    pub fn instant(&self) -> bool {
        self.confirm == "instant"
    }
}

#[cfg(test)]
mod tests {
    use super::Cfg;

    #[test]
    fn panel_capture_setting_defaults_off_and_is_preserved() {
        let old: Cfg = serde_json::from_str(r#"{"copy":true}"#).unwrap();
        assert!(!old.capture_panels);

        let mut cfg = old;
        cfg.capture_panels = true;
        let serialized = serde_json::to_string(&cfg).unwrap();
        assert!(serialized.contains("\"capturePanels\":true"));
        let loaded: Cfg = serde_json::from_str(&serialized).unwrap();
        assert!(loaded.capture_panels);
    }
}
