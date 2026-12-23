// Pantallas (Ajustes → Pantallas): posición con el ratón, resolución, frecuencia, escala, rotación y VRR.
// MangoWM configura la disposición mediante su IPC; esta pestaña muestra los monitores disponibles.

use crate::app::{App, SKind, State};
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};
use std::cell::Cell;
use std::time::{Duration, Instant};

const SCALES: &[f64] = &[1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
const TRANSFORMS: &[&str] = &["normal", "90", "180", "270"];

#[derive(Clone, Default, PartialEq)]
pub struct Mode {
    pub w: i32,
    pub h: i32,
    pub mhz: i32,
    pub pref: bool,
}

#[derive(Clone, Default)]
pub struct Out {
    pub name: String,
    pub desc: String,
    pub mm: (i64, i64),
    pub modes: Vec<Mode>,
    pub mode: usize,
    pub on: bool,
    /// Estado actual en el compositor (on contiene los cambios pendientes); la barra solo aparece en salidas activas.
    pub live: bool,
    pub x: i32,
    pub y: i32,
    pub scale: f64,
    pub transform: String,
    pub vrr_ok: bool,
    pub vrr_supported: Option<bool>,
    /// Mango: 0 desactivado, 1 activado. Mango no ofrece el modo «solo en juegos».
    pub vrr: u8,
}

impl Out {
    fn cur(&self) -> Mode {
        self.modes.get(self.mode).cloned().unwrap_or_default()
    }
    /// Tamaño lógico: resolución con rotación aplicada y dividida por la escala (scale == 0 no produce NaN/Inf).
    pub fn size(&self) -> (i32, i32) {
        let m = self.cur();
        let (w, h) = if matches!(self.transform.as_str(), "90" | "270" | "flipped-90" | "flipped-270") { (m.h, m.w) } else { (m.w, m.h) };
        let sc = if self.scale.is_finite() && self.scale > 0.0 { self.scale } else { 1.0 };
        ((w as f64 / sc).round() as i32, (h as f64 / sc).round() as i32)
    }
}

pub fn is_internal_output(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["edp", "lvds", "dsi"].iter().any(|prefix| name.starts_with(prefix))
}

type RevertSnap = (Vec<(std::path::PathBuf, Option<String>)>, Instant);

#[derive(Default)]
pub struct Disp {
    pub outs: Vec<Out>,
    pub sel: usize,
    /// Hay cambios pendientes de aplicar.
    pub edited: bool,
    /// Posición desde la que se empezó a arrastrar la pantalla.
    pub drag: Option<(i32, i32)>,
    /// Archivos de configuración anteriores y momento en que se revierten.
    pub revert: Option<RevertSnap>,
    pub reload_at: Option<Instant>,
    /// Escala y origen del diagrama; permanecen fijos mientras se arrastra.
    view: Cell<(f64, f64, f64)>,
}

/// Analiza la salida de `mmsg get all-monitors`.
pub fn from_mango(v: &serde_json::Value) -> Vec<Out> {
    let arr = v
        .as_array()
        .or_else(|| ["all_monitors", "all-monitors", "monitors"].iter().find_map(|k| v.get(*k).and_then(serde_json::Value::as_array)))
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut outs = Vec::new();
    for m in arr {
        let name = m["name"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() {
            continue;
        }
        let w = m["width"].as_i64().unwrap_or(0) as i32;
        let h = m["height"].as_i64().unwrap_or(0) as i32;
        let mhz = m["refresh_rate"]
            .as_f64()
            .or_else(|| m["refresh"].as_f64())
            .map(|r| if r > 1000.0 { r.round() as i32 } else { (r * 1000.0).round() as i32 })
            .unwrap_or(60_000);
        let mut modes = Vec::new();
        if let Some(ms) = m["modes"].as_array() {
            for md in ms {
                let mw = md["width"].as_i64().unwrap_or(0) as i32;
                let mh = md["height"].as_i64().unwrap_or(0) as i32;
                let mmhz = md["refresh_rate"]
                    .as_f64()
                    .or_else(|| md["refresh"].as_f64())
                    .map(|r| if r > 1000.0 { r.round() as i32 } else { (r * 1000.0).round() as i32 })
                    .unwrap_or(60_000);
                if mw > 0 && mh > 0 {
                    modes.push(Mode { w: mw, h: mh, mhz: mmhz, pref: md["preferred"].as_bool().unwrap_or(false) });
                }
            }
        }
        if modes.is_empty() && w > 0 && h > 0 {
            modes.push(Mode { w, h, mhz, pref: true });
        }
        let mode = modes
            .iter()
            .position(|md| md.w == w && md.h == h && (md.mhz - mhz).abs() < 500)
            .or_else(|| modes.iter().position(|md| md.w == w && md.h == h))
            .unwrap_or(0);
        let scale = m["scale"].as_f64().filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0);
        let transform = m["transform"]
            .as_str()
            .map(|s| match s {
                "90" | "180" | "270" | "flipped" | "flipped-90" | "flipped-180" | "flipped-270" => s.to_string(),
                _ => "normal".to_string(),
            })
            .unwrap_or_else(|| transform_from_rr(m["rr"].as_u64().unwrap_or(0)));
        let desc = m["description"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| {
                let mk = m["make"].as_str().unwrap_or("").trim();
                let md = m["model"].as_str().unwrap_or("").trim();
                match (mk.is_empty(), md.is_empty()) {
                    (false, false) => format!("{mk} {md}"),
                    (false, true) => mk.to_string(),
                    (true, false) => md.to_string(),
                    (true, true) => name.clone(),
                }
            });
        let mm = (
            m["physical_width"].as_i64().unwrap_or(0),
            m["physical_height"].as_i64().unwrap_or(0),
        );
        let enabled = m["enabled"].as_bool().unwrap_or(w > 0 && h > 0);
        let vrr_supported = m["vrr_supported"].as_bool();
        // Mango exposes `is_vrr` as the active state, not hardware capability. Permit the config
        // control unless Mango explicitly says unsupported; the driver may ignore it if unavailable.
        let vrr_ok = vrr_supported != Some(false);
        let vrr = m["vrr"]
            .as_u64()
            .map(|n| n > 0)
            .or_else(|| m["vrr"].as_bool())
            .or_else(|| m["is_vrr"].as_bool())
            .unwrap_or(false) as u8;
        outs.push(Out {
            name,
            desc,
            mm,
            modes,
            mode,
            on: enabled,
            live: enabled,
            x: m["x"].as_i64().unwrap_or(0) as i32,
            y: m["y"].as_i64().unwrap_or(0) as i32,
            scale,
            transform,
            vrr_ok,
            vrr_supported,
            vrr,
        });
    }
    outs
}

fn transform_from_rr(rr: u64) -> String {
    match rr {
        1 => "90",
        2 => "180",
        3 => "270",
        4 => "flipped",
        5 => "flipped-90",
        6 => "flipped-180",
        7 => "flipped-270",
        _ => "normal",
    }
    .to_string()
}

pub(crate) fn rr_from_transform(transform: &str) -> u8 {
    match transform {
        "90" => 1,
        "180" => 2,
        "270" => 3,
        "flipped" => 4,
        "flipped-90" => 5,
        "flipped-180" => 6,
        "flipped-270" => 7,
        _ => 0,
    }
}

fn wl_transform_str(tr: wayland_client::protocol::wl_output::Transform) -> String {
    use wayland_client::protocol::wl_output::Transform;
    match tr {
        Transform::_90 => "90",
        Transform::_180 => "180",
        Transform::_270 => "270",
        Transform::Flipped => "flipped",
        Transform::Flipped90 => "flipped-90",
        Transform::Flipped180 => "flipped-180",
        Transform::Flipped270 => "flipped-270",
        _ => "normal",
    }
    .to_string()
}

/// genera ~/.config/mango/monitor.toml con las reglas [[rule.monitor_rule]]
pub fn mango_toml(outs: &[Out]) -> String {
    let mut s = String::from("# written by aspire-shell (settings → screens); loaded from config.toml\n");
    for o in outs {
        let m = o.cur();
        if m.w <= 0 || m.h <= 0 {
            continue;
        }
        let name = crate::games::regex_escape(&o.name);
        s += &format!("\n[[rule.monitor_rule]]\nname = \"^{name}$\"\n");
        if !o.on {
            s += "disable = 1\n";
            continue;
        }
        s += "disable = 0\n";
        s += &format!("rr = {}\nvrr = {}\n", rr_from_transform(&o.transform), u8::from(o.vrr > 0));
        let hz = m.mhz as f64 / 1000.0;
        let hz_str = if (hz - hz.round()).abs() < 0.01 {
            format!("{}", hz.round() as i32)
        } else {
            format!("{hz:.3}")
        };
        s += &format!(
            "width = {}\nheight = {}\nrefresh = {}\nx = {}\ny = {}\nscale = {}\n",
            m.w, m.h, hz_str, o.x, o.y, o.scale
        );
    }
    s
}

fn hz(mhz: i32) -> String {
    let v = mhz as f64 / 1000.0;
    if (v - v.round()).abs() < 0.05 {
        crate::tf!("{} Гц", "{} Hz", "{} Hz", v.round())
    } else {
        crate::tf!("{:.2} Гц", "{:.2} Hz", "{:.2} Hz", v)
    }
}

/// Calcula la escala y el origen del diagrama dentro del área b.
fn fit(d: &Disp, b: R) -> (f64, f64, f64) {
    let on: Vec<&Out> = d.outs.iter().filter(|o| o.on).collect();
    if on.is_empty() {
        return (0.1, 0.0, 0.0);
    }
    let x0 = on.iter().map(|o| o.x).min().unwrap() as f64;
    let y0 = on.iter().map(|o| o.y).min().unwrap() as f64;
    let x1 = on.iter().map(|o| o.x + o.size().0.max(1)).max().unwrap() as f64;
    let y1 = on.iter().map(|o| o.y + o.size().1.max(1)).max().unwrap() as f64;
    let dx = (x1 - x0).max(1.0);
    let dy = (y1 - y0).max(1.0);
    // Deja margen en los bordes para poder arrastrar las pantallas.
    let k = (((b.w as f64 - 40.0).max(1.0) / dx).min((b.h as f64 - 24.0).max(1.0) / dy) * 0.7).max(0.01);
    let ox = x0 - ((b.w as f64 / k) - dx) / 2.0;
    let oy = y0 - ((b.h as f64 / k) - dy) / 2.0;
    (k, ox, oy)
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let d = &st.disp;
    let mut y = crate::settings::title(ui, b.x, b.y, b.w, "экраны — тащи мышкой, чтобы расставить");
    if d.outs.is_empty() {
        let none = crate::tf!("MangoWM не вернул ни одного экрана", "MangoWM did not report any displays", "O MangoWM não informou nenhuma tela");
        ui.text_in(PX, R::new(b.x, y, b.w, 20), &none, t.text_faint);
        return;
    }
    // Diagrama de pantallas.
    let mapr = R::new(b.x, y, b.w, 150);
    ui.cv.pxbox(mapr, &BoxStyle::new(t.code_bg, t.border));
    if d.drag.is_none() {
        d.view.set(fit(d, mapr));
    }
    let (k, ox, oy) = d.view.get();
    ui.cv.push_clip(R::new(mapr.x + 2, mapr.y + 2, mapr.w - 4, mapr.h - 4));
    for (i, o) in d.outs.iter().enumerate().filter(|(_, o)| o.on) {
        let (w, h) = o.size();
        let r = R::new(mapr.x + ((o.x as f64 - ox) * k) as i32, mapr.y + ((o.y as f64 - oy) * k) as i32, (w as f64 * k) as i32, (h as f64 * k) as i32);
        let sel = d.sel == i;
        let hov = ui.hover(r);
        ui.cv.pxbox(r, &BoxStyle::new(if sel { t.selection } else { t.surface }, if sel { t.ember } else if hov { t.red } else { t.border }).bevel(true).shadow(2));
        ui.cv.text_center(ui.f, PX, R::new(r.x, r.cy() - 18, r.w, 18), &o.name, if sel { t.text } else { t.text_dim });
        ui.cv.text_center(ui.f, PX, R::new(r.x, r.cy(), r.w, 18), &format!("{}×{}", o.cur().w, o.cur().h), if sel { t.text_dim } else { t.text_faint });
        ui.zone(r, Act::DispDrag(i), Cur::Grab);
    }
    ui.cv.pop_clip();
    y += 158;
    // Selector de pantalla mediante botones (las salidas desactivadas no aparecen en el diagrama).
    let n = d.outs.len() as i32;
    let bw = ((b.w - (n - 1) * 6) / n).min(180);
    for (i, o) in d.outs.iter().enumerate() {
        ui.button(R::new(b.x + i as i32 * (bw + 6), y, bw, 24), &o.name, if o.on { "screen" } else { "close" }, Tone::Ghost, d.sel == i, true, Act::DispSel(i));
    }
    y += 32;
    let Some(o) = d.outs.get(d.sel) else { return };
    let size = if o.mm.0 > 0 { format!(" · {}″", (((o.mm.0 * o.mm.0 + o.mm.1 * o.mm.1) as f64).sqrt() / 25.4).round()) } else { String::new() };
    ui.cv.text_in(ui.f, PX, R::new(b.x, y, b.w, 20), &format!("{}{}", o.desc, size), t.text_dim);
    y += 26;
    let half = (b.w - 12) / 2;
    let m = o.cur();
    crate::settings::opt_btn(ui, R::new(b.x, y, half, 26), "разрешение", &format!("{}×{}", m.w, m.h), Act::Disp("res"));
    crate::settings::opt_btn(ui, R::new(b.x + half + 12, y, half, 26), "частота", &hz(m.mhz), Act::Disp("hz"));
    y += 32;
    let crisp = (o.scale - o.scale.round()).abs() < 0.01;
    crate::settings::opt_btn(ui, R::new(b.x, y, half, 26), "масштаб", &format!("{}{}", o.scale, if crisp { "" } else { " ~" }), Act::Disp("scale"));
    let tr = if o.transform == "normal" { "нет".to_string() } else { format!("{}°", o.transform.trim_start_matches("flipped-")) };
    crate::settings::opt_btn(ui, R::new(b.x + half + 12, y, half, 26), "поворот", &tr, Act::Disp("transform"));
    y += 34;
    ui.toggle(R::new(b.x, y, half, 26), "включён", "", o.on, Act::Disp("on"));
    // La barra se actualiza al instante, sin pulsar «Aplicar»: es un ajuste de la shell, no del compositor (#8).
    // Se muestra para las pantallas activas en el compositor; una pantalla desactivada no mantiene la barra.
    let live = live_names(&d.outs);
    let bar = crate::bar::shown_on(&st.set.bar_outputs, &live, &o.name);
    if o.vrr_ok {
        let v = ["выкл", "вкл"][o.vrr.min(1) as usize];
        crate::settings::opt_btn(ui, R::new(b.x + half + 12, y, half, 26), "VRR", v, Act::Disp("vrr"));
    } else {
        ui.text_in(PX, R::new(b.x + half + 38, y + 2, half - 26, 20), "VRR не поддерживается", t.text_faint);
    }
    y += 30;
    if o.live && live.len() > 1 {
        ui.toggle(R::new(b.x, y, half, 26), "бар на этом экране", "", bar, Act::Disp("bar"));
        y += 30;
    }
    // Un monitor conectado por dos cables puede aparecer como dos pantallas contiguas en el compositor.
    let twin = o.on && d.outs.iter().any(|x| x.name != o.name && x.on && x.mm == o.mm && o.mm.0 > 0 && x.modes == o.modes);
    if twin {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "похоже, это тот же монитор на втором кабеле — выключи один", t.ember);
        y += 22;
    }
    ui.text_in(PX, R::new(b.x, y, b.w, 20), if crisp { "масштаб целый — пиксели чёткие" } else { "дробный масштаб размывает пиксельный шрифт" }, if crisp { t.text_faint } else { t.ember });
    // Aplicar o revertir los cambios.
    let by = b.bottom() - 28;
    if let Some((_, at)) = &d.revert {
        let left = at.saturating_duration_since(Instant::now()).as_secs();
        ui.text_in(PX, R::new(b.x, by, b.w - 260, 28), &crate::tf!("оставить? откат через {} с", "keep it? reverting in {} s", "manter? revertendo em {} s", left), t.ember);
        ui.button(R::new(b.right() - 250, by, 120, 28), "вернуть", "reboot", Tone::Plain, false, true, Act::Disp("revert"));
        ui.button(R::new(b.right() - 120, by, 120, 28), "оставить", "check", Tone::Primary, false, true, Act::Disp("keep"));
    } else {
        ui.button(R::new(b.right() - 250, by, 120, 28), "сбросить", "reboot", Tone::Plain, false, d.edited, Act::Disp("reset"));
        ui.button(R::new(b.right() - 120, by, 120, 28), "применить", "check", Tone::Primary, false, d.edited, Act::Disp("apply"));
    }
}

fn live_names(outs: &[Out]) -> Vec<String> {
    outs.iter().filter(|o| o.live).map(|o| o.name.clone()).collect()
}

/// Calcula `barOutputs` después de pulsar la pantalla `name` (`all` contiene las pantallas actuales); `None` significa que no cambia.
fn bar_toggle(all: &[String], list: &[String], name: &str) -> Option<Vec<String>> {
    let mut on: Vec<String> = all.iter().filter(|n| crate::bar::shown_on(list, all, n)).cloned().collect();
    if on.iter().any(|n| n == name) {
        if on.len() == 1 {
            return None;
        }
        on.retain(|n| n != name);
    } else {
        on.push(name.to_string());
    }
    Some(if all.iter().all(|n| on.contains(n)) { vec![] } else { on })
}

impl App {
    /// Activa o desactiva la barra en la pantalla `i`. La lista contiene las pantallas con barra; una lista vacía significa todas.
    /// No se puede quitar la última barra: si la lista quedara vacía, volvería a mostrarse en todas las pantallas.
    fn disp_bar(&mut self, i: usize) {
        let all = live_names(&self.st.disp.outs);
        let Some(name) = self.st.disp.outs.get(i).map(|o| o.name.clone()).filter(|n| all.contains(n)) else { return };
        if let Some(l) = bar_toggle(&all, &self.st.set.bar_outputs, &name) {
            self.st.set.bar_outputs = l;
            self.settings_changed();
        }
    }

    /// lee pantallas desde Wayland OutputState y enriquece con IPC de MangoWM si está activo
    pub fn disp_load(&self) -> Vec<Out> {
        let mut outs = Vec::new();
        for o in self.outputs.outputs() {
            let Some(i) = self.outputs.info(&o) else { continue };
            let Some(name) = i.name.filter(|n| !n.is_empty()) else { continue };
            if outs.iter().any(|x: &Out| x.name == name) {
                continue;
            }
            let modes: Vec<Mode> = i
                .modes
                .iter()
                .filter(|m| m.dimensions.0 > 0 && m.dimensions.1 > 0)
                .map(|m| Mode { w: m.dimensions.0, h: m.dimensions.1, mhz: m.refresh_rate, pref: m.preferred })
                .collect();
            let mode = i
                .modes
                .iter()
                .position(|m| m.current)
                .or_else(|| modes.iter().position(|m| m.pref))
                .unwrap_or(0);
            let desc = i
                .description
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| {
                    match (i.make.trim().is_empty(), i.model.trim().is_empty()) {
                        (false, false) => format!("{} {}", i.make.trim(), i.model.trim()),
                        (false, true) => i.make.trim().to_string(),
                        (true, false) => i.model.trim().to_string(),
                        (true, true) => name.clone(),
                    }
                });
            let (x, y) = i.logical_position.unwrap_or(i.location);
            let scale = if i.scale_factor > 0 { i.scale_factor as f64 } else { 1.0 };
            let live = i.logical_size.is_none_or(|(w, h)| w > 0 && h > 0);
            outs.push(Out {
                name,
                desc,
                mm: (i.physical_size.0 as i64, i.physical_size.1 as i64),
                modes,
                mode,
                on: live,
                live,
                x,
                y,
                scale,
                transform: wl_transform_str(i.transform),
                vrr_ok: false,
                vrr_supported: None,
                vrr: 0,
            });
        }
        if let Some(v) = crate::mango::monitors() {
            for mo in from_mango(&v) {
                if let Some(ex) = outs.iter_mut().find(|o| o.name == mo.name) {
                    ex.x = mo.x;
                    ex.y = mo.y;
                    ex.scale = mo.scale;
                    ex.transform = mo.transform;
                    ex.vrr_ok = mo.vrr_ok;
                    ex.vrr_supported = mo.vrr_supported;
                    ex.vrr = mo.vrr;
                    ex.live = mo.live;
                    ex.on = mo.on;
                    if ex.modes.is_empty() {
                        ex.modes = mo.modes;
                        ex.mode = mo.mode;
                    }
                } else {
                    outs.push(mo);
                }
            }
        }
        outs.sort_by(|a, b| a.x.cmp(&b.x).then(a.y.cmp(&b.y)).then(a.name.cmp(&b.name)));
        outs
    }

    pub fn disp_open(&mut self) {
        if self.st.disp.revert.is_none() {
            self.st.disp.outs = self.disp_load();
            self.st.disp.edited = false;
            self.st.disp.sel = self.st.disp.sel.min(self.st.disp.outs.len().saturating_sub(1));
        }
    }

    pub fn disp_click(&mut self, a: &Act) {
        let d = &mut self.st.disp;
        let n_on = d.outs.iter().filter(|x| x.on).count();
        match a {
            Act::DispSel(i) | Act::DispDrag(i) => d.sel = *i,
            Act::Disp(op) => {
                let i = d.sel;
                if let Some(o) = d.outs.get_mut(i) {
                    let m = o.cur();
                    match *op {
                        "res" => {
                            let mut rs: Vec<(i32, i32)> = vec![];
                            for x in &o.modes {
                                if x.w > 0 && x.h > 0 && !rs.contains(&(x.w, x.h)) {
                                    rs.push((x.w, x.h));
                                }
                            }
                            if !rs.is_empty() {
                                rs.sort_by_key(|r| -(r.0 * r.1));
                                let j = rs.iter().position(|r| *r == (m.w, m.h)).map(|j| (j + 1) % rs.len()).unwrap_or(0);
                                let (w, h) = rs[j];
                                // Conserva la frecuencia si está disponible; de lo contrario, usa la más alta.
                                let same = o.modes.iter().position(|x| x.w == w && x.h == h && (x.mhz - m.mhz).abs() < 500);
                                let best = o.modes.iter().enumerate().filter(|(_, x)| x.w == w && x.h == h).max_by_key(|(_, x)| x.mhz).map(|(j, _)| j);
                                o.mode = same.or(best).unwrap_or(o.mode);
                            }
                        }
                        "hz" => {
                            let mut hs: Vec<(usize, i32)> = o.modes.iter().enumerate().filter(|(_, x)| x.w == m.w && x.h == m.h).map(|(j, x)| (j, x.mhz)).collect();
                            if !hs.is_empty() {
                                hs.sort_by_key(|h| -h.1);
                                let j = hs.iter().position(|h| h.0 == o.mode).map(|j| (j + 1) % hs.len()).unwrap_or(0);
                                o.mode = hs.get(j).map(|h| h.0).unwrap_or(o.mode);
                            }
                        }
                        "scale" => {
                            let j = SCALES.iter().position(|s| (s - o.scale).abs() < 0.01).map(|j| (j + 1) % SCALES.len()).unwrap_or(0);
                            o.scale = SCALES[j];
                        }
                        "transform" => {
                            let j = TRANSFORMS.iter().position(|s| *s == o.transform).map(|j| (j + 1) % TRANSFORMS.len()).unwrap_or(0);
                            o.transform = TRANSFORMS[j].into();
                        }
                        "vrr" if o.vrr_ok => o.vrr = (o.vrr + 1) % 2,
                        // No se puede desactivar la última pantalla.
                        "on" if !o.on || n_on > 1 => o.on = !o.on,
                        _ => {}
                    }
                }
                match *op {
                    "res" | "hz" | "scale" | "transform" | "vrr" | "on" => {
                        d.edited = true;
                        self.disp_unoverlap();
                    }
                    "apply" => self.disp_apply(),
                    "keep" => {
                        d.revert = None;
                        // La fuente «auto» se adapta a la nueva pantalla.
                        if self.st.set.font_size == 0 {
                            self.apply_fonts();
                        }
                        let d = &mut self.st.disp;
                        d.reload_at = Some(Instant::now() + Duration::from_millis(600));
                    }
                    "revert" => self.disp_revert(),
                    "reset" => self.disp_open(),
                    "bar" => self.disp_bar(i),
                    _ => {}
                }
            }
            _ => {}
        }
        self.dirty(&SKind::Modal);
    }

    /// Arrastra una pantalla por el diagrama: el desplazamiento se escala por `k` y los bordes se ajustan a los vecinos.
    pub fn disp_drag(&mut self, i: usize, dx: f64, dy: f64) {
        let d = &mut self.st.disp;
        let Some(o) = d.outs.get(i) else { return };
        let (sx, sy) = *d.drag.get_or_insert((o.x, o.y));
        let (k, _, _) = d.view.get();
        let (w, h) = o.size();
        let mut nx = sx + (dx / k) as i32;
        let mut ny = sy + (dy / k) as i32;
        let near = (10.0 / k) as i32;
        for (j, b) in d.outs.iter().enumerate() {
            if j == i || !b.on {
                continue;
            }
            let (bw, bh) = b.size();
            for c in [b.x - w, b.x + bw, b.x, b.x + bw - w] {
                if (nx - c).abs() < near {
                    nx = c;
                }
            }
            for c in [b.y - h, b.y + bh, b.y, b.y + bh - h] {
                if (ny - c).abs() < near {
                    ny = c;
                }
            }
        }
        d.sel = i;
        d.outs[i].x = nx;
        d.outs[i].y = ny;
        d.edited = true;
        self.dirty(&SKind::Modal);
    }

    pub fn disp_drag_end(&mut self) {
        self.st.disp.drag = None;
        self.disp_unoverlap();
        self.dirty(&SKind::Modal);
    }

    /// Si cambia el tamaño, las pantallas vecinas a la derecha o abajo no deben superponerse.
    fn disp_unoverlap(&mut self) {
        let outs = &mut self.st.disp.outs;
        for _ in 0..outs.len() {
            let mut moved = false;
            for a in 0..outs.len() {
                for b in 0..outs.len() {
                    if a == b || !outs[a].on || !outs[b].on {
                        continue;
                    }
                    let (aw, ah) = outs[a].size();
                    let (bw, bh) = outs[b].size();
                    let (ax, ay, bx, by) = (outs[a].x, outs[a].y, outs[b].x, outs[b].y);
                    if ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah && (bx, by) >= (ax, ay) {
                        // Desplaza `b` hacia el lado donde la superposición sea menor.
                        if ax + aw - bx <= ay + ah - by {
                            outs[b].x = ax + aw;
                        } else {
                            outs[b].y = ay + ah;
                        }
                        moved = true;
                    }
                }
            }
            if !moved {
                break;
            }
        }
    }

    fn disp_apply(&mut self) {
        let dir = crate::config::config_dir().join("mango");
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("aspire-shell: cannot create Mango config directory {}: {e}", dir.display());
            return;
        }
        let path = dir.join("monitor.toml");
        let prev = std::fs::read_to_string(&path).ok();
        let body = mango_toml(&self.st.disp.outs);
        if crate::config::write_atomic(&path, &body).is_ok() {
            self.st.disp.edited = false;
            self.st.disp.revert = Some((vec![(path, prev)], Instant::now() + Duration::from_secs(15)));
            crate::mango::run("reload_config");
            crate::login::publish_monitor_layout(&self.st.set, &self.st.disp.outs);
        } else {
            eprintln!("aspire-shell: cannot save Mango monitor configuration {}", path.display());
        }
    }

    fn disp_revert(&mut self) {
        if let Some((snaps, _)) = self.st.disp.revert.take() {
            for (path, prev) in snaps {
                match prev {
                    Some(text) => {
                        let _ = crate::config::write_atomic(&path, &text);
                    }
                    None => {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
            crate::mango::run("reload_config");
            self.st.disp.reload_at = Some(Instant::now() + Duration::from_millis(400));
        }
    }

    /// En cada tick, actualiza la cuenta atrás de reversión y vuelve a leer los ajustes tras aplicarlos.
    pub fn disp_tick(&mut self) {
        if let Some((_, at)) = &self.st.disp.revert {
            if Instant::now() >= *at {
                self.disp_revert();
            }
            self.dirty(&SKind::Modal);
        }
        if self.st.disp.reload_at.map(|t| Instant::now() >= t).unwrap_or(false) {
            self.st.disp.reload_at = None;
            self.disp_open();
            crate::login::publish(&self.st.set);
            self.dirty(&SKind::Modal);
        }
    }
}

/// Dos pantallas de ejemplo para `aspire-shell shot settings:screens`.
pub fn mock() -> Vec<Out> {
    let m = |w, h, mhz, pref| Mode { w, h, mhz, pref };
    vec![
        Out { name: "DP-1".into(), desc: "Monitor 27 QHD".into(), mm: (530, 300), modes: vec![m(2560, 1440, 165000, true), m(2560, 1440, 60000, false), m(1920, 1080, 144001, false)], mode: 0, on: true, live: true, x: 0, y: 0, scale: 1.0, transform: "normal".into(), vrr_ok: true, vrr_supported: Some(true), vrr: 1 },
        Out { name: "HDMI-A-1".into(), desc: "Dell P2419H".into(), mm: (527, 296), modes: vec![m(1920, 1080, 60000, true)], mode: 0, on: true, live: true, x: 2560, y: 180, scale: 1.25, transform: "normal".into(), vrr_ok: false, vrr_supported: Some(false), vrr: 0 },
    ]
}

#[cfg(test)]
mod tests {
    use super::bar_toggle;

    #[test]
    fn identifies_builtin_display_connectors() {
        assert!(super::is_internal_output("eDP-1"));
        assert!(super::is_internal_output("LVDS-1"));
        assert!(super::is_internal_output("DSI-1"));
        assert!(!super::is_internal_output("HDMI-A-1"));
        assert!(!super::is_internal_output("DP-1"));
    }

    #[test]
    fn parses_mango_monitors_and_generates_toml() {
        let v = serde_json::json!({"monitors": [
            {"name": "eDP-1", "width": 1920, "height": 1080, "refresh": 60, "x": 1680, "y": 0, "scale": 1.0, "is_vrr": false},
            {"name": "HDMI-A-1", "width": 1680, "height": 1050, "refresh": 59.954, "x": 0, "y": 0, "scale": 1.0}
        ]});
        let mut outs = super::from_mango(&v);
        assert_eq!(outs.len(), 2);
        assert_eq!(outs[0].name, "eDP-1");
        assert_eq!(outs[0].size(), (1920, 1080));
        assert_eq!(outs[1].modes[0].mhz, 59954);
        assert!(outs[0].vrr_ok);
        assert_eq!(outs[0].vrr_supported, None);
        assert_eq!(outs[0].vrr, 0);
        outs[0].transform = "90".into();
        outs[0].vrr = 1;
        let toml = super::mango_toml(&outs);
        assert!(toml.contains("name = \"^eDP-1$\""));
        assert!(toml.contains("refresh = 59.954"));
        assert!(toml.contains("rr = 1\nvrr = 1"));
        assert!(toml.contains("disable = 0"));
        assert!(toml.contains("x = 1680"));
        assert!(toml.contains("x = 0"));
        assert!(!toml.contains("enable ="));

        outs[0].on = false;
        let disabled = super::mango_toml(&outs);
        assert!(disabled.contains("disable = 1"));
        assert!(!disabled.contains("enable ="));
    }

    #[test]
    fn maps_mango_transform_values_to_wayland_names() {
        let transforms = ["normal", "90", "180", "270", "flipped", "flipped-90", "flipped-180", "flipped-270"];
        for (rr, transform) in transforms.into_iter().enumerate() {
            assert_eq!(super::transform_from_rr(rr as u64), transform);
            assert_eq!(super::rr_from_transform(transform), rr as u8);
        }
    }

    #[test]
    fn parses_monitor_rotation_and_explicit_vrr_capability() {
        let value = serde_json::json!({"monitors": [{
            "name": "DP-1", "width": 1920, "height": 1080, "rr": 5,
            "vrr": 0, "vrr_supported": false
        }]});
        let outputs = super::from_mango(&value);
        assert_eq!(outputs[0].transform, "flipped-90");
        assert!(!outputs[0].vrr_ok);
        assert_eq!(outputs[0].vrr_supported, Some(false));
    }

    #[test]
    fn bar_screens() {
        let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let all = v(&["DP-1", "HDMI-A-1"]);
        // Todas activas (lista vacía): quitar HDMI y dejar solo DP-1.
        assert_eq!(bar_toggle(&all, &[], "HDMI-A-1"), Some(v(&["DP-1"])));
        // La última barra no se puede quitar.
        assert_eq!(bar_toggle(&all, &v(&["DP-1"]), "DP-1"), None);
        // Volver a incluir HDMI: se muestran todas y la lista queda vacía.
        assert_eq!(bar_toggle(&all, &v(&["DP-1"]), "HDMI-A-1"), Some(vec![]));
        // Si la lista contiene una pantalla ajena (portátil sin monitor externo), se interpreta como «todas».
        assert_eq!(bar_toggle(&all, &v(&["eDP-1"]), "DP-1"), Some(v(&["HDMI-A-1"])));
    }
}
