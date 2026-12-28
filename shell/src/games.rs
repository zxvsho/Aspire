// Juegos: reglas del compositor para ventanas de juegos (pantalla completa, sin bordes ni esquinas redondeadas, caché de sombreadores)
// y modo de juego de la shell: mientras un juego (o cualquier ventana a pantalla completa) está enfocado, las notificaciones
// se guardan en el historial sin mostrarse y el perfil de energía cambia a «rendimiento»; después se restaura el estado anterior.

use crate::app::{App, State};
use crate::gfx::R;
use crate::settings::title;
use crate::ui::{Act, Ui};

/// `app-id` predeterminados para juegos (Steam/Proton, gamescope).
pub(crate) const GAME_IDS: &[&str] = &["^steam_app_", "^gamescope$"];

fn should_restore_profile(enabled: bool, game: bool, active: &str, has_previous: bool) -> bool {
    (!enabled || !game) && has_previous && active == "performance"
}

/// `app-id` personalizados de los ajustes, separados por comas o espacios; `osu!` es exacto y `minecraft*` indica un prefijo.
fn user_ids(s: &str) -> Vec<String> {
    s.split([',', ' ']).map(|x| x.trim()).filter(|x| !x.is_empty()).map(String::from).collect()
}

pub(crate) fn regex_escape(s: &str) -> String {
    s.chars().map(|c| if r"\.+*?()|[]{}^$#".contains(c) { format!("\\{c}") } else { c.to_string() }).collect()
}

/// Convierte los `app-id` del campo de ajustes en expresiones regulares para las reglas de ventana de MangoWM: «steam*» coincide con ese prefijo;
/// los demás valores se tratan literalmente. Se ignora un «*» solo, porque coincidiría con todas las ventanas.
pub(crate) fn id_regexes(s: &str) -> Vec<String> {
    user_ids(s)
        .iter()
        .filter_map(|u| match u.strip_suffix('*') {
            Some("") => None,
            Some(p) => Some(format!("^{}", regex_escape(p))),
            None => Some(format!("^{}$", regex_escape(u))),
        })
        .collect()
}

/// Indica si es un juego, según su `app-id`.
pub fn is_game(set: &crate::config::Settings, app_id: &str) -> bool {
    app_id.starts_with("steam_app_")
        || app_id == "gamescope"
        || user_ids(&set.game_apps).iter().any(|u| match u.strip_suffix('*') {
            Some(p) => !p.is_empty() && app_id.starts_with(p),
            None => app_id == u,
        })
}

/// Estado del modo de juego de la shell.
#[derive(Default)]
pub struct GameMode {
    /// Hay un juego o una ventana a pantalla completa enfocada.
    pub game: bool,
    pub fullscreen: bool,
    /// Perfil de energía anterior al juego, para restaurarlo después.
    pub prof_before: Option<String>,
    /// Si ya se tomó una decisión automática de perfil para el juego enfocado.
    pub profile_attempted: bool,
    /// Juego enfocado registrado en GameMode (`gameboost.rs`).
    pub boost: crate::gameboost::Boost,
}

impl App {
    /// Tras los eventos del compositor, determina si la ventana enfocada es un juego o está a pantalla completa.
    pub fn game_sync(&mut self) {
        let (game, full, pid) = match self.st.wm.focused_win() {
            Some(w) => {
                let out = w.ws.and_then(|i| self.st.wm.ws.iter().find(|x| x.id == i)).map(|x| x.output.clone()).unwrap_or_default();
                let (ow, oh) = self.output_size(&out);
                let full = w.fullscreen || (ow > 0 && oh > 0 && w.layout.size.0 >= ow as f64 && w.layout.size.1 >= oh as f64);
                let game = is_game(&self.st.set, &w.app_id);
                (game, full, if game { w.pid } else { None })
            }
            None => (false, false, None),
        };
        crate::gameboost::focus(&self.st.set, &mut self.st.game.boost, pid);
        let was = std::mem::replace(&mut self.st.game.fullscreen, full);
        if was && !full {
            // Al salir de pantalla completa, dibuja lo que se haya acumulado mientras estaba activa.
            self.flush();
        }
        let changed = self.st.game.game != game;
        self.st.game.game = game;
        if changed && game {
            self.st.game.profile_attempted = false;
        }
        if game && self.st.set.game_profile && self.st.prof.present && !self.st.game.profile_attempted && self.st.prof.list.iter().any(|p| p == "performance") {
            self.st.game.profile_attempted = true;
            if self.st.prof.active != "performance" {
                self.st.game.prof_before = Some(self.st.prof.active.clone());
                self.prof_set("performance".into());
            }
        }
        if !self.st.set.game_profile || !game {
            self.st.game.profile_attempted = false;
        }
        if (!self.st.set.game_profile || !game) && self.st.game.prof_before.is_some() {
            let previous = self.st.game.prof_before.take().unwrap_or_default();
            // No pisar un perfil elegido manualmente mientras se juega.
            if should_restore_profile(self.st.set.game_profile, game, &self.st.prof.active, true) {
                self.prof_set(previous);
            }
        }
    }

    /// Indica si las notificaciones deben ir solo al historial: «No molestar» o un juego a pantalla completa.
    pub fn quiet(&self) -> bool {
        self.st.set.dnd || (self.st.set.game_dnd && (self.st.game.game || self.st.game.fullscreen))
    }
}

#[cfg(test)]
mod tests {
    use super::should_restore_profile;

    #[test]
    fn game_profile_restores_only_if_automatic_performance_is_still_active() {
        assert!(should_restore_profile(false, true, "performance", true));
        assert!(should_restore_profile(true, false, "performance", true));
        assert!(!should_restore_profile(false, true, "balanced", true));
        assert!(!should_restore_profile(true, true, "performance", true));
        assert!(!should_restore_profile(false, true, "performance", false));
    }
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let t = ui.t;
    let p = &st.game_probe;
    let half = (b.w - 20) / 2;
    let (l, r) = (b.x, b.x + half + 20);
    // Ventanas de juego: cómo las abre el compositor.
    let mut y = title(ui, b.x, b.y, b.w, "игровые окна");
    ui.toggle(R::new(l, y, half, 40), "сразу на весь экран", "Steam, gamescope и свои ниже", s.game_fullscreen, Act::SBool("game_fullscreen"));
    ui.toggle(R::new(r, y, half, 40), "VRR в играх", "экраны → VRR «в играх»", s.game_vrr, Act::SBool("game_vrr"));
    y += 46;
    let hint = "меньше задержка, возможны разрывы";
    // Este control ocupa toda la fila porque su descripción es larga en muchos idiomas.
    ui.toggle(R::new(l, y, b.w, 40), "разрывы (tearing)", hint, s.game_tearing, Act::SBool("game_tearing"));
    y += 46;
    // Juegos propios: qué otras ventanas deben considerarse juegos.
    let focused = st.field_focus == Some("game_apps");
    ui.field(R::new(b.x, y, b.w - 130, 26), &st.game_field, "свои игры: app-id через запятую, osu!, minecraft*", focused, false, Act::SField("game_apps"));
    ui.button(R::new(b.right() - 120, y, 120, 26), "применить", "check", crate::ui::Tone::Plain, false, true, Act::SCycle("game_apply"));
    y += 30;
    let hint = "app-id окна видно в «mmsg get all-clients». * в конце — по началу имени.";
    y += ui.wrap(crate::font::PX, R::new(b.x, y, b.w, 40), hint, t.text_faint, 2) + 10;
    // Mientras el juego está enfocado y al volver al estado anterior.
    y = title(ui, b.x, y, b.w, "пока играешь");
    ui.toggle(R::new(l, y, half, 40), "не беспокоить", "уведомления — молча в историю", s.game_dnd, Act::SBool("game_dnd"));
    let ph = if st.prof.present { "потом — как было" } else { "нет power-profiles-daemon" };
    ui.toggle(R::new(r, y, half, 40), "профиль «производительность»", ph, s.game_profile, Act::SBool("game_profile"));
    y += 46;
    let gm = if p.gamemode { "игра в фокусе — сама" } else { "нет gamemoded" };
    ui.toggle(R::new(l, y, half, 40), "GameMode", gm, s.game_gamemode, Act::SBool("game_gamemode"));
    y += 52;
    // Las variables de entorno surten efecto en el siguiente inicio de sesión.
    y = title(ui, b.x, y, b.w, "Proton и драйвер (со следующего входа)");
    let nt = if p.ntsync { "PROTON_USE_NTSYNC=1" } else { "нет /dev/ntsync" };
    ui.toggle(R::new(l, y, half, 40), "ntsync для Proton", nt, s.game_ntsync, Act::SBool("game_ntsync"));
    ui.toggle(R::new(r, y, half, 40), "большой кеш шейдеров", "меньше фризов в новых сценах", s.game_cache, Act::SBool("game_cache"));
}
