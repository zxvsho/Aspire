// Ajustes de aspire-agents: ~/.config/aspire-shell/agents.json indica qué funciones están activas. Antes de la versión 2.8, algunas
// se guardaban en los ajustes de la shell y se migran desde allí durante la primera carga.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use aspire_px::paths;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Cfg {
    /// Diálogo de contraseña de polkit (si se desactiva, se usa el agente propio de polkit-gnome o KDE).
    pub polkit: bool,
    /// Monta automáticamente memorias USB, discos, teléfonos y cámaras.
    pub automount: bool,
    /// Abre de inmediato en el gestor de archivos los dispositivos montados, en vez de mostrar una notificación.
    pub automount_open: bool,
}

impl Default for Cfg {
    fn default() -> Cfg {
        Cfg { polkit: true, automount: true, automount_open: false }
    }
}

fn path() -> PathBuf {
    paths::config_dir().join("aspire-shell/agents.json")
}

impl Cfg {
    pub fn load() -> Cfg {
        if let Some(c) = std::fs::read_to_string(path()).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            return c;
        }
        let d = Cfg::default();
        let Some(old) = std::fs::read_to_string(paths::shell_settings()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return d };
        let b = |k: &str, v: bool| old.get(k).and_then(Value::as_bool).unwrap_or(v);
        let c = Cfg { polkit: b("agentPolkit", d.polkit), automount: b("automount", d.automount), automount_open: b("automountOpen", d.automount_open) };
        c.save();
        c
    }

    pub fn save(&self) {
        let _ = paths::write_atomic(&path(), &(serde_json::to_string_pretty(self).unwrap_or_default() + "\n"));
    }

    /// Clave de la línea de comandos: nombre de la función → su interruptor.
    pub fn slot(&mut self, name: &str) -> Option<&mut bool> {
        Some(match name {
            "polkit" => &mut self.polkit,
            "automount" => &mut self.automount,
            "automount-open" => &mut self.automount_open,
            _ => return None,
        })
    }
}
