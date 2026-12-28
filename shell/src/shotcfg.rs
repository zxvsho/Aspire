// Configuración de las capturas: el archivo ~/.config/aspire-shell/shot.json pertenece a aspire-shot; la pestaña de la shell lo controla igual.
// Hasta 2.8 estaban en la configuración de la shell: en la primera carga se trasladan de allí.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct ShotCfg {
    pub dir: String,
    pub copy: bool,
    pub save: bool,
    pub loupe: bool,
    pub notify: bool,
    /// mantener visibles los paneles del shell al capturar
    pub capture_panels: bool,
    pub delay: u32,
    pub confirm: String,
    pub prefix: String,
    /// cuando el archivo se leyó: aspire-shot lo controla y también (botón de la unidad de tiempo), la shell lo vuelve a leer antes de editarlo
    #[serde(skip)]
    mtime: Option<std::time::SystemTime>,
}

impl Default for ShotCfg {
    fn default() -> ShotCfg {
        ShotCfg { dir: String::new(), copy: true, save: true, loupe: true, notify: true, capture_panels: false, delay: 3, confirm: "space".into(), prefix: "aspire".into(), mtime: None }
    }
}

fn path() -> PathBuf {
    crate::config::config_dir().join("aspire-shell/shot.json")
}

fn mtime() -> Option<std::time::SystemTime> {
    std::fs::metadata(path()).and_then(|m| m.modified()).ok()
}

impl ShotCfg {
    pub fn load() -> ShotCfg {
        // el archivo está — es el principal: una clave inválida se toma por defecto, el resto queda igual, el archivo no se reescribe
        if let Ok(t) = std::fs::read_to_string(path()) {
            let mut c: ShotCfg = aspire_px::paths::lenient_json(&t);
            c.mtime = mtime();
            return c;
        }
        let old: Value = std::fs::read_to_string(crate::config::settings_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let d = ShotCfg::default();
        let b = |k: &str, v: bool| old.get(k).and_then(Value::as_bool).unwrap_or(v);
        let mut c = ShotCfg {
            dir: old.get("shotDir").and_then(Value::as_str).unwrap_or("").into(),
            copy: b("shotCopy", d.copy),
            save: b("shotSave", d.save),
            loupe: b("shotLoupe", d.loupe),
            notify: b("shotNotify", d.notify),
            capture_panels: d.capture_panels,
            delay: old.get("shotDelay").and_then(Value::as_u64).map_or(d.delay, |v| v as u32),
            confirm: if old.get("shotConfirm").and_then(Value::as_str) == Some("instant") { "instant".into() } else { d.confirm.clone() },
            prefix: d.prefix,
            mtime: None,
        };
        c.save();
        c
    }

    /// el archivo cambió desde la última lectura (aspire-shot, a mano): leerlo de nuevo; true — cambió
    pub fn fresh(&mut self) -> bool {
        if mtime() == self.mtime {
            return false;
        }
        *self = ShotCfg::load();
        true
    }

    pub fn save(&mut self) {
        let _ = crate::config::write_atomic(&path(), &(serde_json::to_string_pretty(self).unwrap_or_default() + "\n"));
        self.mtime = mtime();
    }

    /// a dónde se colocan las capturas: para la ayuda en el campo
    pub fn folder(&self) -> PathBuf {
        let d = self.dir.trim();
        if d.is_empty() {
            aspire_px::paths::pictures().join("Screenshots")
        } else {
            aspire_px::paths::expand(d)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ShotCfg;

    #[test]
    fn panel_capture_is_opt_in_and_survives_serialization() {
        let defaults = ShotCfg::default();
        assert!(!defaults.capture_panels);

        let old: ShotCfg = serde_json::from_str(r#"{"copy":true}"#).unwrap();
        assert!(!old.capture_panels);

        let mut enabled = defaults;
        enabled.capture_panels = true;
        let serialized = serde_json::to_string(&enabled).unwrap();
        assert!(serialized.contains("\"capturePanels\":true"));
        let loaded: ShotCfg = serde_json::from_str(&serialized).unwrap();
        assert!(loaded.capture_panels);
    }
}
