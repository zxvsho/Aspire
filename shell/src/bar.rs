// Barra mate oscura en cualquier borde de la pantalla (bar_pos: arriba, abajo, izquierda, derecha),
// con una línea fina hacia el escritorio. Los módulos y su orden se configuran en bar_left,
// bar_center y bar_right; en una barra lateral corresponden a arriba, centro y abajo.

use crate::app::{App, SKind, State};
use crate::clock::{local_now, RU_DAY};
use crate::config::Settings;
use crate::font;
use crate::gfx::{BoxStyle, C, R};
use crate::icons;
use crate::theme::CLEAR;
use crate::ui::{Act, Cur, Tone, Ui};

fn hour12(hour: u32) -> u32 {
    match hour % 12 {
        0 => 12,
        hour => hour,
    }
}

fn meridiem(hour: u32) -> &'static str {
    if hour % 24 < 12 { "AM" } else { "PM" }
}

fn gpu_module_visible(sys: &crate::sys::Sys) -> bool {
    sys.has_gpu
}

fn clock_time(hour: u32, min: u32, sec: Option<u32>) -> String {
    match sec {
        Some(sec) => format!("{}:{min:02}:{sec:02} {}", hour12(hour), meridiem(hour)),
        None => format!("{}:{min:02} {}", hour12(hour), meridiem(hour)),
    }
}

fn clock_parts(hour: u32, min: u32, sec: Option<u32>) -> Vec<String> {
    let mut parts = vec![hour12(hour).to_string(), meridiem(hour).to_string(), format!("{min:02}")];
    if let Some(sec) = sec {
        parts.push(format!("{sec:02}"));
    }
    parts
}

/// Geometría de la barra en el monitor: `ow` es la longitud junto al borde (ancho arriba/abajo,
/// alto en los laterales). Devuelve el margen del borde, el margen lateral y el grosor.
/// Se ancla al borde elegido y a los dos adyacentes; los márgenes laterales determinan su longitud,
/// así MangoWM la conserva como primera superficie y no la acortan zonas exclusivas ajenas.
/// La tira ocupa todo el ancho junto al borde; la tira y la pastilla comparten grosor y no tienen sombra.
pub fn geo(s: &Settings, ow: i32) -> (i32, i32, i32) {
    geo_on(s, ow)
}

/// La barra ocupa el mismo porcentaje de la longitud disponible en cada monitor.
fn geo_on(s: &Settings, ow: i32) -> (i32, i32, i32) {
    let m = if s.bar_float { s.num("bar_margin") } else { 0 };
    let pc = s.num("bar_width_pc");
    let h = s.num("bar_height");
    if strip(s) {
        return (0, 0, h);
    }
    let side = if pc >= 100 {
        m
    } else {
        // El ancho de la pastilla es una fracción del monitor actual, con un mínimo de 240 px
        // y sin superar su borde; en monitores estrechos prevalece el límite disponible.
        let hi = (ow - 2 * m).max(1);
        let w = (ow.max(1) * pc / 100).clamp(240.min(hi), hi);
        ((ow - w) / 2).max(m)
    };
    (m, side, h)
}

/// Indica si la barra está en el borde inferior de la pantalla.
pub fn low(s: &Settings) -> bool {
    s.bar_pos == "bottom"
}

/// Indica si la barra es lateral y organiza los módulos en una columna.
pub fn vert(s: &Settings) -> bool {
    matches!(s.bar_pos.as_str(), "left" | "right")
}

/// Bordes disponibles para la barra en Ajustes: valor y etiqueta.
pub const EDGES: &[(&str, &str)] = &[("top", "сверху"), ("bottom", "снизу"), ("left", "слева"), ("right", "справа")];

/// Indica si la barra ocupa todo el ancho junto al borde, en vez de ser una placa.
pub fn strip(s: &Settings) -> bool {
    !s.bar_float && !s.bar_pila && s.num("bar_width_pc") >= 100
}

fn bar_panel(t: aspire_px::theme::Theme, set: &Settings) -> C {
    if set.lite { t.panel } else { t.glass_panel() }
}

pub fn draw(ui: &mut Ui, st: &State, out: &str, w: i32, h: i32) {
    if vert(&st.set) {
        return draw_v(ui, st, out, h);
    }
    let t = ui.t;
    let set = &st.set;
    #[allow(non_snake_case)]
    let H = set.num("bar_height");
    if set.bar_pila {
        return draw_pila(ui, st, out, w, H);
    }
    // Fondo vacío de la barra (los módulos se dibujan encima); clic derecho abre el centro de control.
    ui.zone(R::new(0, 0, w, H), Act::BarBg, Cur::Default);
    let panel = bar_panel(t, set);
    if strip(set) {
        if set.blur_on() {
            ui.cv.blur_rect(R::new(0, 0, w, H), 0);
        }
        ui.cv.fill(R::new(0, 0, w, H), panel);
        // La línea va hacia el escritorio: abajo para la barra superior y arriba para la inferior.
        if set.bar_border {
            ui.cv.fill(R::new(0, if low(set) { 0 } else { H - 1 }, w, 1), t.red);
        }
    } else {
        let edge = if set.bar_border { t.red } else { panel };
        ui.cv.pxbox(R::new(0, 0, w, H), &BoxStyle::new(panel, edge));
    }

    let mid = set.num("bar_mid");
    let (pad_l, pad_r) = (set.num("bar_pad_l"), set.num("bar_pad_r"));
    // Las ventanas (#28) son un módulo más y pueden estar en cualquier grupo: su ancho depende de cuántas haya.
    // Si falta espacio, solo se comprime este módulo (botones y títulos más estrechos); se asigna al primer grupo que lo contiene.
    let has = |l: &[String]| l.iter().any(|m| m == "tasks");
    let at = if has(&set.bar_left) { 0 } else if has(&set.bar_center) { 1 } else if has(&set.bar_right) { 2 } else { 3 };
    let nat = tasks_width(st, out, i32::MAX);
    let tw = |g: usize, full: i32| if g == at { full } else { 0 };
    let mut grow = |full: i32| {
        let lw = row(ui, st, out, &mut set.bar_left.iter(), 0, 1, false, tw(0, full));
        let cw = row(ui, st, out, &mut set.bar_center.iter(), 0, 1, false, tw(1, full));
        let rw = row(ui, st, out, &mut set.bar_right.iter(), 0, 1, false, tw(2, full));
        let mids = mid * ((lw > 0 && (cw > 0 || rw > 0)) as i32 + (cw > 0 && rw > 0) as i32);
        lw + cw + rw + mids
    };
    let over = if at < 3 && nat > 0 { grow(nat) - (w - pad_l - pad_r) } else { 0 };
    let tw_now = if over > 0 { tasks_width(st, out, nat - over) } else { nat };
    let left_end = row(ui, st, out, &mut set.bar_left.iter(), pad_l, 1, true, tw(0, tw_now));
    let right_start = row(ui, st, out, &mut set.bar_right.iter().rev(), w - pad_r, -1, true, tw(2, tw_now));

    // Centro: entre los módulos de la izquierda y la derecha.
    let x0 = if left_end > pad_l { left_end + mid } else { left_end };
    let x1 = if right_start < w - pad_r { right_start - mid } else { right_start };
    let ctw = tw(1, tw_now);
    let gw = row(ui, st, out, &mut set.bar_center.iter(), 0, 1, false, ctw);
    // Centrado como el reloj de la mayoría de shells. Un grupo izquierdo largo (por ejemplo, la pista en Música)
    // desplaza el centro lo justo para evitar solapamientos; after-left lo coloca justo después del grupo izquierdo.
    let cx = if set.bar_center_align == "after-left" { x0 } else { (w / 2 - gw / 2).clamp(x0, (x1 - gw).max(x0)) };
    ui.cv.push_clip(R::new(x0, 0, (x1 - x0).max(0), H));
    row(ui, st, out, &mut set.bar_center.iter(), cx, 1, true, ctw);
    ui.cv.pop_clip();
}

/// Modo pila: tres placas unidas al borde de la pantalla (izquierda, centro y derecha)
/// con huecos transparentes entre ellas. Funciona con la barra fija o flotante y con
/// cualquier ancho de barra; no fuerza márgenes ni ocupa todo el ancho.
#[allow(non_snake_case)]
fn draw_pila(ui: &mut Ui, st: &State, out: &str, w: i32, H: i32) {
    let t = ui.t;
    let set = &st.set;
    let pod_pad = 12;
    let gap = 6;
    let has = |l: &[String]| l.iter().any(|m| m == "tasks");
    let at = if has(&set.bar_left) { 0 } else if has(&set.bar_center) { 1 } else if has(&set.bar_right) { 2 } else { 3 };
    let nat = tasks_width(st, out, i32::MAX);
    let tw = |g: usize, full: i32| if g == at { full } else { 0 };
    let gap_sum = |lw: i32, cw: i32, rw: i32| {
        let shown = (lw > 0) as i32 + (cw > 0) as i32 + (rw > 0) as i32;
        let pad = |x: i32| if x > 0 { x + pod_pad * 2 } else { 0 };
        pad(lw) + pad(cw) + pad(rw) + gap * (shown - 1).max(0)
    };
    let mut grow = |full: i32| {
        let lw = row(ui, st, out, &mut set.bar_left.iter(), 0, 1, false, tw(0, full));
        let cw = row(ui, st, out, &mut set.bar_center.iter(), 0, 1, false, tw(1, full));
        let rw = row(ui, st, out, &mut set.bar_right.iter(), 0, 1, false, tw(2, full));
        gap_sum(lw, cw, rw)
    };
    let over = if at < 3 && nat > 0 { grow(nat) - w } else { 0 };
    let tw_now = if over > 0 { tasks_width(st, out, nat - over) } else { nat };
    let lw = row(ui, st, out, &mut set.bar_left.iter(), 0, 1, false, tw(0, tw_now));
    let cw = row(ui, st, out, &mut set.bar_center.iter(), 0, 1, false, tw(1, tw_now));
    let rw = row(ui, st, out, &mut set.bar_right.iter(), 0, 1, false, tw(2, tw_now));

    let media_active = st.media.playing();
    let fill = bar_panel(t, set);
    let side_edge = if set.bar_border { t.red } else { t.border };
    let hero_edge = if set.bar_border || media_active { t.red } else { t.border.lerp(t.red, 0.55) };
    let hero_fill = if media_active { fill.lerp(t.surface_hi, 0.35) } else { fill };
    let draw_plate = |ui: &mut Ui, r: R, hero: bool| {
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        let st_box = BoxStyle::new(if hero { hero_fill } else { fill }, if hero { hero_edge } else { side_edge }).bevel(true);
        ui.zone(r, Act::BarBg, Cur::Default);
        if set.blur_on() {
            ui.cv.blur_rect(r, 0);
        }
        if set.bar_float {
            ui.cv.pxbox(r, &st_box.shadow(4));
        } else {
            ui.cv.pxbox(r, &st_box);
        }
        if media_active && hero {
            ui.cv.fill(R::new(r.x + 8, r.bottom() - 2, (r.w - 16).max(0), 1), t.red.fade(0.7));
        }
    };

    // Las tres placas se anclan al borde: izquierda a la izquierda, derecha a la derecha,
    // centro en el medio (desplazado solo si no cabe entre las otras dos).
    let lp = if lw > 0 { lw + pod_pad * 2 } else { 0 };
    let rp = if rw > 0 { rw + pod_pad * 2 } else { 0 };
    let cp = if cw > 0 { cw + pod_pad * 2 } else { 0 };
    let left_edge = if lw > 0 { lp + gap } else { 0 };
    let right_edge = if rw > 0 { w - rp - gap } else { w };
    let cw_fit = cp.min((right_edge - left_edge).max(0));
    let cx = if cw > 0 { (w / 2 - cw_fit / 2).clamp(left_edge, (right_edge - cw_fit).max(left_edge)) } else { 0 };

    if lw > 0 {
        let pr = R::new(0, 0, lp, H);
        draw_plate(ui, pr, false);
        row(ui, st, out, &mut set.bar_left.iter(), pod_pad, 1, true, tw(0, tw_now));
    }
    if rw > 0 {
        let pr = R::new(w - rp, 0, rp, H);
        draw_plate(ui, pr, false);
        row(ui, st, out, &mut set.bar_right.iter().rev(), w - pod_pad, -1, true, tw(2, tw_now));
    }
    if cw > 0 && cw_fit > 0 {
        let pr = R::new(cx, 0, cw_fit, H);
        draw_plate(ui, pr, true);
        ui.cv.push_clip(R::new(pr.x + 4, 0, (pr.w - 8).max(0), H));
        row(ui, st, out, &mut set.bar_center.iter(), pr.x + pod_pad, 1, true, tw(1, tw_now));
        ui.cv.pop_clip();
    }
}

/// Dibuja o mide una fila de módulos desde x0 en la dirección `dir` (1 a la derecha, -1 a la izquierda).
/// Solo muestra separadores entre módulos visibles, sin pares ni separadores sueltos en los extremos.
/// Devuelve el borde exterior del último módulo (x0 si está vacía); `draw = false` solo mide y `tw` es el ancho de ventanas de la fila.
#[allow(clippy::too_many_arguments)]
fn row(ui: &mut Ui, st: &State, out: &str, list: &mut dyn Iterator<Item = &String>, x0: i32, dir: i32, draw: bool, tw: i32) -> i32 {
    let (gap, sw) = (st.set.num("bar_gap"), st.set.num("bar_sep_w"));
    #[allow(non_snake_case)]
    let H = st.set.num("bar_height");
    let mut x = x0;
    let (mut pending, mut any) = (false, false);
    for m in list {
        if m == "sep" {
            pending = any;
            continue;
        }
        let mw = if m == "tasks" { tw } else { module(ui, st, out, m, 0, true) };
        if mw == 0 {
            continue;
        }
        if any {
            x += dir * gap;
        }
        if pending {
            if draw {
                sep(ui, st, if dir > 0 { x } else { x - sw }, sw);
            }
            x += dir * (sw + gap);
            pending = false;
        }
        if draw {
            let mx = if dir > 0 { x } else { x - mw };
            if m == "tasks" {
                tasks(ui, st, out, R::new(mx, 0, mw, H - 1));
            } else {
                module(ui, st, out, m, mx, false);
            }
        }
        x += dir * mw;
        any = true;
    }
    x
}

/// Dibuja un separador de ancho `w` desde `x`: puntos, línea, celdas o espacio vacío.
fn sep(ui: &mut Ui, st: &State, x: i32, w: i32) {
    let t = ui.t;
    #[allow(non_snake_case)]
    let H = st.set.num("bar_height");
    let c = match st.set.bar_sep_color.as_str() {
        "accent" => t.red,
        "dim" => t.text_faint,
        _ => t.border,
    };
    let cx = x + w / 2 - 1;
    match st.set.bar_sep.as_str() {
        "line" => ui.cv.fill(R::new(cx, 7, 1, H - 14), c),
        "blocks" => {
            for i in 0..3 {
                ui.cv.fill(R::new(cx, H / 2 - 7 + i * 5, 3, 3), c);
            }
        }
        "gap" => {}
        _ => ui.cv.sep(cx, H / 2, c),
    }
}

fn bar_font(st: &State) -> font::Face {
    font::px((st.set.num("bar_height") / 2).clamp(12, 24) as u16)
}

fn bar_font_px(st: &State) -> i32 {
    (st.set.num("bar_height") / 2).clamp(12, 24)
}

fn bar_icon_cell(st: &State) -> i32 {
    (st.set.num("bar_height") / 16).clamp(1, 3)
}

fn bar_icon_size(st: &State) -> i32 {
    7 * bar_icon_cell(st)
}

fn battery_bar_layout(cell: i32, text_width: i32) -> (i32, i32) {
    let text_x = 11 * cell + 6;
    (text_x + text_width, text_x)
}

fn bar_icon(ui: &mut Ui, st: &State, name: &str, x: i32, cy: i32, c: crate::gfx::C) {
    let cell = bar_icon_cell(st);
    let size = 7 * cell;
    ui.cv.icon(name, x, cy - size / 2, cell, c);
}

/// Dibuja el icono de bandeja de 16×16 con la esquina superior izquierda en (x, y), en la barra o el popup `tray`.
/// `pixel` (trayPixel, #19) lo representa con celdas en tonos de la paleta, igual que el dock y el lanzador en modo pixelado.
pub fn tray_icon(ui: &mut Ui, it: &crate::dbus::TrayItem, x: i32, y: i32, pixel: bool) {
    let t = ui.t;
    // Prioriza el archivo de icono de la aplicación, después el tema de iconos y, por último, su imagen (IconPixmap).
    let name = &it.icon;
    // Para el estilo pixelado usa una fuente mayor y promedia la cuadrícula por área.
    let src = if pixel { 64 } else { 16 };
    let img = it.file.as_ref().and_then(|f| ui.ic.file(std::path::Path::new(f), src)).or_else(|| if name.is_empty() { None } else { ui.ic.get(name, src) }).or_else(|| it.pixmap.clone());
    match img {
        Some(img) if pixel => {
            let p = ui.ic.pixeled(&img, 16);
            ui.cv.image(&p, x, y, 1.0);
        }
        Some(img) => ui.cv.image(&img, x, y, 1.0),
        None => ui.cv.icon("dots", x + 1, y + 1, 2, t.text_dim),
    }
}

/// Dibuja o mide un módulo de la barra desde el borde izquierdo `x` y devuelve su ancho.
fn module(ui: &mut Ui, st: &State, out: &str, m: &str, x: i32, measure: bool) -> i32 {
    let t = ui.t;
    #[allow(non_snake_case)]
    let PX = bar_font(st);
    let icon_w = bar_icon_size(st);
    #[allow(non_snake_case)]
    let H = st.set.num("bar_height");
    let cy = (H - 1) / 2;
    match m {
        "launcher" => {
            if !measure {
                let w = (icon_w + 12).max(26);
                let r = R::new(x, 0, w, H - 1);
                let hov = ui.hover(r) || st.modal == Some(crate::app::Modal::Launcher);
                match st.set.menu_icon.as_str() {
                    "distro" => bar_icon(ui, st, "arch", x + (w - icon_w) / 2, cy, if hov { t.red } else { t.text }),
                    "aspire" => bar_icon(ui, st, "aspire", x + (w - icon_w) / 2, cy, if hov { t.red } else { t.text }),
                    _ => {
                        let cell = bar_icon_cell(st);
                        let dot = 3 * cell;
                        let gap = cell;
                        let span = dot * 2 + gap;
                        let sx = x + (w - span) / 2;
                        let sy = cy - span / 2;
                        for i in 0..4 {
                            let c = if i == 0 || hov { t.red } else { t.dim };
                            ui.cv.fill(R::new(sx + (i % 2) * (dot + gap), sy + (i / 2) * (dot + gap), dot, dot), c);
                        }
                    }
                }
                ui.zone(r, Act::Launcher, Cur::Pointer);
            }
            (icon_w + 12).max(26)
        }
        "workspaces" => crate::workspaces::draw(ui, st, out, x, cy, measure),
        "layout" => {
            let Some(symbol) = st.wm.active_layout(out) else { return 0 };
            let symbol: String = symbol.chars().take(6).collect();
            let text_w = ui.w(PX, &symbol);
            let w = icon_w + 6 + text_w;
            if !measure {
                let r = R::new(x - 2, 0, w + 4, H - 1);
                let hov = ui.hover(r);
                bar_icon(ui, st, "grid", x, cy, if hov { t.text_hi } else { t.text_dim });
                ui.text_in(PX, R::new(x + icon_w + 6, 0, text_w, H - 1), &symbol, if hov { t.text_hi } else { t.text });
                ui.zone(r, Act::Block, Cur::Default);
            }
            w
        }
        // Bandeja en modo flecha: un solo botón y los iconos en el popup (popups.rs, `tray`); el punto indica una solicitud pendiente.
        "tray" if st.set.tray_mode == "arrow" => {
            if crate::popups::tray_items(st).next().is_none() {
                return 0;
            }
            if !measure {
                let size = (icon_w + 8).max(22);
                let r = R::new(x, cy - size / 2, size, size);
                let open = st.popup_is("tray");
                let hov = ui.hover(r);
                if hov || open {
                    ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, if open { t.red } else { t.border }));
                }
                bar_icon(ui, st, if open { "up" } else { "down" }, x + (size - icon_w) / 2, cy, if hov || open { t.text_hi } else { t.text_dim });
                if crate::popups::tray_items(st).any(|i| i.status == "NeedsAttention") {
                    ui.cv.fill(R::new(x + 17, cy - 9, 4, 4), t.ember);
                }
                ui.zone(r, Act::Popup("tray"), Cur::Pointer);
            }
            (icon_w + 8).max(22)
        }
        "tray" => {
            let w = crate::popups::tray_items(st).count() as i32 * 24 - 2;
            if measure || w <= 0 {
                return w.max(0);
            }
            let mut ix = x;
            for it in crate::popups::tray_items(st) {
                let r = R::new(ix, cy - 11, 22, 22);
                if ui.hover(r) {
                    ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, t.red));
                }
                tray_icon(ui, it, ix + 3, cy - 8, st.set.tray_pixel);
                ui.zone(r, Act::Tray(it.service.clone()), Cur::Pointer);
                ix += 24;
            }
            w
        }
        "net" => {
            // Muestra el icono de Wi-Fi o Ethernet; evita que un punto junto a la bandeja parezca otro icono (#8).
            let off = !st.sys.online;
            // Usa la ruta predeterminada (sys.rs), no la lista de iwd, que solo está disponible mientras el popup está abierto.
            let wifi = st.sys.wifi || (off && st.net.loaded && st.net.wifi_present && st.net.wifi_on);
            let w = if off { icon_w + 6 + ui.w(PX, "нет сети") } else { icon_w };
            if !measure {
                let r = R::new(x - 2, 0, w + 4, H - 1);
                let hov = ui.hover(r);
                let c = if off { t.ember } else if hov { t.text_hi } else { t.text };
                bar_icon(ui, st, if wifi { "wifi" } else { "lan" }, x, cy, c);
                if off {
                    ui.text_in(PX, R::new(x + icon_w + 6, 0, w, H - 1), "нет сети", t.ember);
                }
                ui.zone(r, Act::Popup("net"), Cur::Pointer);
            }
            w
        }
        "netspeed" => {
            let s = format!("↓{} ↑{}", crate::sys::rate(st.sys.rx), crate::sys::rate(st.sys.tx));
            let w = ui.w(PX, "↓8888K ↑8888K");
            if !measure {
                let r = R::new(x, 0, w, H - 1);
                ui.text_in(PX, r, &s, if ui.hover(r) { t.text } else { t.text_dim });
                ui.zone(r, Act::Popup("net"), Cur::Pointer);
            }
            w
        }
        "privacy" => crate::privacy::bar(ui, st, x, H, measure),
        "bt" => {
            if !st.bt.present {
                return 0;
            }
            let n = st.bt.devices.iter().filter(|d| d.connected).count();
            let label = if n > 0 { n.to_string() } else { String::new() };
            let w = icon_w + if n > 0 { 4 + ui.w(PX, &label) } else { 0 };
            if !measure {
                let r = R::new(x - 2, 0, w + 4, H - 1);
                let hov = ui.hover(r);
                let c = if !st.bt.powered { t.text_faint } else if hov { t.text_hi } else if n > 0 { t.red } else { t.text_dim };
                bar_icon(ui, st, "bt", x, cy, c);
                if n > 0 {
                    ui.text_in(PX, R::new(x + icon_w + 4, 0, w, H - 1), &label, t.text);
                }
                ui.zone(r, Act::Popup("bt"), Cur::Pointer);
            }
            w
        }
        "profile" => {
            if !measure {
                let r = R::new(x - 2, 0, icon_w + 4, H - 1);
                let hov = ui.hover(r);
                let c = if hov { t.text_hi } else if !st.prof.present { t.text_faint } else if st.prof.active == "performance" { t.red } else if st.prof.active == "power-saver" { t.ok } else { t.text_dim };
                bar_icon(ui, st, st.prof.icon(), x, cy, c);
                ui.zone(r, Act::Popup("profile"), Cur::Pointer);
            }
            icon_w
        }
        "bat" => {
            // Batería del portátil; si no existe, oculta el módulo. El icono escala con la altura de la barra.
            let Some(bat) = st.sys.bat else { return 0 };
            // Oculta opcionalmente el módulo cuando está conectado a la corriente y no carga (batería llena o límite activo) (#21).
            if st.set.bat_hide_full && bat.plugged && !bat.charging {
                return 0;
            }
            let txt = format!("{}%", bat.pct);
            let cell = bar_icon_cell(st);
            let (w, text_x) = battery_bar_layout(cell, ui.w(PX, &txt));
            if measure {
                return w;
            }
            let r = R::new(x - 2, 0, w + 4, H - 1);
            let hov = ui.hover(r);
            let low = bat.pct <= 15 && !bat.charging && !bat.plugged;
            let col = if low { t.ember } else if bat.charging || bat.plugged { t.ok } else { t.red };
            let body = if low { t.ember } else if hov { t.text_hi } else { t.text_dim };
            let text_col = if low {
                t.ember
            } else if hov {
                t.text
            } else if bat.charging {
                t.ok
            } else {
                t.text_dim
            };
            ui.cv.battery(
                x,
                cy - icon_w / 2,
                cell,
                bat.pct as f32 / 100.0,
                body,
                col,
                t.surface_hi.lerp(t.border, 0.45),
            );
            ui.text_in(PX, R::new(x + text_x, 0, w, H - 1), &txt, text_col);
            ui.zone(r, Act::Popup("profile"), Cur::Pointer);
            w
        }
        "kb" => {
            let s = st.wm.kb_short();
            let s = if s.is_empty() { "??".to_string() } else { s };
            let w = ui.w(PX, &s) + 12;
            if !measure {
                ui.button(R::new(x, cy - 11, w, 22), &s, "", Tone::Plain, false, true, Act::Kb);
            }
            w
        }
        // Temperatura compacta: termómetro de barras y valor, sin etiqueta ni escala.
        "temp" if st.set.temp_style == "compact" => {
            let txt = format!("{}°", st.sys.temp.round());
            let hot = st.sys.temp > 80.0;
            let tw = ui.w(PX, "88°").max(ui.w(PX, &txt));
            let w = 4 + 5 + tw;
            if measure {
                return w;
            }
            let r = R::new(x, 0, w, H - 1);
            let hov = ui.hover(r);
            // Siete celdas de 2 px: píxeles enteros, sin tonos intermedios.
            let cells = ((st.sys.temp / 100.0).clamp(0.0, 1.0) * 7.0).round() as i32;
            ui.cv.fill(R::new(x, cy - 7, 4, 14), t.surface_hi.lerp(t.border, 0.45));
            ui.cv.fill(R::new(x, cy + 7 - cells * 2, 4, cells * 2), if hot { t.ember } else { t.red });
            ui.text_in(PX, R::new(x + 9, 0, tw, H - 1), &txt, if hot { t.ember } else if hov { t.text } else { t.text_dim });
            ui.zone(r, Act::Popup("sys"), Cur::Pointer);
            w
        }
        "cpu" | "ram" | "temp" | "gpu" | "disk" => {
            // La tarjeta puede existir sin que el driver exponga una métrica de carga.
            if m == "gpu" && !gpu_module_visible(&st.sys) {
                return 0;
            }
            let s = &st.sys;
            let (label, v, txt, hot) = match m {
                "cpu" => ("цп", s.cpu, format!("{}%", (s.cpu * 100.0).round()), s.cpu > 0.85),
                "ram" => ("озу", s.mem, format!("{}%", (s.mem * 100.0).round()), s.mem > 0.85),
                // No despierta la GPU discreta del portátil (sys.rs); muestra «suspendida» en vez de cifras.
                "gpu" if s.gpu_sleep => ("гп", 0.0, crate::i18n::tr("сон").to_string(), false),
                "gpu" if !s.gpu_load_available => ("гп", 0.0, "—".to_string(), false),
                "gpu" => ("гп", s.gpu_load, format!("{}%", (s.gpu_load * 100.0).round()), s.gpu_load > 0.95 || s.gpu_temp > 85.0),
                "disk" => ("диск", s.disk, format!("{}%", (s.disk * 100.0).round()), s.disk > 0.9),
                _ => ("t°", (s.temp / 100.0).min(1.0), format!("{}°", s.temp.round()), s.temp > 80.0),
            };
            let lw = ui.w(PX, label);
            // El disco no tiene historial; representa el estilo «gráfico» como una escala.
            let style = if m == "disk" && st.set.cpu_style == "graph" { "gauge" } else { st.set.cpu_style.as_str() };
            let gw = if style == "number" { 0 } else { 48 };
            let w = lw + 6 + gw + if gw > 0 { 6 } else { 0 } + 34;
            if measure {
                return w;
            }
            let r = R::new(x, 0, w, H - 1);
            let hov = ui.hover(r);
            ui.text_in(PX, R::new(x, 0, lw, H - 1), label, if hov { t.text_dim } else { t.text_faint });
            let gx = x + lw + 6;
            let col = if hot { t.ember } else { t.red };
            if style == "graph" && !(m == "gpu" && (!s.gpu_load_available || s.gpu_sleep)) {
                let src = match m {
                    "cpu" => "cpu",
                    "ram" => "ram",
                    "gpu" => "gpu_load",
                    _ => "temp",
                };
                let (ser, full) = st.sys.series(src);
                let pts = ser.tail(24);
                for (i, p) in pts.iter().enumerate() {
                    let hh = ((p / full).clamp(0.0, 1.0) * 14.0).round() as i32;
                    ui.cv.fill(R::new(gx + i as i32 * 2, cy + 7 - hh.max(1), 2, hh.max(1)), if i == pts.len() - 1 { col } else { col.fade(0.8) });
                }
                ui.cv.fill(R::new(gx, cy + 8, 48, 1), t.border);
            } else if style == "gauge" && !(m == "gpu" && (!s.gpu_load_available || s.gpu_sleep)) {
                ui.cv.gauge(R::new(gx, cy - 5, 48, 10), 6, v, col, t.surface_hi.lerp(t.border, 0.45), 2);
            }
            let tx = gx + gw + if gw > 0 { 6 } else { 0 };
            ui.text_in(PX, R::new(tx, 0, 34, H - 1), &txt, if hot { t.ember } else { t.text_dim });
            ui.zone(r, Act::Popup("sys"), Cur::Pointer);
            w
        }
        "vol" => {
            let a = &st.audio;
            let s = if a.muted { "—".to_string() } else { format!("{}", crate::audio::pct(a.volume)) };
            let w = icon_w + 5 + ui.w(PX, "100");
            if !measure {
                let r = R::new(x, 0, w, H - 1);
                let hov = ui.hover(r);
                bar_icon(ui, st, if a.muted { "mute" } else { "speaker" }, x, cy, if a.muted { t.text_faint } else if hov { t.text_hi } else { t.text });
                ui.text_in(PX, R::new(x + icon_w + 5, 0, w - icon_w - 5, H - 1), &s, if a.muted { t.text_faint } else { t.text });
                ui.zone(r, Act::Popup("sound"), Cur::Pointer);
            }
            w
        }
        "media" => {
            let me = &st.media;
            if me.title.is_empty() {
                return 0;
            }
            let w = 200;
            if !measure {
                let r = R::new(x, 0, w, H - 1);
                let hov = ui.hover(r);
                let art = st.art.get(&me.art).cloned().flatten();
                let viz_w = if st.set.media_viz != "off" { icon_w } else { 0 };
                if let Some(photo) = &art {
                    crate::widgets::cover_image(ui, st, photo, R::new(x, cy - icon_w / 2, icon_w, icon_w));
                    if viz_w > 0 {
                        crate::widgets::viz(ui, st, R::new(x + icon_w + 2, cy - 6, viz_w, 12), &st.set.media_viz, t.red);
                    }
                } else if viz_w > 0 {
                    crate::widgets::viz(ui, st, R::new(x, cy - 7, icon_w, 14), &st.set.media_viz, t.red);
                } else {
                    bar_icon(ui, st, "music", x, cy, if me.playing() { t.red } else { t.text_faint });
                }
                let lyric = st.lyrics.now(me.now_pos()).and_then(|i| st.lyrics.lines.get(i)).map(|line| line.text.clone());
                let label = lyric.unwrap_or_else(|| if me.artist.is_empty() { me.title.clone() } else { format!("{} — {}", me.artist, me.title) });
                let text_x = x + icon_w + 6 + if art.is_some() { viz_w + 2 } else { 0 };
                ui.text_in(PX, R::new(text_x, 0, w - text_x + x, H - 1), &label, if hov { t.text_hi } else { t.text_dim });
                if me.length > 0.0 {
                    let progress = (me.now_pos() / me.length).clamp(0.0, 1.0) as f32;
                    ui.cv.fill(R::new(x, H - 2, w, 1), t.border);
                    ui.cv.fill(R::new(x, H - 2, (w as f32 * progress) as i32, 1), t.ember);
                }
                ui.zone(r, Act::Popup("media"), Cur::Pointer);
            }
            w
        }
        "clock" => {
            let tm = local_now();
            let time = clock_time(tm.hour, tm.min, st.set.clock_seconds.then_some(tm.sec));
            let date = format!("{} {:02}.{:02}", crate::i18n::tr(RU_DAY[tm.wday as usize]), tm.day, tm.mon);
            let tw = ui.w(PX, &time);
            let dw = if st.set.clock_date { ui.w(PX, &date) + 6 } else { 0 };
            let w = tw + dw;
            if !measure {
                let r = R::new(x - 4, 0, w + 8, H - 1);
                let hov = ui.hover(r) || st.popup_is("cal");
                if hov {
                    ui.cv.fill(R::new(x - 4, H - 3, w + 8, 2), t.red);
                }
                ui.text_in(PX, R::new(x, 0, tw, H - 1), &time, if hov { t.text_hi } else { t.text });
                if st.set.clock_date {
                    ui.text_in(PX, R::new(x + tw + 6, 0, dw, H - 1), &date, t.text_dim);
                }
                ui.zone(r, Act::Popup("cal"), Cur::Pointer);
            }
            w
        }
        "night" => {
            if !measure {
                let r = R::new(x - 2, 0, icon_w + 4, H - 1);
                let hov = ui.hover(r);
                let c = if hov { t.text_hi } else if st.night.on { t.warn } else { t.text_faint };
                bar_icon(ui, st, "moon", x, cy, c);
                ui.zone(r, Act::NightToggle, Cur::Pointer);
            }
            icon_w
        }
        "weather" => {
            // Clima (weather.rs): icono y temperatura; muestra «?» si no hay ciudad o aún no hay respuesta.
            let wt = crate::weather::ready(st);
            let txt = wt.map(|w| crate::weather::deg(w.temp)).unwrap_or_else(|| "?".into());
            let w = icon_w + 2 + ui.w(PX, &txt);
            if !measure {
                let r = R::new(x - 2, 0, w + 4, H - 1);
                let hov = ui.hover(r);
                let c = if hov { t.text_hi } else if wt.is_some() { t.text } else { t.text_faint };
                bar_icon(ui, st, wt.map(|w| crate::weather::icon(w.code, w.day)).unwrap_or("cloud"), x, cy, c);
                ui.cv.text_in(ui.f, PX, R::new(x + icon_w + 2, 0, w - icon_w - 2, H - 1), &txt, c);
                ui.zone(r, Act::Popup("weather"), Cur::Pointer);
            }
            w
        }
        m if m.starts_with("x:") => {
            // Módulo de script: icono de 7×7 y texto con el color de su rol.
            let Some(p) = st.plugins.shown.get(m) else { return 0 };
            if p.text.is_empty() && p.icon.is_empty() {
                return 0;
            }
            let icon = !p.icon.is_empty() && crate::gfx::icon7(&p.icon).is_some();
            // En la barra muestra solo la primera línea, hasta 48 caracteres; el texto multilínea se reserva para widgets.
            let text: String = p.text.lines().next().unwrap_or("").chars().take(48).collect();
            let tw = ui.f.width(PX, &text);
            let w = if icon { icon_w + 2 } else { 0 } + tw;
            if !measure {
                let r = R::new(x - 2, 0, w + 4, H - 1);
                let hov = !p.click.is_empty() && ui.hover(r);
                let c = if hov { t.text_hi } else { crate::plugins::color(&t, &p.color) };
                if icon {
                    bar_icon(ui, st, &p.icon, x, cy, c);
                }
                ui.cv.text_in(ui.f, PX, R::new(x + if icon { icon_w + 2 } else { 0 }, 0, tw + 2, H - 1), &text, c);
                if !p.click.is_empty() {
                    ui.zone(r, Act::Plug(p.click.clone()), Cur::Pointer);
                }
            }
            w
        }
        "notif" => {
            let n = st.notifs.history.len();
            let w = icon_w + if n > 0 { 4 + ui.w(PX, &n.to_string()) } else { 0 };
            if !measure {
                let r = R::new(x - 2, 0, w + 4, H - 1);
                let hov = ui.hover(r);
                let c = if st.set.dnd { t.text_faint } else if hov { t.text_hi } else if n > 0 { t.red } else { t.text_dim };
                bar_icon(ui, st, if st.set.dnd { "bellx" } else { "bell" }, x, cy, c);
                if n > 0 {
                    ui.text_in(PX, R::new(x + icon_w + 4, 0, w, H - 1), &n.to_string(), t.text);
                }
                ui.zone(r, Act::Popup("cal"), Cur::Pointer);
            }
            w
        }
        // Brillo (#38): retroiluminación o monitor de esta pantalla mediante DDC/CI; oculta el módulo si no hay nada que controlar.
        "bright" => {
            let Some(v) = crate::ddc::level(st, out) else { return 0 };
            let w = icon_w + 5 + ui.w(PX, "100");
            if !measure {
                let r = R::new(x, 0, w, H - 1);
                let hov = ui.hover(r) || st.popup_is("bright");
                bar_icon(ui, st, "sun", x, cy, if hov { t.text_hi } else { t.text });
                ui.text_in(PX, R::new(x + icon_w + 5, 0, w - icon_w - 5, H - 1), &format!("{}", (v * 100.0).round()), t.text);
                ui.zone(r, Act::Popup("bright"), Cur::Pointer);
            }
            w
        }
        // Centro de control (#39): un solo botón.
        "control" => {
            if !measure {
                ui.button(R::new(x, cy - 11, 26, 22), "", "sliders", Tone::Ghost, st.popup_is("control") || st.popup.as_ref().is_some_and(|p| p.back.is_some()), true, Act::Popup("control"));
            }
            26
        }
        "settings" => {
            if !measure {
                ui.button(R::new(x, cy - 11, 26, 22), "", "gear", Tone::Ghost, st.modal == Some(crate::app::Modal::Settings), true, Act::Settings);
            }
            26
        }
        "power" => {
            if !measure {
                ui.button(R::new(x, cy - 11, 26, 22), "", "power", Tone::Danger, st.modal == Some(crate::app::Modal::Power), true, Act::Power);
            }
            26
        }
        _ => 0,
    }
}

// ── Barra lateral ────────────────────────────────────────────────────────────
// Columna de grosor barHeight: grupo izquierdo arriba, derecho abajo y centro alineado en medio.
// Omite unidades cuando no caben; muestra horas encima de minutos.

fn side_content_width(st: &State) -> i32 {
    (st.set.num("bar_height") - 1).max(1)
}

/// Coordenada x del contenido: la línea está a la derecha en la barra izquierda y a la izquierda en la derecha.
fn vx(st: &State) -> i32 {
    (st.set.bar_pos == "right") as i32
}

/// Dibuja una barra lateral de altura `h`: fondo y tres grupos de módulos de arriba abajo.
fn draw_v(ui: &mut Ui, st: &State, out: &str, h: i32) {
    let t = ui.t;
    let set = &st.set;
    #[allow(non_snake_case)]
    let H = set.num("bar_height");
    ui.zone(R::new(0, 0, H, h), Act::BarBg, Cur::Default);
    let h = if strip(set) {
        if set.blur_on() {
            ui.cv.blur_rect(R::new(0, 0, H, h), 0);
        }
        let panel = bar_panel(t, set);
        ui.cv.fill(R::new(0, 0, H, h), panel);
        if set.bar_border {
            ui.cv.fill(R::new(if set.bar_pos == "right" { 0 } else { H - 1 }, 0, 1, h), t.red);
        }
        h
    } else {
        let panel = bar_panel(t, set);
        let edge = if set.bar_border { t.red } else { panel };
        ui.cv.pxbox(R::new(0, 0, H, h), &BoxStyle::new(panel, edge));
        h
    };
    let mid = set.num("bar_mid");
    let (pad_t, pad_b) = (set.num("bar_pad_l"), set.num("bar_pad_r"));
    // Comprime el módulo de ventanas igual que en la barra superior: mide primero los demás grupos y asigna el espacio restante a las ventanas.
    let has = |l: &[String]| l.iter().any(|m| m == "tasks");
    let at = if has(&set.bar_left) { 0 } else if has(&set.bar_center) { 1 } else if has(&set.bar_right) { 2 } else { 3 };
    let th = |g: usize, full: i32| if g == at { full } else { 0 };
    let nat = vtasks_h(st, out, i32::MAX);
    let mut need = |full: i32| {
        let a = col(ui, st, out, &mut set.bar_left.iter(), 0, 1, false, th(0, full));
        let b = col(ui, st, out, &mut set.bar_center.iter(), 0, 1, false, th(1, full));
        let c = col(ui, st, out, &mut set.bar_right.iter(), 0, 1, false, th(2, full));
        a + b + c + mid * ((a > 0 && (b > 0 || c > 0)) as i32 + (b > 0 && c > 0) as i32)
    };
    let over = if at < 3 && nat > 0 { need(nat) - (h - pad_t - pad_b) } else { 0 };
    let th_now = if over > 0 { vtasks_h(st, out, nat - over) } else { nat };
    let top_end = col(ui, st, out, &mut set.bar_left.iter(), pad_t, 1, true, th(0, th_now));
    let bot_start = col(ui, st, out, &mut set.bar_right.iter().rev(), h - pad_b, -1, true, th(2, th_now));
    let y0 = if top_end > pad_t { top_end + mid } else { top_end };
    let y1 = if bot_start < h - pad_b { bot_start - mid } else { bot_start };
    let cth = th(1, th_now);
    let gh = col(ui, st, out, &mut set.bar_center.iter(), 0, 1, false, cth);
    let cy = if set.bar_center_align == "after-left" { y0 } else { (h / 2 - gh / 2).clamp(y0, (y1 - gh).max(y0)) };
    ui.cv.push_clip(R::new(0, y0, H, (y1 - y0).max(0)));
    col(ui, st, out, &mut set.bar_center.iter(), cy, 1, true, cth);
    ui.cv.pop_clip();
}

/// Dibuja o mide una columna de módulos desde y0 hacia abajo (`dir = 1`) o hacia arriba (`-1`); equivalente vertical de `row`.
#[allow(clippy::too_many_arguments)]
fn col(ui: &mut Ui, st: &State, out: &str, list: &mut dyn Iterator<Item = &String>, y0: i32, dir: i32, draw: bool, th: i32) -> i32 {
    let (gap, sw) = (st.set.num("bar_gap"), st.set.num("bar_sep_w"));
    #[allow(non_snake_case)]
    let W = side_content_width(st);
    let mut y = y0;
    let (mut pending, mut any) = (false, false);
    for m in list {
        if m == "sep" {
            pending = any;
            continue;
        }
        let mh = if m == "tasks" { th } else { vmodule(ui, st, out, m, 0, true) };
        if mh == 0 {
            continue;
        }
        if any {
            y += dir * gap;
        }
        if pending {
            if draw {
                vsep(ui, st, if dir > 0 { y } else { y - sw }, sw);
            }
            y += dir * (sw + gap);
            pending = false;
        }
        if draw {
            let my = if dir > 0 { y } else { y - mh };
            if m == "tasks" {
                vtasks(ui, st, out, R::new(vx(st), my, W, mh));
            } else {
                vmodule(ui, st, out, m, my, false);
            }
        }
        y += dir * mh;
        any = true;
    }
    y
}

/// Separador de la barra lateral: puntos, línea o celdas, dispuestos transversalmente.
fn vsep(ui: &mut Ui, st: &State, y: i32, h: i32) {
    let t = ui.t;
    #[allow(non_snake_case)]
    let W = side_content_width(st);
    let c = match st.set.bar_sep_color.as_str() {
        "accent" => t.red,
        "dim" => t.text_faint,
        _ => t.border,
    };
    let (x, cy) = (vx(st), y + h / 2 - 1);
    match st.set.bar_sep.as_str() {
        "line" => ui.cv.fill(R::new(x + 7, cy, W - 14, 1), c),
        "blocks" => {
            for i in 0..3 {
                ui.cv.fill(R::new(x + W / 2 - 7 + i * 5, cy, 3, 3), c);
            }
        }
        "gap" => {}
        _ => {
            for i in 0..4 {
                ui.cv.fill(R::new(x + W / 2 - 8 + i * 4, cy, 2, 2), c);
            }
        }
    }
}

/// Dibuja un icono de 7×7 con celdas de 2 px, centrado en la columna a la altura `y`.
fn vicon(ui: &mut Ui, st: &State, name: &str, y: i32, c: crate::gfx::C) {
    #[allow(non_snake_case)]
    let W = side_content_width(st);
    let size = bar_icon_size(st);
    ui.cv.icon(name, vx(st) + (W - size) / 2, y, bar_icon_cell(st), c);
}

/// Dibuja una línea de texto de 14 px centrada en la columna a la altura `y`.
fn vtext(ui: &mut Ui, st: &State, y: i32, s: &str, c: crate::gfx::C) {
    #[allow(non_snake_case)]
    let W = side_content_width(st);
    #[allow(non_snake_case)]
    let PX = bar_font(st);
    ui.text_center(PX, R::new(vx(st), y, W, bar_font_px(st)), s, c);
}

/// Dibuja un icono y una etiqueta breve debajo (volumen, clima, batería, etc.); altura 30 o 14 sin etiqueta.
#[allow(clippy::too_many_arguments)]
fn vstack(ui: &mut Ui, st: &State, y: i32, icon: &str, ic: crate::gfx::C, label: &str, lc: crate::gfx::C, act: Act, measure: bool) -> i32 {
    let icon_h = bar_icon_size(st);
    let text_h = bar_font_px(st);
    let h = if label.is_empty() { icon_h } else { icon_h + 2 + text_h };
    #[allow(non_snake_case)]
    let W = side_content_width(st);
    if !measure {
        vicon(ui, st, icon, y, ic);
        if !label.is_empty() {
            vtext(ui, st, y + icon_h + 2, label, lc);
        }
        ui.zone(R::new(vx(st), y - 2, W, h + 4), act, Cur::Pointer);
    }
    h
}

/// Formatea la velocidad en un máximo de tres caracteres para la columna estrecha: 9K, 596K → .6M, 12M, 1.5G → 2G.
pub fn rate3(b: f64) -> String {
    let k = b / 1024.0;
    let m = k / 1024.0;
    let g = m / 1024.0;
    if k < 99.5 {
        format!("{}K", k.round() as i64)
    } else if m < 0.95 {
        format!(".{}M", ((m * 10.0).round() as i64).max(1))
    } else if m < 99.5 {
        format!("{}M", m.round() as i64)
    } else if g < 0.95 {
        format!(".{}G", ((g * 10.0).round() as i64).max(1))
    } else {
        format!("{}G", g.round() as i64)
    }
}

/// Dibuja o mide un módulo de la barra lateral desde el borde superior `y` y devuelve su altura.
fn vmodule(ui: &mut Ui, st: &State, out: &str, m: &str, y: i32, measure: bool) -> i32 {
    let t = ui.t;
    #[allow(non_snake_case)]
    let PX = bar_font(st);
    let icon_w = bar_icon_size(st);
    #[allow(non_snake_case)]
    let W = side_content_width(st);
    let (x0, cx) = (vx(st), vx(st) + W / 2);
    // La marca de hover aparece del lado del escritorio, como el subrayado del reloj en la barra superior.
    let mark = |ui: &mut Ui, r: R| {
        if ui.hover(r) {
            let lx = if st.set.bar_pos == "right" { x0 } else { x0 + W - 2 };
            ui.cv.fill(R::new(lx, r.y, 2, r.h), t.red);
        }
    };
    match m {
        "launcher" => {
            let h = (icon_w + 8).max(22);
            if !measure {
                let r = R::new(x0, y, W, h);
                let hov = ui.hover(r) || st.modal == Some(crate::app::Modal::Launcher);
                match st.set.menu_icon.as_str() {
                    "distro" => bar_icon(ui, st, "arch", cx - icon_w / 2, y + h / 2, if hov { t.red } else { t.text }),
                    "aspire" => bar_icon(ui, st, "aspire", cx - icon_w / 2, y + h / 2, if hov { t.red } else { t.text }),
                    _ => {
                        let cell = bar_icon_cell(st);
                        let dot = 3 * cell;
                        let gap = cell;
                        let span = dot * 2 + gap;
                        let sx = cx - span / 2;
                        let sy = y + (h - span) / 2;
                        for i in 0..4 {
                            let c = if i == 0 || hov { t.red } else { t.dim };
                            ui.cv.fill(R::new(sx + (i % 2) * (dot + gap), sy + (i / 2) * (dot + gap), dot, dot), c);
                        }
                    }
                }
                ui.zone(r, Act::Launcher, Cur::Pointer);
            }
            h
        }
        "workspaces" => crate::workspaces::draw_v(ui, st, out, cx, y, measure),
        "layout" => {
            let Some(symbol) = st.wm.active_layout(out) else { return 0 };
            let symbol: String = symbol.chars().take(4).collect();
            let h = icon_w + 2 + bar_font_px(st);
            if !measure {
                let r = R::new(x0, y, W, h);
                let hov = ui.hover(r);
                vicon(ui, st, "grid", y, if hov { t.text_hi } else { t.text_dim });
                vtext(ui, st, y + icon_w + 2, &symbol, if hov { t.text_hi } else { t.text });
                ui.zone(r, Act::Block, Cur::Default);
            }
            h
        }
        "tray" if st.set.tray_mode == "arrow" => {
            if crate::popups::tray_items(st).next().is_none() {
                return 0;
            }
            if !measure {
                let size = (icon_w + 8).max(22);
                let r = R::new(cx - size / 2, y, size, size);
                let open = st.popup_is("tray");
                let hov = ui.hover(r);
                if hov || open {
                    ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, if open { t.red } else { t.border }));
                }
                // La flecha apunta hacia donde aparecerá el popup.
                let away = if st.set.bar_pos == "right" { "left" } else { "right" };
                let back = if away == "left" { "right" } else { "left" };
                bar_icon(ui, st, if open { back } else { away }, cx - icon_w / 2, y + size / 2, if hov || open { t.text_hi } else { t.text_dim });
                if crate::popups::tray_items(st).any(|i| i.status == "NeedsAttention") {
                    ui.cv.fill(R::new(cx + 6, y + 2, 4, 4), t.ember);
                }
                ui.zone(r, Act::Popup("tray"), Cur::Pointer);
            }
            (icon_w + 8).max(22)
        }
        "tray" => {
            let h = crate::popups::tray_items(st).count() as i32 * 24 - 2;
            if measure || h <= 0 {
                return h.max(0);
            }
            for (i, it) in crate::popups::tray_items(st).enumerate() {
                let r = R::new(cx - 11, y + i as i32 * 24, 22, 22);
                if ui.hover(r) {
                    ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, t.red));
                }
                tray_icon(ui, it, r.x + 3, r.y + 3, st.set.tray_pixel);
                ui.zone(r, Act::Tray(it.service.clone()), Cur::Pointer);
            }
            h
        }
        "net" => {
            let off = !st.sys.online;
            let hov = !measure && ui.hover(R::new(x0, y - 2, W, 18));
            let c = if off { t.ember } else if hov { t.text_hi } else { t.text };
            let wifi = st.sys.wifi || (off && st.net.loaded && st.net.wifi_present && st.net.wifi_on);
            vstack(ui, st, y, if wifi { "wifi" } else { "lan" }, c, "", c, Act::Popup("net"), measure)
        }
        "netspeed" => {
            let row_h = bar_font_px(st);
            let h = row_h * 2 + 2;
            if !measure {
                let r = R::new(x0, y, W, h);
                let hov = ui.hover(r);
                vtext(ui, st, y, &rate3(st.sys.rx), if hov { t.text_hi } else { t.text });
                vtext(ui, st, y + row_h + 2, &rate3(st.sys.tx), if hov { t.text } else { t.text_dim });
                ui.zone(r, Act::Popup("net"), Cur::Pointer);
            }
            h
        }
        "privacy" => crate::privacy::vbar(ui, st, x0, W, y, measure),
        "bt" => {
            if !st.bt.present {
                return 0;
            }
            let n = st.bt.devices.iter().filter(|d| d.connected).count();
            let hov = !measure && ui.hover(R::new(x0, y - 2, W, 34));
            let c = if !st.bt.powered { t.text_faint } else if hov { t.text_hi } else if n > 0 { t.red } else { t.text_dim };
            vstack(ui, st, y, "bt", c, &if n > 0 { n.to_string() } else { String::new() }, t.text, Act::Popup("bt"), measure)
        }
        "profile" => {
            let hov = !measure && ui.hover(R::new(x0, y - 2, W, 18));
            let c = if hov { t.text_hi } else if !st.prof.present { t.text_faint } else if st.prof.active == "performance" { t.red } else if st.prof.active == "power-saver" { t.ok } else { t.text_dim };
            vstack(ui, st, y, st.prof.icon(), c, "", c, Act::Popup("profile"), measure)
        }
        "bat" => {
            let Some(bat) = st.sys.bat else { return 0 };
            if st.set.bat_hide_full && bat.plugged && !bat.charging {
                return 0;
            }
            let h = icon_w + 4 + bar_font_px(st);
            if measure {
                return h;
            }
            let r = R::new(x0, y - 2, W, h + 4);
            let hov = ui.hover(r);
            let low = bat.pct <= 15 && !bat.charging && !bat.plugged;
            let col = if low { t.ember } else if bat.charging || bat.plugged { t.ok } else { t.red };
            let body = if low { t.ember } else if hov { t.text_hi } else { t.text_dim };
            let text_col = if low {
                t.ember
            } else if hov {
                t.text
            } else if bat.charging {
                t.ok
            } else {
                t.text_dim
            };
            ui.cv.battery(
                cx - icon_w / 2,
                y,
                bar_icon_cell(st),
                bat.pct as f32 / 100.0,
                body,
                col,
                t.surface_hi.lerp(t.border, 0.45),
            );
            vtext(ui, st, y + icon_w + 4, &bat.pct.to_string(), text_col);
            ui.zone(r, Act::Popup("profile"), Cur::Pointer);
            h
        }
        "kb" => {
            if !measure {
                let s = st.wm.kb_short();
                let s = if s.is_empty() { "??".to_string() } else { s };
                let bh = (bar_font_px(st) + 6).max(22);
                let bw = (ui.w(PX, &s) + 8).min(W - 2);
                ui.button(R::new(cx - bw / 2, y, bw, bh), &s, "", Tone::Plain, false, true, Act::Kb);
            }
            (bar_font_px(st) + 6).max(22)
        }
        "cpu" | "ram" | "temp" | "gpu" | "disk" => {
            if m == "gpu" && !gpu_module_visible(&st.sys) {
                return 0;
            }
            let s = &st.sys;
            // Representa la etiqueta como icono; una palabra en cualquier idioma no cabe en una columna de 31 px.
            let (icon, v, txt, hot) = match m {
                "cpu" => ("cpu", s.cpu, format!("{}", (s.cpu * 100.0).round()), s.cpu > 0.85),
                "ram" => ("ram", s.mem, format!("{}", (s.mem * 100.0).round()), s.mem > 0.85),
                "gpu" if s.gpu_sleep => ("screen", 0.0, "z".to_string(), false),
                "gpu" if !s.gpu_load_available => ("screen", 0.0, "—".to_string(), false),
                "gpu" => ("screen", s.gpu_load, format!("{}", (s.gpu_load * 100.0).round()), s.gpu_load > 0.95 || s.gpu_temp > 85.0),
                "disk" => ("save", s.disk, format!("{}", (s.disk * 100.0).round()), s.disk > 0.9),
                _ => ("temp", (s.temp / 100.0).min(1.0), format!("{}°", s.temp.round()), s.temp > 80.0),
            };
            // En modo compacto (temp_style), usa un termómetro en vez de etiqueta y escala.
            let compact = m == "temp" && st.set.temp_style == "compact";
            let style = if compact { "number" } else if m == "disk" && st.set.cpu_style == "graph" { "gauge" } else { st.set.cpu_style.as_str() };
            let gh = if style == "number" { 0 } else { bar_font_px(st) * 3 / 4 };
            let h = if compact { icon_w + 2 + bar_font_px(st) } else { icon_w + 2 + gh + bar_font_px(st) };
            if measure {
                return h;
            }
            let r = R::new(x0, y, W, h);
            let hov = ui.hover(r);
            let col = if hot { t.ember } else { t.red };
            let mut ty = y;
            if compact {
                let cells = ((st.sys.temp / 100.0).clamp(0.0, 1.0) * 7.0).round() as i32;
                let cell = bar_icon_cell(st);
                ui.cv.fill(R::new(cx - cell, y, cell * 2, icon_w), t.surface_hi.lerp(t.border, 0.45));
                ui.cv.fill(R::new(cx - cell, y + icon_w - cells * cell, cell * 2, cells * cell), col);
                ty += icon_w + 2;
            } else {
                vicon(ui, st, icon, y, if hov { t.text_dim } else { t.text_faint });
                ty += icon_w + 2;
                let gx = cx - 12;
                if style == "graph" && !(m == "gpu" && (!s.gpu_load_available || s.gpu_sleep)) {
                    let src = match m {
                        "cpu" => "cpu",
                        "ram" => "ram",
                        "gpu" => "gpu_load",
                        _ => "temp",
                    };
                    let (ser, full) = st.sys.series(src);
                    let pts = ser.tail(12);
                    for (i, p) in pts.iter().enumerate() {
                        let hh = ((p / full).clamp(0.0, 1.0) * (gh - 1) as f32).round() as i32;
                        ui.cv.fill(R::new(gx + i as i32 * 2, ty + gh - hh.max(1), 2, hh.max(1)), if i == pts.len() - 1 { col } else { col.fade(0.8) });
                    }
                } else if style == "gauge" && !(m == "gpu" && (!s.gpu_load_available || s.gpu_sleep)) {
                    let cell = bar_icon_cell(st);
                    ui.cv.gauge(R::new(gx, ty + cell, W - 8, cell * 3), cell * 2, v, col, t.surface_hi.lerp(t.border, 0.45), cell);
                }
                ty += gh;
            }
            vtext(ui, st, ty, &txt, if hot { t.ember } else if hov { t.text } else { t.text_dim });
            ui.zone(r, Act::Popup("sys"), Cur::Pointer);
            h
        }
        "vol" => {
            let a = &st.audio;
            let s = if a.muted { "—".to_string() } else { format!("{}", crate::audio::pct(a.volume)) };
            let hov = !measure && ui.hover(R::new(x0, y - 2, W, 34));
            let ic = if a.muted { t.text_faint } else if hov { t.text_hi } else { t.text };
            vstack(ui, st, y, if a.muted { "mute" } else { "speaker" }, ic, &s, if a.muted { t.text_faint } else { t.text }, Act::Popup("sound"), measure)
        }
        "media" => {
            let me = &st.media;
            if me.title.is_empty() {
                return 0;
            }
            if !measure {
                let r = R::new(x0, y - 2, W, 18);
                mark(ui, r);
                if let Some(photo) = st.art.get(&me.art).cloned().flatten() {
                    crate::widgets::cover_image(ui, st, &photo, R::new(cx - 7, y, 14, 14));
                } else if st.set.media_viz != "off" {
                    crate::widgets::viz(ui, st, R::new(cx - 7, y, 14, 14), &st.set.media_viz, t.red);
                } else {
                    vicon(ui, st, "music", y, if me.playing() { t.red } else { t.text_faint });
                }
                ui.zone(r, Act::Popup("media"), Cur::Pointer);
            }
            14
        }
        "clock" => {
            let tm = local_now();
            let parts = clock_parts(tm.hour, tm.min, st.set.clock_seconds.then_some(tm.sec));
            let lines = parts.len() as i32;
            let date = st.set.clock_date;
            let h = lines * 14 + (lines - 1) * 2 + if date { 6 + 14 } else { 0 };
            if !measure {
                let r = R::new(x0, y - 2, W, h + 4);
                let hov = ui.hover(r) || st.popup_is("cal");
                if hov {
                    let lx = if st.set.bar_pos == "right" { x0 } else { x0 + W - 2 };
                    ui.cv.fill(R::new(lx, r.y, 2, r.h), t.red);
                }
                for (i, p) in parts.iter().enumerate() {
                    vtext(ui, st, y + i as i32 * 16, p, if hov { t.text_hi } else { t.text });
                }
                if date {
                    // Muestra el día del mes debajo de la hora, separado por una línea.
                    let dy = y + lines * 16;
                    ui.cv.fill(R::new(cx - 5, dy + 1, 10, 1), t.border);
                    vtext(ui, st, dy + 6, &format!("{:02}", tm.day), t.text_dim);
                }
                ui.zone(r, Act::Popup("cal"), Cur::Pointer);
            }
            h
        }
        "night" => {
            let hov = !measure && ui.hover(R::new(x0, y - 2, W, 18));
            let c = if hov { t.text_hi } else if st.night.on { t.warn } else { t.text_faint };
            vstack(ui, st, y, "moon", c, "", c, Act::NightToggle, measure)
        }
        "weather" => {
            let wt = crate::weather::ready(st);
            let txt = wt.map(|w| crate::weather::deg(w.temp)).unwrap_or_else(|| "?".into());
            let hov = !measure && ui.hover(R::new(x0, y - 2, W, 34));
            let c = if hov { t.text_hi } else if wt.is_some() { t.text } else { t.text_faint };
            vstack(ui, st, y, wt.map(|w| crate::weather::icon(w.code, w.day)).unwrap_or("cloud"), c, &txt, c, Act::Popup("weather"), measure)
        }
        m if m.starts_with("x:") => {
            let Some(p) = st.plugins.shown.get(m) else { return 0 };
            if p.text.is_empty() && p.icon.is_empty() {
                return 0;
            }
            let icon = !p.icon.is_empty() && crate::gfx::icon7(&p.icon).is_some();
            // La columna es estrecha: muestra tantos caracteres de la primera línea como quepan.
            let mut text = String::new();
            for ch in p.text.lines().next().unwrap_or("").chars().take(8) {
                text.push(ch);
                if ui.f.width(PX, &text) > W - 2 {
                    text.pop();
                    break;
                }
            }
            let h = if icon { icon_w } else { 0 } + if text.is_empty() { 0 } else if icon { 2 } else { 0 } + if text.is_empty() { 0 } else { bar_font_px(st) };
            if h == 0 || measure {
                return h;
            }
            let r = R::new(x0, y - 2, W, h + 4);
            let hov = !p.click.is_empty() && ui.hover(r);
            let c = if hov { t.text_hi } else { crate::plugins::color(&t, &p.color) };
            if icon {
                vicon(ui, st, &p.icon, y, c);
            }
            if !text.is_empty() {
                ui.cv.text_center(ui.f, PX, R::new(x0, y + if icon { icon_w + 2 } else { 0 }, W, bar_font_px(st)), &text, c);
            }
            if !p.click.is_empty() {
                ui.zone(r, Act::Plug(p.click.clone()), Cur::Pointer);
            }
            h
        }
        "notif" => {
            let n = st.notifs.history.len();
            let hov = !measure && ui.hover(R::new(x0, y - 2, W, 34));
            let c = if st.set.dnd { t.text_faint } else if hov { t.text_hi } else if n > 0 { t.red } else { t.text_dim };
            vstack(ui, st, y, if st.set.dnd { "bellx" } else { "bell" }, c, &if n > 0 { n.min(99).to_string() } else { String::new() }, t.text, Act::Popup("cal"), measure)
        }
        "bright" => {
            let Some(v) = crate::ddc::level(st, out) else { return 0 };
            let hov = !measure && (ui.hover(R::new(x0, y - 2, W, 34)) || st.popup_is("bright"));
            let c = if hov { t.text_hi } else { t.text };
            vstack(ui, st, y, "sun", c, &format!("{}", (v * 100.0).round()), t.text, Act::Popup("bright"), measure)
        }
        "control" => {
            let size = (icon_w + 8).max(22);
            if !measure {
                ui.button(R::new(cx - size / 2, y, size, size), "", "sliders", Tone::Ghost, st.popup_is("control") || st.popup.as_ref().is_some_and(|p| p.back.is_some()), true, Act::Popup("control"));
            }
            size
        }
        "settings" => {
            let size = (icon_w + 8).max(22);
            if !measure {
                ui.button(R::new(cx - size / 2, y, size, size), "", "gear", Tone::Ghost, st.modal == Some(crate::app::Modal::Settings), true, Act::Settings);
            }
            size
        }
        "power" => {
            let size = (icon_w + 8).max(22);
            if !measure {
                ui.button(R::new(cx - size / 2, y, size, size), "", "power", Tone::Danger, st.modal == Some(crate::app::Modal::Power), true, Act::Power);
            }
            size
        }
        _ => 0,
    }
}

/// Ventanas del espacio de trabajo en la barra lateral, como cuadrados con iconos; la altura no supera `max` (0 si no hay ventanas o espacio).
fn vtask_size(st: &State) -> i32 {
    (bar_icon_size(st) + 12).clamp(18, 38)
}

fn vtasks_h(st: &State, out: &str, max: i32) -> i32 {
    let n = task_list(st, out).len() as i32;
    let tg = st.set.num("bar_task_gap");
    let task = vtask_size(st);
    let fit = (max.saturating_add(tg) / (task + tg)).clamp(0, n);
    if fit == 0 {
        return 0;
    }
    fit * task + (fit - 1) * tg
}

fn vtasks(ui: &mut Ui, st: &State, out: &str, area: R) {
    let t = ui.t;
    let tg = st.set.num("bar_task_gap");
    let task = vtask_size(st);
    let list = task_list(st, out);
    let fit = ((area.h + tg) / (task + tg)).max(0) as usize;
    let mut y = area.y;
    let (active_fill, _) = focused_task_colors(&t);
    for w in list.into_iter().take(fit) {
        let r = R::new(area.x + (area.w - task) / 2, y, task, task);
        let hidden = st.wm.is_min(&w);
        let hov = ui.hover(r);
        let fill = if w.focused { active_fill } else if hov { t.surface_hi } else if hidden { CLEAR } else { t.surface };
        let outline = if w.focused || hov { t.red } else if hidden { t.border.fade(0.6) } else { t.border };
        ui.cv.pxbox(r, &BoxStyle::new(fill, outline).bevel(!hidden).shadow(if w.focused { 2 } else { 0 }));
        if w.focused {
            ui.cv.fill(R::new(r.x + 4, r.bottom() - 3, r.w - 8, 1), t.bg.fade(0.35));
        }
        if w.urgent && !w.focused {
            ui.cv.outline(r, t.ember, 1);
        }
        let icon = icons::icon_for(&st.apps, &w.app_id);
        let icon_size = bar_icon_size(st).min(task - 6);
        ui.app_icon(&icon, r.x + (task - icon_size) / 2, r.y + (task - icon_size) / 2, icon_size, if hidden { 0.45 } else { 1.0 });
        ui.zone(r, Act::Task(w.id), Cur::Pointer);
        y += task + tg;
    }
}

/// Ventanas del espacio de trabajo activo del monitor, incluidas las minimizadas.
fn task_list(st: &State, out: &str) -> Vec<crate::wm::Win> {
    let Some(ws) = st.wm.active_ws(out) else { return Vec::new() };
    let mut list = st.wm.windows_on(ws.id);
    list.extend(st.wm.minimized());
    list
}

/// Ancho de las ventanas limitado por `max`: los botones usan `taskWidth` y se estrechan hasta
/// `MIN_TASK`; si no caben todos, se muestran solo los que entran. Cero indica que no hay ventanas
/// o que no cabe ni un botón.
const MIN_TASK: i32 = 24;
fn tasks_width(st: &State, out: &str, max: i32) -> i32 {
    let n = task_list(st, out).len() as i32;
    if n == 0 {
        return 0;
    }
    let tg = st.set.num("bar_task_gap");
    let iw = st.set.num("task_width").min((max.saturating_add(tg)) / n - tg).max(MIN_TASK);
    let fit = (max.saturating_add(tg) / (iw + tg)).clamp(0, n);
    if fit == 0 {
        return 0;
    }
    fit * iw + (fit - 1) * tg
}

/// Ventanas del espacio: la activa usa el color de acento vivo (`t.red`, igual que el área de
/// trabajo activa) con texto oscuro (`t.bg`) para asegurar buen contraste; las inactivas usan
/// el texto claro del tema y las minimizadas se atenúan con un icono.
fn focused_task_colors(t: &aspire_px::theme::Theme) -> (crate::gfx::C, crate::gfx::C) {
    (t.red, t.bg)
}

fn tasks(ui: &mut Ui, st: &State, out: &str, area: R) {
    let t = ui.t;
    let task_h = (st.set.num("bar_height") - 8).clamp(16, 40);
    let icon_size = bar_icon_size(st).min(task_h - 4);
    let list = task_list(st, out);
    if list.is_empty() || area.w <= 0 {
        return;
    }
    let n = list.len() as i32;
    let tg = st.set.num("bar_task_gap");
    let iw = st.set.num("task_width").min((area.w + tg) / n - tg).max(MIN_TASK);
    let (active_fill, active_text) = focused_task_colors(&t);
    ui.cv.push_clip(area);
    let mut x = area.x;
    for w in list {
        let r = R::new(x, area.cy() - task_h / 2, iw, task_h);
        let hidden = st.wm.is_min(&w);
        let hov = ui.hover(r);
        let fill = if w.focused { active_fill } else if hov { t.surface_hi } else if hidden { CLEAR } else { t.surface };
        let outline = if w.focused || hov { t.red } else if hidden { t.border.fade(0.6) } else { t.border };
        ui.cv.pxbox(r, &BoxStyle::new(fill, outline).bevel(!hidden).shadow(if w.focused { 2 } else { 0 }));
        if w.focused {
            ui.cv.fill(R::new(r.x + 4, r.bottom() - 3, r.w - 8, 1), t.bg.fade(0.35));
        }
        if w.urgent && !w.focused {
            ui.cv.outline(r, t.ember, 1);
        }
        let mut cx = r.x + 6;
        let icon = icons::icon_for(&st.apps, &w.app_id);
        ui.app_icon(&icon, cx, r.cy() - icon_size / 2, icon_size, if hidden { 0.45 } else { 1.0 });
        cx += icon_size + 6;
        if hidden {
            bar_icon(ui, st, "min", cx, r.cy(), t.text_faint);
            cx += icon_size + 6;
        }
        let title = if w.title.is_empty() { &w.app_id } else { &w.title };
        let c = if w.focused { active_text } else if hidden { t.text_faint } else { t.text };
        ui.text_in(bar_font(st), R::new(cx, r.y, r.right() - cx - 6, r.h), title, c);
        ui.zone(r, Act::Task(w.id), Cur::Pointer);
        x += iw + tg;
    }
    ui.cv.pop_clip();
}

impl App {
    /// Crea la superficie de la barra en el monitor.
    pub fn mk_bar(&mut self, out: &str) {
        use smithay_client_toolkit::shell::wlr_layer::{KeyboardInteractivity, Layer};
        let p = self.bar_place(out);
        let id = self.mk(SKind::Bar, out, Layer::Top, "aspire-bar", p.anchor, p.size, p.margin, p.excl, KeyboardInteractivity::None);
        if id == 0 {
            return;
        }
        if let Some(s) = self.surfs.get_mut(&id) {
            s.anchor_side = p.key;
            // mk calcula el origen con márgenes superior e izquierdo; en las barras inferior y derecha, el origen está al lado opuesto.
            s.margin = p.origin;
            s.applied = p.origin;
        }
    }

    /// Calcula anclaje, márgenes y esquina superior izquierda de la superficie de la barra en el monitor.
    fn bar_place(&self, out: &str) -> BarPlace {
        use smithay_client_toolkit::shell::wlr_layer::Anchor;
        let (ow, oh) = self.output_size(out);
        let v = vert(&self.st.set);
        let span = if v { oh } else { ow };
        let (m, side, th) = geo_on(&self.st.set, span);
        let key = format!("{} {m} {side} {th} {ow} {oh}", self.st.set.bar_pos);
        let (anchor, margin, size, origin) = match self.st.set.bar_pos.as_str() {
            "bottom" => (Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT, (0, side, m, side), (0, th), (side, oh - m - th)),
            "left" => (Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM, (side, 0, side, m), (th, 0), (m, side)),
            "right" => (Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM, (side, m, side, 0), (th, 0), (ow - m - th, side)),
            _ => (Anchor::TOP | Anchor::LEFT | Anchor::RIGHT, (m, side, 0, side), (0, th), (side, m)),
        };
        // La zona exclusiva coincide con el grosor de la barra en cualquier borde.
        let excl = th;
        BarPlace { anchor, margin, size, origin, key, excl }
    }

    /// Actualiza la geometría en el mismo borde; al cambiar de borde recrea la superficie para que el compositor libere la zona exclusiva anterior.
    pub fn sync_bar(&mut self) {
        use smithay_client_toolkit::shell::WaylandSurface;
        let mut moved = false;
        for id in self.find(&SKind::Bar) {
            let Some((out, old_key)) = self.surfs.get(&id).map(|s| (s.output.clone(), s.anchor_side.clone())) else { continue };
            let p = self.bar_place(&out);
            if edge_changed(&old_key, &p.key) {
                // Algunos compositores conservan la zona exclusiva del borde anterior al cambiar el anclaje en el sitio.
                // Destruir la superficie la libera antes de crear la barra en el nuevo borde.
                self.destroy(id);
                self.mk_bar(&out);
                moved = true;
                continue;
            }
            let Some(s) = self.surfs.get_mut(&id) else { continue };
            if s.anchor_side == p.key {
                continue;
            }
            s.anchor_side = p.key;
            s.layer.set_anchor(p.anchor);
            s.layer.set_size(p.size.0 as u32, p.size.1 as u32);
            s.layer.set_margin(p.margin.0, p.margin.1, p.margin.2, p.margin.3);
            s.layer.set_exclusive_zone(p.excl);
            s.layer.commit();
            s.margin = p.origin;
            s.applied = p.origin;
            s.dirty = true;
            moved = true;
        }
        if moved {
            // Mueve al nuevo lugar todo lo que se posiciona junto a la barra.
            self.close_popup();
            self.close_menu();
            self.close_kind(&SKind::Catcher);
            self.sync_dock();
            self.sync_widgets();
        }
    }

    pub fn bar_on(&self, out: &str) -> bool {
        shown_on(&self.st.set.bar_outputs, &self.output_names(), out)
    }

    /// Reconcilia las barras de barOutputs: elimina sobrantes y duplicados, y crea las que falten (como máximo una por pantalla).
    pub fn sync_bar_outputs(&mut self) {
        let names = self.output_names();
        let closing: Vec<u32> = self.surfs.iter().filter(|(_, s)| s.kind == SKind::Bar && s.closing).map(|(id, _)| *id).collect();
        for id in closing {
            self.destroy(id);
        }
        let bar_rows: Vec<(u32, String)> = self
            .surfs
            .iter()
            .filter(|(_, s)| s.kind == SKind::Bar && !s.closing)
            .filter(|(_, s)| match (&s.wl_out, self.output_obj(&s.output)) {
                (Some(bound), Some(cur)) => bound == &cur,
                _ => true,
            })
            .map(|(id, s)| (*id, s.output.clone()))
            .collect();
        let stale_bars: Vec<u32> = self
            .surfs
            .iter()
            .filter(|(_, s)| s.kind == SKind::Bar && !s.closing)
            .filter(|(_, s)| matches!((&s.wl_out, self.output_obj(&s.output)), (Some(bound), Some(cur)) if bound != &cur))
            .map(|(id, _)| *id)
            .collect();
        for id in stale_bars {
            self.destroy(id);
        }
        let mut seen = std::collections::HashSet::new();
        let wanted: Vec<String> = names.iter().filter(|n| !self.st.bar_hidden && self.bar_on(n) && seen.insert((*n).clone())).cloned().collect();
        let (drop_ids, missing) = reconcile_bars(&bar_rows, &wanted);
        let dropped = !drop_ids.is_empty();
        for id in drop_ids {
            self.destroy(id);
        }
        if dropped {
            self.close_popup();
            self.close_menu();
        }
        for n in missing {
            self.mk_bar(&n);
        }
    }

    /// Espacio que ocupa la barra desde el borde superior (0 si no existe o está en otro borde); el dock superior, los widgets,
    /// los títulos de ventana y demás elementos que parten de arriba deben colocarse debajo.
    pub fn bar_bottom(&self, out: &str) -> i32 {
        self.bar_reserve(out).0
    }

    /// Espacio ocupado por la barra en cada borde del monitor: (arriba, derecha, abajo, izquierda), como set_margin.
    pub fn bar_reserve(&self, out: &str) -> (i32, i32, i32, i32) {
        if self.st.bar_hidden || !self.bar_on(out) {
            return (0, 0, 0, 0);
        }
        // Distancia desde el borde de la pantalla hasta el borde exterior de la barra.
        let Some(b) = self.bar_rect(out) else { return (0, 0, 0, 0) };
        let (ow, oh) = self.output_size(out);
        match self.st.set.bar_pos.as_str() {
            "bottom" => (0, 0, oh - b.y, 0),
            "left" => (0, 0, 0, b.right()),
            "right" => (0, ow - b.x, 0, 0),
            _ => (b.bottom(), 0, 0, 0),
        }
    }

    /// Devuelve el rectángulo de la barra en el monitor o None si no hay una.
    pub fn bar_rect(&self, out: &str) -> Option<R> {
        if self.st.bar_hidden || !self.bar_on(out) {
            return None;
        }
        let (ow, oh) = self.output_size(out);
        let s = &self.st.set;
        let v = vert(s);
        let span = if v { oh } else { ow };
        let (m, side, th) = geo_on(s, span);
        Some(match s.bar_pos.as_str() {
            "bottom" => R::new(side, oh - m - th, ow - 2 * side, th),
            "left" => R::new(m, side, th, oh - 2 * side),
            "right" => R::new(ow - m - th, side, th, oh - 2 * side),
            _ => R::new(side, m, ow - 2 * side, th),
        })
    }
}

struct BarPlace {
    anchor: smithay_client_toolkit::shell::wlr_layer::Anchor,
    /// Márgenes en orden: arriba, derecha, abajo e izquierda, como set_margin.
    margin: (i32, i32, i32, i32),
    /// Tamaño para set_size: longitud junto al borde 0 (se extiende mediante anclajes) y grosor propio.
    size: (i32, i32),
    origin: (i32, i32),
    key: String,
    /// Zona exclusiva medida desde el borde (sin margen, que el compositor añade por su cuenta).
    excl: i32,
}

fn edge_changed(old: &str, new: &str) -> bool {
    old.split_whitespace().next() != new.split_whitespace().next()
}

/// Devuelve los ID de barras sobrantes o duplicadas y las pantallas donde falta crear una barra.
fn reconcile_bars(existing: &[(u32, String)], wanted: &[String]) -> (Vec<u32>, Vec<String>) {
    let mut keep = std::collections::HashSet::new();
    let mut drop_ids = Vec::new();
    let mut sorted = existing.to_vec();
    sorted.sort_by_key(|(id, _)| *id);
    for (id, out) in sorted {
        if wanted.contains(&out) && keep.insert(out) {
            continue;
        }
        drop_ids.push(id);
    }
    let mut wanted_seen = std::collections::HashSet::new();
    let missing = wanted.iter().filter(|n| wanted_seen.insert((*n).clone()) && !keep.contains(*n)).cloned().collect();
    (drop_ids, missing)
}

/// Indica si la barra debe mostrarse en `out` (barOutputs = list; `present` son las pantallas actuales): lista vacía significa todas.
/// Si ninguna pantalla de la lista está conectada (por ejemplo, un portátil sin su monitor externo), también la muestra en todas para no dejar la barra oculta.
pub fn shown_on(list: &[String], present: &[String], out: &str) -> bool {
    list.is_empty() || list.iter().any(|o| o == out) || !present.iter().any(|n| list.contains(n))
}

#[cfg(test)]
mod tests {
    #[test]
    fn battery_percentage_starts_after_the_full_icon_width() {
        for (cell, text_width) in [(1, 18), (3, 24)] {
            let (width, text_x) = super::battery_bar_layout(cell, text_width);
            assert_eq!(text_x, 11 * cell + 6);
            assert_eq!(width, text_x + text_width);
        }
    }

    #[test]
    fn gpu_bar_shows_detected_hardware_without_fabricating_a_load() {
        let mut sys = crate::sys::Sys::default();
        sys.has_gpu = true;
        assert!(super::gpu_module_visible(&sys));

        sys.gpu_load_available = true;
        assert!(super::gpu_module_visible(&sys));

        sys.gpu_load_available = false;
        sys.gpu_sleep = true;
        assert!(super::gpu_module_visible(&sys));

        sys.has_gpu = false;
        assert!(!super::gpu_module_visible(&sys));
    }

    #[test]
    fn focused_task_uses_accent_fill_with_dark_text() {
        let mut theme = aspire_px::theme::Theme::new(0x3788b3, 1.0, 0.55, 0.0, 1.0, false);
        theme.red = crate::gfx::C::hex(0x3788b3);
        theme.selection = crate::gfx::C::hex(0x35262a);
        theme.bg = crate::gfx::C::hex(0x0d0e11);
        theme.text_hi = crate::gfx::C::hex(0xffffff);
        theme.text = crate::gfx::C::hex(0xe6d8d0);

        let (fill, foreground) = super::focused_task_colors(&theme);

        // El fondo usa el acento vivo del tema (igual que el workspace activo) con texto oscuro t.bg.
        assert_eq!(fill, theme.red);
        assert_eq!(foreground, theme.bg);
    }

    #[test]
    fn lite_mode_uses_an_opaque_bar_panel() {
        let settings = crate::config::Settings { lite: true, ..crate::config::Settings::default() };
        let theme = aspire_px::theme::Theme::new(0xc4161c, 1.0, 0.78, 0.0, 1.0, false);

        assert_eq!(super::bar_panel(theme, &settings).0 >> 24, 0xff);
    }

    #[test]
    fn clock_uses_twelve_hour_time_for_midnight_noon_and_seconds() {
        assert_eq!(super::clock_time(0, 7, None), "12:07 AM");
        assert_eq!(super::clock_time(12, 5, Some(9)), "12:05:09 PM");
        assert_eq!(super::clock_time(13, 2, None), "1:02 PM");
        assert_eq!(super::clock_time(23, 59, None), "11:59 PM");
        assert_eq!(super::clock_parts(0, 7, None).join(" "), "12 AM 07");
        assert_eq!(super::clock_parts(12, 5, Some(9)).join(" "), "12 PM 05 09");
    }
    #[test]
    fn shapes() {
        let mut s = crate::config::Settings::default();
        assert_eq!(super::geo(&s, 1920), (0, 0, 32));
        s.bar_float = true;
        assert_eq!(super::geo(&s, 1920), (6, 6, 32));
        s.bar_height = 40;
        assert_eq!(super::geo(&s, 1920), (6, 6, 40));
        s.bar_width_pc = 60;
        let (top, side, _) = super::geo(&s, 1920);
        // Ocupa el 60 % del monitor; los márgenes laterales son iguales con una tolerancia de ±1 px.
        assert_eq!(top, 6);
        assert!((1920 - 2 * side - 1152).abs() <= 1);
        // Monitor estrecho y margen grande: no debe fallar y la placa debe permanecer dentro de la pantalla.
        s.bar_margin = 32;
        s.bar_width_pc = 30;
        for ow in [0, 1, 100, 250, 300] {
            assert!(super::geo(&s, ow).1 >= 0);
        }
        for ow in [640, 1280, 3840] {
            let (_, side, _) = super::geo(&s, ow);
            assert!(side >= 32 && 2 * side + 240 <= ow, "{ow}");
        }
    }

    #[test]
    fn bar_width_uses_the_same_monitor_percentage() {
        let s = crate::config::Settings { bar_width_pc: 90, ..crate::config::Settings::default() };
        let (_, hdmi_side, _) = super::geo_on(&s, 1680);
        let (_, edp_side, _) = super::geo_on(&s, 1920);
        assert_eq!(1680 - 2 * hdmi_side, 1512);
        assert_eq!(1920 - 2 * edp_side, 1728);
        assert_eq!((1680 - 2 * hdmi_side) * 100 / 1680, 90);
        assert_eq!((1920 - 2 * edp_side) * 100 / 1920, 90);
    }


    #[test]
    fn reconcile_bars_removes_duplicates_and_stale_outputs() {
        let existing = vec![
            (1, "eDP-1".to_string()),
            (2, "eDP-1".to_string()),
            (3, "HDMI-A-1".to_string()),
        ];
        let wanted = vec!["eDP-1".to_string()];
        let (drop_ids, missing) = super::reconcile_bars(&existing, &wanted);
        assert_eq!(drop_ids, vec![2, 3]);
        assert!(missing.is_empty());

        let (drop_ids, missing) = super::reconcile_bars(&existing, &["eDP-1".to_string(), "DP-1".to_string()]);
        assert_eq!(drop_ids, vec![2, 3]);
        assert_eq!(missing, vec!["DP-1".to_string()]);

        let (_, missing) = super::reconcile_bars(&[], &["eDP-1".to_string(), "eDP-1".to_string()]);
        assert_eq!(missing, vec!["eDP-1".to_string()]);
    }

    #[test]
    fn bar_edge_change_requires_surface_recreation() {
        assert!(super::edge_changed("top 6 6 32 1920 1080", "left 6 6 32 1920 1080"));
        assert!(super::edge_changed("left 6 6 32 1920 1080", "bottom 8 8 40 1920 1080"));
        assert!(!super::edge_changed("top 6 6 32 1920 1080", "top 8 8 40 1920 1080"));
    }

    #[test]
    fn rate_fits_three_signs() {
        use super::rate3;
        assert_eq!(rate3(0.0), "0K");
        assert_eq!(rate3(9.0 * 1024.0), "9K");
        assert_eq!(rate3(596.0 * 1024.0), ".6M");
        assert_eq!(rate3(12.0 * 1048576.0), "12M");
        assert_eq!(rate3(1.5 * 1073741824.0), "2G");
        for b in [0.0, 1e3, 1e5, 101_900.0, 1e6, 1e7, 1.04e8, 1e8, 1e9, 1e10, 1e11] {
            assert!(rate3(b).chars().count() <= 3, "{b} → {}", rate3(b));
        }
    }
}
