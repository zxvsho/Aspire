// Centro de control (basado en aspire-lite, #39): módulo `control` de la barra, Mod+A, clic derecho en el espacio vacío de la barra
// o `aspire-shell msg control`. A la izquierda muestra hora y fecha sobre el fondo bajo un velo y el tiempo de actividad del sistema
// (al pulsar, abre el selector de fondos); a la derecha, controles verticales segmentados de volumen y brillo (retroiluminación del portátil
// en bright.rs; si no existe, monitores DDC/CI en ddc.rs; si no hay ninguno, el control queda inactivo). Debajo aparece la música, si se reproduce,
// y las baldosas configurables (controlTiles, máximo MAX), cada una asociada a una acción existente de la shell (Wi-Fi, Bluetooth, No molestar,
// luz nocturna, etc.). Wi-Fi, Bluetooth, sonido y brillo tienen una página que muestra el popup del mismo módulo de barra con una flecha Atrás
// (Popup.back). En la parte inferior se puede cambiar el borde de la barra con un clic o abrir Ajustes → Barra → Aspecto. Aquí también se abre
// el popup de brillo (#38).

use crate::app::{App, SKind, State};
use crate::clock::{local_now, RU_DAY_FULL, RU_MON};
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};

/// Baldosas: clave, etiqueta (texto de ayuda al pasar el cursor) e icono.
pub const TILES: &[(&str, &str, &str)] = &[
    ("wifi", "Wi-Fi", "wifi"),
    ("bt", "Bluetooth", "bt"),
    ("dnd", "не беспокоить", "bellx"),
    ("night", "ночной свет", "moon"),
    ("mic", "микрофон", "mic"),
    ("mute", "звук", "speaker"),
    ("theme", "светлая тема", "sun"),
    ("settings", "настройки", "gear"),
    ("lock", "заблокировать", "lock"),
    ("power", "питание", "power"),
];
/// Número máximo de baldosas por fila.
pub const MAX: usize = 6;
/// Alturas de la sección superior (hora y controles), fila de música y barra inferior.
const TOP_H: i32 = 150;
const MEDIA_H: i32 = 46;
const FOOT_H: i32 = 26;

/// Tamaño del popup; muestra la fila de música mientras haya una pista reproduciéndose o pausada.
pub fn size(st: &State) -> (i32, i32) {
    let media = if st.media.title.is_empty() { 0 } else { MEDIA_H + 10 };
    (480, 6 + 24 + TOP_H + 12 + media + 66 + 14 + FOOT_H + 2)
}

/// Comprueba si Wi-Fi está encendido: iwd informa del estado del adaptador; si no hay uno disponible, usa la ruta Wi-Fi.
fn wifi_on(st: &State) -> bool {
    wifi_on_state(st.net.wifi_present, st.net.wifi_on, st.sys.wifi)
}

fn wifi_on_state(has_iwd_device: bool, powered: bool, route_uses_wifi: bool) -> bool {
    if has_iwd_device { powered } else { route_uses_wifi }
}

/// Indica si la baldosa está activa.
fn lit(st: &State, k: &str) -> bool {
    match k {
        "wifi" => wifi_on(st),
        "bt" => st.bt.powered,
        "dnd" => st.set.dnd,
        "night" => st.set.night,
        "mic" => !st.audio.mic_muted,
        "mute" => !st.audio.muted,
        "theme" => st.set.light,
        _ => false,
    }
}

/// Acción que ejecuta la baldosa; reutiliza una acción que ya ofrecen los paneles de la shell.
fn act_of(st: &State, k: &str) -> Act {
    match k {
        "wifi" => Act::Wifi(!wifi_on(st)),
        "bt" => Act::BtPower(!st.bt.powered),
        "dnd" => Act::Dnd,
        "night" => Act::NightToggle,
        "mic" => Act::MicMute,
        "mute" => Act::VolMute,
        "theme" => Act::SCycle(if st.set.light { "theme_dark" } else { "theme_light" }),
        "settings" => Act::Settings,
        "lock" => Act::LockNow,
        "power" => Act::Power,
        _ => Act::Block,
    }
}

/// Página de la baldosa: muestra el popup detallado del mismo módulo de barra.
fn page_of(k: &str) -> Option<&'static str> {
    match k {
        "wifi" => Some("net"),
        "bt" => Some("bt"),
        "mute" | "mic" => Some("sound"),
        _ => None,
    }
}

/// Selecciona el icono según el estado; campana y sonido se muestran tachados cuando están desactivados.
fn icon_of(st: &State, k: &str, icon: &'static str) -> &'static str {
    match k {
        "dnd" if !st.set.dnd => "bell",
        "mute" if st.audio.muted => "mute",
        _ => icon,
    }
}

/// Lee el tiempo de actividad del sistema desde /proc/uptime al dibujar el panel, que permanece abierto poco tiempo.
fn uptime() -> String {
    let s = std::fs::read_to_string("/proc/uptime").ok().and_then(|t| t.split_whitespace().next()?.parse::<f64>().ok()).unwrap_or(0.0) as u64;
    let (d, h, m) = (s / 86400, s / 3600 % 24, s / 60 % 60);
    if d > 0 {
        crate::tf!("работает {} д {} ч {} мин", "up {} d {} h {} min", "ligado há {} d {} h {} min", d, h, m)
    } else {
        crate::tf!("работает {} ч {} мин", "up {} h {} min", "ligado há {} h {} min", h, m)
    }
}

/// Control vertical segmentado con celdas de abajo arriba, icono y porcentaje debajo (al pulsarlos abre una página).
/// `off` lo muestra apagado.
fn slider_pct(v: f32) -> i32 {
    (v.clamp(0.0, 1.0) * 100.0).round() as i32
}

fn vslider(ui: &mut Ui, r: R, icon: &str, v: f32, off: bool, act: Act, page: &'static str) {
    let t = ui.t;
    let hov = act != Act::Block && ui.hover(r);
    ui.cv.pxbox(r, &BoxStyle::new(t.surface, if hov { t.red } else { t.border }));
    let track = R::new(r.x + 12, r.y + 10, r.w - 24, r.h - 62);
    let cells = 12;
    let ch = (track.h - (cells - 1) * 2) / cells;
    let value = v.clamp(0.0, 1.0);
    let on = if off { 0 } else { (value * cells as f32).round() as i32 };
    for i in 0..cells {
        let y = track.y + track.h - (i + 1) * ch - i * 2;
        ui.cv.fill(R::new(track.x, y, track.w, ch), if i < on { t.red } else { t.surface_hi.lerp(t.border, 0.45) });
    }
    ui.cv.icon(icon, r.x + r.w / 2 - 7, r.bottom() - 46, 2, if off { t.text_faint } else { t.red });
    let pct = if off { "—".to_string() } else { format!("{}%", slider_pct(value)) };
    ui.text_center(PX, R::new(r.x, r.bottom() - 26, r.w, 20), &pct, if off { t.text_faint } else { t.text });
    // El control de volumen sigue siendo arrastrable si está silenciado; si no hay retroiluminación (Act::Block), no hay nada que controlar.
    if act != Act::Block {
        ui.zone(R::new(r.x, track.y - 4, r.w, track.h + 8), act, Cur::Pointer);
    }
    // La parte inferior (icono y porcentaje) abre la página de dispositivos, aplicaciones o monitores.
    let foot = R::new(r.x, track.bottom() + 4, r.w, r.bottom() - track.bottom() - 4);
    if ui.hover(foot) {
        ui.cv.icon("right", r.right() - 13, r.bottom() - 44, 1, t.text_dim);
    }
    ui.zone(foot, Act::CtlPage(page), Cur::Pointer);
}

pub fn draw(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    const GAP: i32 = 10;
    let side = (b.w - (MAX as i32 - 1) * GAP) / MAX as i32;
    let top_h = TOP_H;
    let sw = 60;
    // Reloj sobre el fondo: al pulsarlo, abre el selector de fondos.
    let card = R::new(b.x, b.y, b.w - 2 * sw - GAP - 12, top_h);
    ui.cv.pxbox(card, &BoxStyle::new(t.code_bg, t.border));
    let inner = card.inset(2);
    ui.cv.push_clip(inner);
    if !st.wall_parked {
        let wall = st.popup.as_ref().and_then(|p| st.wall_by_output.get(&p.at.0)).or(st.wall.as_ref());
        if let Some(img) = wall {
            let k = (inner.w as f32 / img.w.max(1) as f32).max(inner.h as f32 / img.h.max(1) as f32);
            let (dw, dh) = ((img.w as f32 * k).ceil() as i32, (img.h as f32 * k).ceil() as i32);
            ui.cv.image_scaled(img, R::new(inner.x + (inner.w - dw) / 2, inner.y + (inner.h - dh) / 2, dw, dh), 1.0);
        }
    }
    ui.cv.fill(inner, aspire_px::face::veil(&t, Some(0.45)));
    ui.cv.pop_clip();
    if ui.hover(card) {
        ui.cv.icon("image", card.right() - 26, card.y + 10, 2, t.text);
    }
    ui.zone(card, Act::SWall("browse"), Cur::Pointer);
    let tm = local_now();
    let face = font::px(48);
    let time = if st.set.clock_seconds { format!("{:02}:{:02}:{:02}", tm.hour, tm.min, tm.sec) } else { format!("{:02}:{:02}", tm.hour, tm.min) };
    let (lx, ty) = (card.x + 16, card.y + 14);
    ui.text(face, lx, ty, &time, t.text_hi);
    let date = aspire_px::i18n::long_date(crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]), tm.day as u32, (tm.mon - 1) as usize, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]));
    let ly = ty + ui.f.line(face) + 4;
    ui.cv.text_in(ui.f, PX, R::new(lx, ly, card.w - 32, 18), &date, t.text);
    // Pie de la tarjeta: tiempo de actividad o, al pasar el cursor sobre una baldosa, su nombre (las baldosas solo tienen iconos).
    let tiles: Vec<&(&str, &str, &str)> = st.set.control_tiles.iter().filter_map(|k| TILES.iter().find(|x| x.0 == k)).take(MAX).collect();
    let n = tiles.len() as i32;
    let mut y = b.y + top_h + 12;
    // Música actual: portada, pista y tres botones.
    if !st.media.title.is_empty() {
        media_row(ui, st, R::new(b.x, y, b.w, MEDIA_H));
        y += MEDIA_H + 10;
    }
    let x0 = b.x + (b.w - n * side - (n - 1).max(0) * GAP) / 2;
    let tile_y = y;
    let at = |i: usize| R::new(x0 + i as i32 * (side + GAP), tile_y, side, side);
    let active_fill = t.active_indicator_on(t.surface);
    let active_fg = t.active_foreground(active_fill);
    match (0..tiles.len()).find(|i| ui.hover(at(*i))) {
        Some(i) => ui.text_in(PX, R::new(lx, card.bottom() - 30, card.w - 32, 18), tiles[i].1, t.text),
        None => ui.cv.text_in(ui.f, PX, R::new(lx, card.bottom() - 30, card.w - 32, 18), &uptime(), t.text_dim.lerp(t.text, 0.5)),
    };
    // Los controles ocupan toda la altura de la sección del reloj.
    let sx = card.right() + 12;
    let a = &st.audio;
    vslider(ui, R::new(sx, b.y, sw, top_h), if a.muted { "mute" } else { "speaker" }, a.volume as f32, a.muted, Act::CtlVol, "sound");
    let lv = crate::ddc::level(st, "");
    vslider(ui, R::new(sx + sw + GAP, b.y, sw, top_h), "sun", lv.unwrap_or(0.0), lv.is_none(), if lv.is_some() { Act::CtlBright } else { Act::Block }, "bright");
    // Baldosas: cuadrados centrados en la fila, solo con iconos.
    for (i, (k, _, icon)) in tiles.into_iter().enumerate() {
        let rr = at(i);
        let on = lit(st, k);
        let hov = ui.hover(rr);
        ui.cv.pxbox(rr, &BoxStyle::new(if on { active_fill } else if hov { t.surface_hi } else { t.surface }, if on { active_fg } else if hov { t.red } else { t.border }).bevel(true));
        ui.cv.icon(icon_of(st, k, icon), rr.x + (rr.w - 28) / 2, rr.y + (rr.h - 28) / 2, 4, if on { active_fg } else { t.text });
        ui.zone(rr, act_of(st, k), Cur::Pointer);
        // La esquina con flecha abre la página de la baldosa (redes, dispositivos o salidas de audio).
        if let Some(pg) = page_of(k) {
            let c = R::new(rr.right() - 18, rr.bottom() - 18, 16, 16);
            let ch = ui.hover(c);
            let corner_fill = if on { active_fg } else if ch { t.ember } else { t.surface_hi.lerp(t.border, 0.5) };
            ui.cv.fill(c, corner_fill);
            ui.cv.icon("right", c.x + 5, c.y + 4, 1, if on { active_fill } else if ch { t.active_foreground(corner_fill) } else { t.text });
            ui.zone(c, Act::CtlPage(pg), Cur::Pointer);
        }
    }
    y += side + 14;
    bar_row(ui, st, R::new(b.x, y, b.w, FOOT_H));
}

/// Fila de música: portada (o ecualizador), artista y pista; anterior, reproducir y siguiente.
fn media_row(ui: &mut Ui, st: &State, r: R) {
    let t = ui.t;
    let m = &st.media;
    ui.cv.pxbox(r, &BoxStyle::new(t.surface, t.border));
    let a = R::new(r.x + 4, r.y + 4, r.h - 8, r.h - 8);
    match st.art.get(&m.art).cloned().flatten() {
        Some(photo) => {
            crate::widgets::cover_image(ui, st, &photo, a);
            ui.cv.outline(a, t.border, 1);
        }
        None => {
            ui.cv.fill(a, t.code_bg);
            if st.set.media_viz != "off" {
                crate::widgets::viz(ui, st, a, &st.set.media_viz, t.red);
            } else {
                ui.cv.icon_in("music", a, 2, t.text_faint);
            }
        }
    }
    let bw = 26;
    let tx = a.right() + 10;
    let tw = r.right() - tx - 3 * (bw + 4) - 8;
    let text = R::new(tx, r.y + 4, tw, r.h - 8);
    let hov = ui.hover(text);
    ui.cv.text_in(ui.f, PX, R::new(tx, r.y + 5, tw, 18), &m.title, if hov { t.text_hi } else { t.text });
    let sub = if m.artist.is_empty() { crate::i18n::tr(if m.playing() { "играет" } else { "пауза" }).to_string() } else { m.artist.clone() };
    ui.cv.text_in(ui.f, PX, R::new(tx, r.y + 23, tw, 18), &sub, t.text_dim);
    // Al pulsar la pista, abre el popup completo de música.
    ui.zone(text, Act::Popup("media"), Cur::Pointer);
    let mut bx = r.right() - 3 * (bw + 4) - 4;
    for (icon, act) in [("prev", Act::MediaPrev), (if m.playing() { "pause" } else { "play" }, Act::MediaPlay), ("next", Act::MediaNext)] {
        let br = R::new(bx, r.y + (r.h - bw) / 2, bw, bw);
        let main = matches!(act, Act::MediaPlay);
        let h = ui.hover(br);
        ui.cv.pxbox(br, &BoxStyle::new(if main { t.red } else if h { t.surface_hi } else { t.panel }, if h { t.ember } else { t.border }).bevel(true));
        ui.cv.icon(icon, br.x + 6, br.y + 6, 2, if main { t.on_accent } else { t.text });
        ui.zone(br, act, Cur::Pointer);
        bx += bw + 4;
    }
}

/// Fila de barra: elige el borde de pantalla con cuatro flechas y abre Ajustes → Barra → Aspecto.
fn bar_row(ui: &mut Ui, st: &State, r: R) {
    let t = ui.t;
    ui.cv.fill(R::new(r.x, r.y - 7, r.w, 1), t.border.fade(0.6));
    let lw = ui.w(PX, "бар") + 10;
    ui.text_in(PX, R::new(r.x, r.y, lw, r.h), "бар", t.text_faint);
    let mut x = r.x + lw;
    for ((k, name), icon) in crate::bar::EDGES.iter().zip(["up", "down", "left", "right"]) {
        let br = R::new(x, r.y, 30, r.h);
        let on = st.set.bar_pos == *k;
        let h = ui.hover(br);
        let active_fill = t.active_indicator_on(t.surface);
        let active_fg = t.active_foreground(active_fill);
        ui.cv.pxbox(br, &BoxStyle::new(if on { active_fill } else if h { t.surface_hi } else { t.surface }, if on { active_fg } else if h { t.red } else { t.border }));
        ui.cv.icon(icon, br.x + 8, br.y + (br.h - 14) / 2, 2, if on { active_fg } else { t.text });
        ui.zone(br, if on { Act::Block } else { Act::SPlace("bar_pos", k) }, Cur::Pointer);
        if h {
            ui.text_in(PX, R::new(r.x + lw + 4 * 34 + 4, r.y, 120, r.h), name, t.text_dim);
        }
        x += 34;
    }
    let label = "настроить бар";
    let bw = ui.w(PX, label) + 44;
    ui.button(R::new(r.right() - bw, r.y, bw, r.h), label, "gear", Tone::Ghost, false, true, Act::OpenTab("bar"));
}

// ── Popup de brillo (#38): retroiluminación del portátil y monitores por DDC/CI ───────────────
const ROW: i32 = 46;

/// Devuelve un mensaje de ayuda si no hay monitores, falta ddcutil o no hay respuesta.
fn bright_hint(st: &State) -> &'static str {
    let output = st.popup.as_ref().map(|p| p.at.0.as_str()).unwrap_or_default();
    bright_hint_for(st.ddc.why, st.ddc.mons.is_empty(), output)
}

fn bright_hint_for(why: crate::ddc::Why, no_monitors: bool, output: &str) -> &'static str {
    if crate::displays::is_internal_output(output) || !no_monitors {
        ""
    } else {
        crate::ddc::hint(why)
    }
}

pub fn bright_size(st: &State) -> (i32, i32) {
    let rows = st.bright.is_some() as i32 + st.ddc.mons.len() as i32;
    let hint = if bright_hint(st).is_empty() { 0 } else { 44 };
    (400, 44 + 36 + rows * ROW + hint + if rows == 0 && hint == 0 { 30 } else { 0 } + 40)
}

pub fn bright(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let mut y = crate::popups::head(ui, b, "sun", "яркость", "");
    let pct = |v: f32| format!("{}%", (v * 100.0).round());
    if let Some(v) = st.bright {
        ui.slider(R::new(b.x, y, b.w, 40), "экран ноутбука", v, &pct(v), 20, Act::Bright(-1));
        y += ROW;
    }
    for (i, m) in st.ddc.mons.iter().enumerate() {
        let name = if m.out.is_empty() || m.name == m.out { m.name.clone() } else { format!("{} · {}", m.name, m.out) };
        ui.slider(R::new(b.x, y, b.w, 40), &name, m.val, &pct(m.val), 20, Act::Bright(i as i32));
        y += ROW;
    }
    let h = bright_hint(st);
    if !h.is_empty() {
        ui.wrap(PX, R::new(b.x, y + 2, b.w, 40), h, t.text_faint, 2);
        y += 44;
    } else if st.bright.is_none() && st.ddc.mons.is_empty() {
        ui.text_in(PX, R::new(b.x, y + 2, b.w, 20), "яркостью здесь управлять нечем", t.text_faint);
        y += 30;
    }
    // Luz nocturna: otro ajuste para cuidar la vista, justo debajo.
    ui.cv.fill(R::new(b.x, y + 2, b.w, 1), t.border);
    // el indicador sigue la preferencia (encendido al activar), no si wlsunset ya calienta
    ui.toggle(R::new(b.x, y + 8, b.w, 24), "ночной свет", "", st.set.night, Act::NightToggle);
}

impl App {
    /// Aplica los controles del panel: envía el volumen al sistema mediante pactl y el brillo a logind (bright::set).
    /// Si no hay retroiluminación, ajusta los monitores por DDC/CI; actualiza la pantalla de inmediato, sin esperar eventos.
    pub fn control_drag(&mut self, act: &Act, frac: f32) {
        match act {
            Act::CtlVol => {
                // Redondea en incrementos del 5 %, igual que la rueda y las teclas.
                let snapped = ((frac * 20.0).round() / 20.0) as f64;
                self.st.audio.volume = snapped;
                crate::audio::set_volume(snapped);
            }
            Act::CtlBright if self.st.bright.is_some() => {
                self.st.bright = Some(frac.max(0.01));
                crate::bright::set(frac);
            }
            Act::CtlBright => self.ddc_all(frac),
            _ => return,
        }
        self.dirty_where(|k| matches!(k, SKind::Popup | SKind::Bar));
    }

    /// Página del centro de control (#39): muestra el popup del módulo en el lugar del panel; Atrás vuelve al centro de control.
    pub fn control_page(&mut self, kind: &'static str) {
        let Some(p) = self.st.popup.as_mut() else { return };
        if !crate::popups::KINDS.contains(&kind) {
            return;
        }
        let back = if p.kind == "control" { Some("control") } else { p.back };
        p.kind = kind;
        p.back = back;
        match kind {
            "net" => crate::net::refresh_wifi(self.tx.clone()),
            "bt" => crate::net::refresh_bt(self.tx.clone()),
            "bright" => self.ddc_want(true),
            _ => {}
        }
        self.popup_moved();
    }

    /// Vuelve de una página al centro de control.
    pub fn control_back(&mut self) {
        let Some(p) = self.st.popup.as_mut() else { return };
        let Some(back) = p.back.take() else { return };
        p.kind = back;
        self.st.field_focus = None;
        self.st.wifi_target.clear();
        self.ddc_want(true);
        self.popup_moved();
    }

    /// El popup cambió en el sitio: actualiza tamaño, reproductor, ecualizador y módulos de barra para reflejar el popup activo.
    fn popup_moved(&mut self) {
        self.lyrics_want();
        self.viz_sync();
        self.resize_popup();
        self.dirty_where(|k| matches!(k, SKind::Popup | SKind::Bar));
    }

    /// Clic derecho en el espacio vacío de la barra: abre el centro de control o lo cierra si ya está abierto en una de sus páginas.
    pub fn toggle_control(&mut self, out: &str, at: (i32, i32)) {
        if self.st.popup_is("control") || self.st.popup.as_ref().is_some_and(|p| p.back.is_some()) {
            self.close_popup();
        } else {
            self.open_popup("control", out, at);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn control_slider_labels_stay_within_zero_to_one_hundred_percent() {
        assert_eq!(super::slider_pct(0.0), 0);
        assert_eq!(super::slider_pct(0.5), 50);
        assert_eq!(super::slider_pct(1.0), 100);
        assert_eq!(super::slider_pct(2.0), 100);
    }

    #[test]
    fn wifi_indicator_uses_radio_power_even_without_an_internet_route() {
        assert!(super::wifi_on_state(true, true, false));
        assert!(!super::wifi_on_state(true, false, true));
        assert!(super::wifi_on_state(false, false, true));
        assert!(!super::wifi_on_state(false, false, false));
    }

    #[test]
    fn ddc_install_hint_only_appears_on_external_outputs() {
        use crate::ddc::Why;

        assert!(super::bright_hint_for(Why::NoTool, true, "HDMI-A-1").contains("ddcutil"));
        assert_eq!(super::bright_hint_for(Why::NoTool, true, "eDP-1"), "");
        assert_eq!(super::bright_hint_for(Why::NoTool, false, "HDMI-A-1"), "");
    }
}
