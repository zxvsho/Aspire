// Servicios: qué de D-Bus y portales hace el shell mismo (servidor de notificaciones, bandeja, portadas de música de la red)
// y módulos: ventana de contraseña polkit, autoconectar (aspire-agents, su archivo agents.json), diálogo de archivos
// (aspire-files). Cada una se puede apagar y entregarle a otro programa (mako, waybar, polkit-gnome, portal GTK).
// Portal preferences are written to ~/.config/xdg-desktop-portal/mango-portals.conf when Aspire owns the file.

use crate::app::{App, State};
use crate::config::Settings;
use crate::gfx::R;
use crate::settings::{step_in, title};
use crate::ui::{Act, Tone, Ui};

const PORTALS_HEAD: &str = "# aspire: written by aspire-shell (settings → services); edit it there or in ~/.config/aspire-shell/shell.json";

/// mango-portals.conf: file dialogs use Aspire or GTK; screen sharing uses xdg-desktop-portal-wlr
pub fn portals_conf(s: &Settings) -> String {
    let fc = if s.portal_files && crate::proc::have("aspire-files") { "aspire;gtk;" } else { "gtk;" };
    format!(
        "{PORTALS_HEAD}\n# file dialogs come from aspire-files; screen sharing and screenshots from xdg-desktop-portal-wlr\n[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.FileChooser={fc}\norg.freedesktop.impl.portal.ScreenCast=wlr\norg.freedesktop.impl.portal.Screenshot=wlr\n"
    )
}

/// Reescribe el archivo si no existe o está administrado por Aspire; conserva los archivos propios (sin «# aspire:»).
pub fn write_portals(s: &Settings) {
    if !s.manage_portals {
        let _ = release_portals(s);
        return;
    }
    let dir = crate::config::config_dir().join("xdg-desktop-portal");
    let name = "mango-portals.conf";
    let text = portals_conf(s);
    let p = dir.join(name);
    // Keep user-owned portal preferences intact; only update files marked as managed by Aspire.
    let mine = match std::fs::read_to_string(&p) {
        Ok(t) => t.starts_with("# aspire:") && t != text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => crate::proc::have("aspire-files") || crate::proc::have("aspire-agents"),
        Err(_) => false,
    };
    if mine {
        let _ = std::fs::create_dir_all(&dir);
        let _ = crate::config::write_atomic(&p, &text);
    }
}

fn may_release_portals(text: &str, expected: &str) -> bool {
    text.starts_with(PORTALS_HEAD) && text == expected
}

pub fn managed_portals_path() -> Option<std::path::PathBuf> {
    let path = crate::config::config_dir().join("xdg-desktop-portal/mango-portals.conf");
    std::fs::read_to_string(&path).ok().filter(|text| text.starts_with(PORTALS_HEAD)).map(|_| path)
}

pub fn release_portals(s: &Settings) -> Result<(), String> {
    let path = crate::config::config_dir().join("xdg-desktop-portal/mango-portals.conf");
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.to_string()),
    };
    if !text.starts_with(PORTALS_HEAD) {
        return Ok(());
    }
    if !may_release_portals(&text, &portals_conf(s)) {
        return Err(crate::tf!("mango-portals.conf изменён вручную; он оставлен на месте", "mango-portals.conf has manual changes and was left in place", "mango-portals.conf foi alterado manualmente e foi mantido"));
    }
    std::fs::remove_file(path).map_err(|error| error.to_string())
}

/// Alterna las opciones de la pestaña; devuelve true si reconoce la clave.
pub fn toggle(s: &mut Settings, k: &str) -> bool {
    let v = match k {
        "agent_notif" => &mut s.agent_notif,
        "agent_tray" => &mut s.agent_tray,
        "notif_images" => &mut s.notif_images,
        "notif_cast" => &mut s.notif_cast,
        "media_art_net" => &mut s.media_art_net,
        "lyrics_net" => &mut s.lyrics_net,
        "bt_reconnect" => &mut s.bt_reconnect,
        "portal_files" => &mut s.portal_files,
        "manage_portals" => &mut s.manage_portals,
        _ => return false,
    };
    *v = !*v;
    true
}

impl App {
    pub fn agents_cycle(&mut self, k: &str) -> bool {
        let s = &mut self.st.set;
        match k {
            "notif_max" => s.notif_max = step_in(&[1, 2, 3, 4, 5, 6], s.notif_max as i32) as u32,
            "notif_history" => s.notif_history = step_in(&[20, 50, 100, 200], s.notif_history as i32) as u32,
            "restart_shell" => {
                self.save_now();
                self.restart = true;
                return true;
            }
            _ => return false,
        }
        self.settings_changed();
        true
    }
}

/// Archivo de ajustes de aspire-agents: la shell lo modifica y solicita al servicio que lo vuelva a leer.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct AgentsCfg {
    pub polkit: bool,
    pub automount: bool,
    pub automount_open: bool,
}

impl Default for AgentsCfg {
    fn default() -> AgentsCfg {
        AgentsCfg { polkit: true, automount: true, automount_open: false }
    }
}

impl AgentsCfg {
    fn path() -> std::path::PathBuf {
        crate::config::config_dir().join("aspire-shell/agents.json")
    }

    pub fn load() -> AgentsCfg {
        if let Some(cfg) = std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()) {
            return cfg;
        }
        // Antes del primer inicio de aspire-agents (actualización 2.7 → 3.x sin gestor de ventanas): leer las opciones anteriores de shell.json.
        let mut c = AgentsCfg::default();
        if let Ok(t) = std::fs::read_to_string(crate::config::settings_path()) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                if let Some(b) = v.get("agentPolkit").and_then(|x| x.as_bool()) {
                    c.polkit = b;
                }
                if let Some(b) = v.get("automount").and_then(|x| x.as_bool()) {
                    c.automount = b;
                }
                if let Some(b) = v.get("automountOpen").and_then(|x| x.as_bool()) {
                    c.automount_open = b;
                }
            }
        }
        c
    }

    /// Versión en caché, validada por mtime, para dibujar la pestaña de ajustes sin leer el disco en cada fotograma.
    pub fn load_cached() -> AgentsCfg {
        type Cache = (Option<std::time::SystemTime>, AgentsCfg);
        static CACHE: std::sync::Mutex<Option<Cache>> = std::sync::Mutex::new(None);
        let mtime = std::fs::metadata(Self::path()).and_then(|m| m.modified()).ok();
        if let Ok(mut g) = CACHE.lock() {
            if let Some((prev_m, cfg)) = g.as_ref() {
                if *prev_m == mtime {
                    return cfg.clone();
                }
            }
            let cfg = Self::load();
            *g = Some((mtime, cfg.clone()));
            return cfg;
        }
        Self::load()
    }

    /// Alterna una opción; el servicio volverá a leer los ajustes cuando quede libre.
    pub fn flip(k: &str) {
        let mut c = AgentsCfg::load();
        match k {
            "agent_polkit" => c.polkit = !c.polkit,
            "automount" => c.automount = !c.automount,
            "automount_open" => c.automount_open = !c.automount_open,
            _ => return,
        }
        let _ = crate::config::write_atomic(&Self::path(), &(serde_json::to_string_pretty(&c).unwrap_or_default() + "\n"));
        App::spawn(&["aspire-agents".to_string(), "--reload".to_string()]);
    }
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let ag = AgentsCfg::load_cached();
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let x2 = b.x + half + 20;
    // Mostrar las opciones de aspire-agents y aspire-files solo si el módulo correspondiente está instalado.
    let here = st.mods_here;
    let mut y = title(ui, b.x, b.y, b.w, if here.agents { "трей и пароли" } else { "трей" });
    ui.toggle(R::new(b.x, y, half, 40), "трей", "значки программ в баре", s.agent_tray, Act::SBool("agent_tray"));
    if here.agents {
        ui.toggle(R::new(x2, y, half, 40), "окно пароля polkit", "выкл — другой агент", ag.polkit, Act::SBool("agent_polkit"));
    }
    y += 46;
    if here.agents {
        y = title(ui, b.x, y, b.w, "флешки и телефоны");
        ui.toggle(R::new(b.x, y, half, 40), "подключать сами", "флешки, телефоны, камеры", ag.automount, Act::SBool("automount"));
        ui.toggle(R::new(x2, y, half, 40), "сразу открывать в файлах", "иначе — карточка «открыть»", ag.automount_open, Act::SBool("automount_open"));
        y += 46;
    }
    if here.files || here.agents {
        y = title(ui, b.x, y, b.w, "порталы");
        if here.files {
            ui.toggle(R::new(b.x, y, half, 40), "диалог файлов aspire-files", "выкл — диалог GTK", s.portal_files, Act::SBool("portal_files"));
        }
        let x = if here.files { x2 } else { b.x };
        let w = if here.files { half } else { b.w };
        let label = crate::tf!("настройки порталов", "manage portal config", "gerenciar configuração de portais");
        let hint = crate::tf!("создаёт mango-portals.conf", "writes mango-portals.conf", "escreve mango-portals.conf");
        ui.toggle(R::new(x, y, w, 40), &label, &hint, s.manage_portals, Act::SBool("manage_portals"));
        y += 46;
    }
    y = title(ui, b.x, y, b.w, "сеть");
    ui.toggle(R::new(b.x, y, half, 40), "обложки музыки из сети", "ссылки плеера; выкл — с диска", s.media_art_net, Act::SBool("media_art_net"));
    ui.toggle(R::new(x2, y, half, 40), "тексты песен из сети", "lrclib.net; выкл — плеер и .lrc", s.lyrics_net, Act::SBool("lyrics_net"));
    y += 46;
    // Clima (#6): ciudad o coordenadas para open-meteo.com y unidades.
    let gf = st.field_focus == Some("weather_city");
    ui.field(R::new(b.x, y, half, 26), &st.weather_field, if s.weather_city.is_empty() { "погода: город или широта, долгота" } else { &s.weather_city }, gf, false, Act::SField("weather_city"));
    let units = if s.weather_units == "f" { "°F, mph" } else { "°C, км/ч" };
    crate::settings::opt_btn(ui, R::new(x2, y, half, 26), "погода", units, Act::SCycle("weather_units"));
    y += 44;
    ui.text_in(crate::font::PX, R::new(b.x, y, b.w, 20), "трей и пароли — после перезапуска; порталы — после входа", t.text_faint);
    y += 26;
    ui.button(R::new(b.x, y, 220, 28), "перезапустить шелл", "reboot", Tone::Plain, false, true, Act::SCycle("restart_shell"));
}

#[cfg(test)]
mod portal_tests {
    #[test]
    fn only_removes_an_unchanged_aspire_owned_portal_file() {
        let expected = super::portals_conf(&crate::config::Settings::default());
        assert!(super::may_release_portals(&expected, &expected));
        assert!(!super::may_release_portals("# user preference\n", &expected));
        assert!(!super::may_release_portals(&(expected.clone() + "# manual edit\n"), &expected));
    }
}
