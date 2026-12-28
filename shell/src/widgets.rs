// Виджеты рабочего стола: свой слой bottom (над обоями, под окнами). Каждый — со своими
// настройками (вид графика, анимация, размер, цвет, подложка…): ПКМ по виджету или
// настройки → виджеты. В режиме расстановки таскаются мышью: видимая часть липнет к краям монитора,
// кресту посередине, барам, соседям и сетке GRID (snap, из aspire-lite; с Shift — свободно), сетка — своя
// поверхность под ними (SKind::EditGrid, draw_grid).

use crate::app::{App, SKind, State};
use crate::clock::{local_now, RU_DAY_FULL, RU_MON, RU_MON_NOM};
use crate::config::Widget;
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, C, R};
use crate::menu::{MAct, MItem, MenuState};
use crate::theme::{Theme, WHITE};
use crate::ui::{Act, Cur, Tone, Ui};
use aspire_px::style::Style;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use smithay_client_toolkit::shell::WaylandSurface;

pub const KINDS: &[(&str, &str)] = &[("clock", "часы"), ("graph", "график"), ("net", "сеть"), ("media", "музыка"), ("poster", "постер музыки"), ("strip", "полоска музыки"), ("viz", "спектр"), ("scene", "музыкальная сцена"), ("cal", "календарь"), ("weather", "погода"), ("bt", "bluetooth"), ("script", "скрипт")];
pub const SOURCES: &[(&str, &str)] = &[("cpu", "процессор"), ("ram", "память"), ("temp", "температура"), ("gpu", "видеокарта")];
pub const STYLES: &[(&str, &str)] = &[("bars", "столбики"), ("line", "линия"), ("blocks", "клетки"), ("wave", "волна"), ("dots", "точки")];
pub const VIZ_STYLES: &[(&str, &str)] = &[
    ("bars", "столбики"),
    ("blocks", "клетки"),
    ("wave", "волна"),
    ("line", "линия"),
    ("dots", "точки"),
    ("scope", "осциллограф"),
    ("flame", "пламя"),
    ("fall", "водопад"),
    ("ring", "кольцо"),
    ("stars", "звёзды"),
    ("city", "город"),
    ("rain", "дождь"),
];
pub const VIZ_COLORS: &[(&str, &str)] = &[("theme", "тема"), ("cover", "обложка"), ("hue", "радуга"), ("mono", "моно")];
pub const SCENES: &[(&str, &str)] = &[("stage", "сцена"), ("turntable", "вертушка"), ("karaoke", "караоке"), ("city", "ночной город")];
pub const MEDIA_COVERS: &[(&str, &str)] = &[("sharp", "резкая"), ("vinyl", "винил"), ("disc", "диск"), ("cubes", "кубы")];
pub const ANIMS: &[(&str, &str)] = &[("scroll", "бегущий"), ("rise", "рост"), ("flicker", "мерцание"), ("none", "без анимации")];
pub const SIZES: &[(&str, &str)] = &[("s", "маленький"), ("m", "средний"), ("l", "большой")];
pub const COLORS: &[(&str, &str)] = &[("accent", "акцент"), ("bright", "яркий"), ("ok", "зелёный"), ("warn", "жёлтый"), ("text", "белый")];
pub const APPEARS: &[(&str, &str)] = &[("circle", "круг"), ("doors", "двери"), ("rain", "дождь"), ("diamonds", "алмазы"), ("spiral", "спираль"), ("none", "без анимации")];

pub fn name_of(list: &[(&'static str, &'static str)], id: &str) -> &'static str {
    list.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or("?")
}

pub fn color(t: &Theme, c: &str) -> C {
    match c {
        "bright" => t.ember,
        "ok" => t.ok,
        "warn" => t.warn,
        "text" => t.text,
        _ => t.red,
    }
}

pub fn size_of(w: &Widget) -> (i32, i32) {
    let k = match w.size.as_str() {
        "s" => 0,
        "l" => 2,
        _ => 1,
    };
    let (a, b, c) = match w.kind.as_str() {
        "clock" => ((260, 100), (360, 128), (540, 190)),
        "graph" | "net" => ((220, 96), (300, 124), (440, 180)),
        "media" => ((320, 112), (400, 136), (500, 170)),
        "poster" => ((260, 320), (360, 440), (520, 600)),
        "strip" => ((460, 72), (620, 88), (820, 104)),
        "scene" => ((360, 200), (520, 280), (760, 380)),
        "viz" => ((280, 90), (460, 140), (760, 220)),
        "cal" => ((236, 220), (280, 252), (350, 316)),
        "weather" => ((230, 96), (300, 150), (390, 176)),
        "bt" => ((230, 76), (300, 120), (380, 164)),
        "script" => ((220, 64), (300, 110), (400, 160)),
        _ => ((200, 100), (300, 140), (400, 200)),
    };
    let (w, h) = [a, b, c][k];
    (w + 4, h + 4)
}

pub fn set_opt(w: &mut Widget, key: &str, val: &str) {
    match key {
        "source" => w.source = val.into(),
        "style" => w.style = val.into(),
        "anim" => w.anim = val.into(),
        "size" => w.size = val.into(),
        "color" => w.color = val.into(),
        "appear" => w.appear = val.into(),
        "frame" => w.frame = !w.frame,
        "label" => w.label = !w.label,
        "seconds" => w.seconds = !w.seconds,
        "date" => w.date = !w.date,
        "soft" => w.soft = !w.soft,
        "on" => w.on = !w.on,
        _ => {}
    }
}

/// меню виджета: всё, что у него настраивается
pub fn widget_menu(w: &Widget) -> Vec<MItem> {
    let id = w.id;
    let pick = |key: &'static str, list: &[(&'static str, &'static str)], cur: &str| -> Vec<MItem> {
        list.iter().map(|(v, n)| MItem::new(n, "", MAct::Widget(id, key, v.to_string())).check(*v == cur)).collect()
    };
    let mut items = vec![];
    match w.kind.as_str() {
        "graph" => {
            items.push(MItem::sub(&crate::tf!("источник: {}", "source: {}", "origem: {}", crate::i18n::tr(name_of(SOURCES, &w.source))), "chart", pick("source", SOURCES, &w.source)));
            items.push(MItem::sub(&crate::tf!("вид: {}", "style: {}", "estilo: {}", crate::i18n::tr(name_of(STYLES, &w.style))), "grid", pick("style", STYLES, &w.style)));
            items.push(MItem::sub(&crate::tf!("анимация: {}", "animation: {}", "animação: {}", crate::i18n::tr(name_of(ANIMS, &w.anim))), "eye", pick("anim", ANIMS, &w.anim)));
        }
        "net" => {
            items.push(MItem::sub(&crate::tf!("вид: {}", "style: {}", "estilo: {}", crate::i18n::tr(name_of(STYLES, &w.style))), "grid", pick("style", STYLES, &w.style)));
            items.push(MItem::sub(&crate::tf!("анимация: {}", "animation: {}", "animação: {}", crate::i18n::tr(name_of(ANIMS, &w.anim))), "eye", pick("anim", ANIMS, &w.anim)));
        }
        "media" | "viz" | "poster" | "strip" => {
            items.push(MItem::sub(&crate::tf!("эквалайзер: {}", "equalizer: {}", "equalizador: {}", crate::i18n::tr(name_of(VIZ_STYLES, &w.style))), "music", pick("style", VIZ_STYLES, &w.style)));
        }
        "scene" => {
            items.push(MItem::sub(&crate::tf!("сцена: {}", "scene: {}", "cena: {}", crate::i18n::tr(name_of(SCENES, &w.style))), "music", pick("style", SCENES, &w.style)));
        }
        "script" => {
            // скрипты — те же, что модули бара: ~/.config/aspire-shell/scripts
            let names: Vec<MItem> = crate::plugins::scripts().into_iter().map(|n| MItem::new(&n, "", MAct::Widget(id, "source", n.clone())).check(n == w.source)).collect();
            if !names.is_empty() {
                items.push(MItem::sub(&crate::tf!("скрипт: {}", "script: {}", "script: {}", if w.source.is_empty() { "—" } else { &w.source }), "term", names));
            }
        }
        "clock" => {
            items.push(MItem::new("секунды", "", MAct::Widget(id, "seconds", String::new())).check(w.seconds));
            items.push(MItem::new("дата", "", MAct::Widget(id, "date", String::new())).check(w.date));
        }
        _ => {}
    }
    items.push(MItem::sub(&crate::tf!("размер: {}", "size: {}", "tamanho: {}", crate::i18n::tr(name_of(SIZES, &w.size))), "max", pick("size", SIZES, &w.size)));
    items.push(MItem::sub(&crate::tf!("цвет: {}", "color: {}", "cor: {}", crate::i18n::tr(name_of(COLORS, &w.color))), "image", pick("color", COLORS, &w.color)));
    items.push(MItem::new("подложка", "", MAct::Widget(id, "frame", String::new())).check(w.frame));
    if matches!(w.kind.as_str(), "graph" | "net" | "media" | "scene") {
        items.push(MItem::new("подпись", "", MAct::Widget(id, "label", String::new())).check(w.label));
    }
    items.push(MItem::sep());
    items.push(MItem::new("спрятать", "eye", MAct::Widget(id, "on", String::new())));
    items.push(MItem::new("убрать совсем", "trash", MAct::WidgetDel(id)).danger());
    items
}

// ── clima y script (#6) ────────────────────────────────────────────────────
/// погода на столе: значок, температура, что за погода и где; средний и большой — ещё дни
fn weather(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let Some(wt) = crate::weather::ready(st) else {
        let msg = crate::weather::status(st, "погода: город — в настройках → службы → сеть");
        ui.cv.icon("cloud", r.x, r.y + 2, 2, t.text_faint);
        ui.wrap(PX, R::new(r.x + 22, r.y, r.w - 22, r.h), &msg, t.text_faint, 3);
        return;
    };
    let (cell, face) = match w.size.as_str() {
        "s" => (4, font::px(32)),
        "l" => (7, font::px(64)),
        _ => (5, font::px(48)),
    };
    ui.cv.icon(crate::weather::icon(wt.code, wt.day), r.x, r.y + 4, cell, c);
    let x = r.x + cell * 7 + 12;
    let tw = ui.cv.text(ui.f, face, x, r.y, &crate::weather::deg(wt.temp), t.text);
    let tx = x + tw + 12;
    ui.text_in(PX, R::new(tx, r.y + 2, r.right() - tx, 18), crate::weather::text(wt.code), t.text_dim);
    ui.cv.text_in(ui.f, PX, R::new(tx, r.y + 22, r.right() - tx, 18), &wt.place, t.text_faint);
    let n = match w.size.as_str() {
        "s" => 0,
        "l" => 5,
        _ => 4,
    }
    .min(wt.days.len());
    if n == 0 {
        return;
    }
    let y = r.bottom() - 54;
    let cw = r.w / n as i32;
    for (i, d) in wt.days.iter().take(n).enumerate() {
        let b = R::new(r.x + i as i32 * cw, y, cw, 54);
        ui.text_center(PX, R::new(b.x, b.y, b.w, 16), crate::weather::day_name(i, d), t.text_dim);
        ui.cv.icon(crate::weather::icon(d.code, true), b.x + b.w / 2 - 7, b.y + 18, 2, c);
        ui.cv.text_center(ui.f, PX, R::new(b.x, b.y + 36, b.w, 16), &format!("{} {}", crate::weather::deg(d.hi), crate::weather::deg(d.lo)), t.text_faint);
    }
}

/// bluetooth на столе (#36): подключённые устройства с зарядом; щелчок — настройки → bluetooth
fn bt(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let s = &st.bt;
    ui.zone(r, Act::BtSettings, Cur::Pointer);
    let on: Vec<&crate::net::BtDev> = s.devices.iter().filter(|d| d.connected).collect();
    let head = if !s.present { "нет адаптера".to_string() } else if !s.powered { crate::i18n::tr("выключен").to_string() } else if on.is_empty() { crate::i18n::tr("ничего не подключено").to_string() } else { crate::tf!("подключено {}", "{} connected", "{} conectados", on.len()) };
    ui.cv.icon("bt", r.x, r.y + 2, 2, if on.is_empty() { t.text_faint } else { c });
    ui.text_in(PX, R::new(r.x + 22, r.y, r.w - 22, 18), &head, t.text_dim);
    let n = match w.size.as_str() {
        "s" => 1,
        "l" => 4,
        _ => 3,
    };
    let mut y = r.y + 26;
    for d in on.into_iter().take(n) {
        if y + 20 > r.bottom() {
            break;
        }
        ui.cv.icon(d.icon7(), r.x, y + 3, 2, c);
        let right = if d.battery.is_some() { 70 } else { 0 };
        ui.text_in(PX, R::new(r.x + 22, y, r.w - 22 - right, 20), &d.name, t.text);
        if let Some(p) = d.battery {
            let col = if p <= 15 { t.warn } else { c };
            ui.cv.battery(r.right() - 66, y + 3, 2, p as f32 / 100.0, t.text_dim, col, t.surface_hi.lerp(t.border, 0.45));
            ui.text_right(PX, R::new(r.right() - 40, y, 40, 20), &format!("{p}%"), t.text_dim);
        }
        y += 26;
    }
}

/// вывод скрипта из ~/.config/aspire-shell/scripts на столе: значок и строки текста (как модуль бара,
/// «\n» в JSON-поле text — новая строка); click — по щелчку
fn script(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let p = st.plugins.shown.get(&format!("x:{}", w.source));
    let Some(p) = p.filter(|p| !p.text.is_empty() || !p.icon.is_empty()) else {
        let msg = if w.source.is_empty() { crate::i18n::tr("скрипт не выбран: настройки виджета → скрипт").to_string() } else { crate::tf!("{}: ждёт вывода", "{}: waiting for output", "{}: aguardando saída", w.source) };
        ui.cv.icon("term", r.x, r.y + 2, 2, t.text_faint);
        ui.wrap(PX, R::new(r.x + 22, r.y, r.w - 22, r.h), &msg, t.text_faint, 3);
        return;
    };
    let (cell, face) = match w.size.as_str() {
        "s" => (2, PX),
        "l" => (4, crate::font::PX24),
        _ => (3, PX),
    };
    let col = if p.color.is_empty() { c } else { crate::plugins::color(&t, &p.color) };
    let icon = !p.icon.is_empty() && crate::gfx::icon7(&p.icon).is_some();
    let x = if icon {
        ui.cv.icon(&p.icon, r.x, r.y + 2, cell, col);
        r.x + cell * 7 + 10
    } else {
        r.x
    };
    let lh = ui.f.line(face) + 4;
    let mut y = r.y;
    for (i, l) in p.text.lines().enumerate() {
        if y + lh > r.bottom() + 4 {
            break;
        }
        ui.cv.text_in(ui.f, face, R::new(x, y, r.right() - x, lh), l, if i == 0 { col } else { t.text_dim });
        y += lh;
    }
    if !p.click.is_empty() {
        ui.zone(r, Act::Plug(p.click.clone()), Cur::Pointer);
    }
}

// ── gráficas ─────────────────────────────────────────────────────────────────
/// график по точкам 0..1 (старые слева). phase 0..1 — доля секунды до следующей точки.
#[allow(clippy::too_many_arguments)]
pub fn graph(ui: &mut Ui, r: R, data: &[f32], style: &str, anim: &str, phase: f32, c: C, mirror_c: Option<(&[f32], C)>) {
    let t = ui.t;
    let col = match style {
        "line" | "dots" => 3,
        "blocks" => 6,
        _ => 4,
    };
    let n = (r.w / col) as usize + 2;
    let pts: Vec<f32> = data.iter().rev().take(n).rev().copied().collect();
    // бегущий график: сдвиг на долю столбца, по 2 px
    let shift = if anim == "scroll" { ((phase * col as f32 / 2.0).floor() as i32) * 2 } else { 0 };
    // рост: свежая точка вырастает ступенями
    let grow = if anim == "rise" { ((phase * 3.0).ceil() / 3.0).min(1.0) } else { 1.0 };
    let cnt = pts.len();
    let base = r.bottom();
    ui.cv.push_clip(r);
    // сетка: редкие точки
    for gy in (r.y..r.bottom()).step_by(8) {
        for gx in (r.x..r.right()).step_by(8) {
            ui.cv.fill(R::new(gx, gy, 1, 1), t.border.fade(0.5));
        }
    }
    let x_of = |i: usize| r.right() - ((cnt - i) as i32) * col - shift + col;
    let val = |i: usize| -> f32 {
        let v = pts[i].clamp(0.0, 1.0);
        if i + 1 == cnt && grow < 1.0 && i > 0 {
            pts[i - 1] + (v - pts[i - 1]) * grow
        } else {
            v
        }
    };
    let mut prev_y: Option<i32> = None;
    for i in 0..cnt {
        let x = x_of(i);
        let v = val(i);
        let newest = i + 1 == cnt;
        let mut cc = c;
        if anim == "flicker" {
            // CRT: свежий столбец вспыхивает, старые тлеют
            let age = (cnt - i) as f32 / cnt as f32;
            cc = c.lerp(t.bg, age * 0.55);
            if newest && (phase * 6.0) as i32 % 2 == 0 {
                cc = t.ember;
            }
        } else if newest {
            cc = c.lerp(WHITE, 0.25);
        }
        let h = (v * r.h as f32).round() as i32;
        match style {
            "line" => {
                let y = base - h.max(1);
                ui.cv.fill(R::new(x, y - 1, col, 2), cc);
                if let Some(py) = prev_y {
                    let (a, b) = (py.min(y), py.max(y));
                    ui.cv.fill(R::new(x, a - 1, 2, b - a + 2), cc);
                }
                // заливка под линией — шахматкой
                for yy in (y + 2..base).step_by(2) {
                    let off = if (yy / 2) % 2 == 0 { 0 } else { 1 };
                    for xx in (x + off..x + col).step_by(2) {
                        ui.cv.fill(R::new(xx, yy, 1, 1), cc.fade(0.35));
                    }
                }
                prev_y = Some(y);
            }
            "dots" => {
                let y = base - h.max(2);
                ui.cv.fill(R::new(x, y, 2, 2), cc);
            }
            "blocks" => {
                let cells = (h / 5).max(if v > 0.01 { 1 } else { 0 });
                for k in 0..cells {
                    let cy = base - (k + 1) * 5;
                    let top = k + 1 == cells;
                    ui.cv.fill(R::new(x, cy + 1, col - 1, 4), if top { cc.lerp(WHITE, 0.2) } else { cc.fade(0.85) });
                }
            }
            "wave" => {
                let mid = r.y + r.h / 2;
                let hh = (h / 2).max(1);
                ui.cv.fill(R::new(x, mid - hh, col - 1, hh * 2), cc.fade(0.85));
                ui.cv.fill(R::new(x, mid - hh, col - 1, 1), cc.lerp(WHITE, 0.3));
            }
            _ => {
                if h > 0 {
                    ui.cv.fill(R::new(x, base - h, col - 1, h), cc.fade(0.8));
                    ui.cv.fill(R::new(x, base - h, col - 1, 2.min(h)), cc.lerp(WHITE, 0.3));
                }
            }
        }
    }
    // вторая серия (сеть: отдача) — контуром поверх
    if let Some((d2, c2)) = mirror_c {
        let p2: Vec<f32> = d2.iter().rev().take(n).rev().copied().collect();
        let cnt2 = p2.len();
        let mut py: Option<i32> = None;
        for (i, val) in p2.iter().enumerate() {
            let x = r.right() - ((cnt2 - i) as i32) * col - shift + col;
            let y = base - (val.clamp(0.0, 1.0) * r.h as f32).round().max(1.0) as i32;
            ui.cv.fill(R::new(x, y - 1, col, 2), c2);
            if let Some(p) = py {
                let (a, b) = (p.min(y), p.max(y));
                ui.cv.fill(R::new(x, a - 1, 2, b - a + 2), c2);
            }
            py = Some(y);
        }
    }
    ui.cv.pop_clip();
    ui.cv.fill(R::new(r.x, r.bottom(), r.w, 1), t.border);
}

fn cover_color(st: &State, fallback: C) -> C {
    let Some(photo) = st.art.get(&st.media.art).and_then(|img| img.as_ref()) else { return fallback };
    let img = &photo.full;
    if img.w <= 0 || img.h <= 0 || img.px.is_empty() {
        return fallback;
    }
    let (mut sum_r, mut sum_g, mut sum_b, mut count) = (0u64, 0u64, 0u64, 0u64);
    let (mut best_score, mut best) = (0.0f32, [0u8; 3]);
    for sy in 0..8 {
        for sx in 0..8 {
            let x = (sx * img.w / 8).min(img.w - 1);
            let y = (sy * img.h / 8).min(img.h - 1);
            let p = img.px[(y * img.w + x) as usize];
            let a = (p >> 24) & 255;
            if a < 24 {
                continue;
            }
            let un = |v: u32| (v * 255 / a).min(255) as u64;
            sum_r += un((p >> 16) & 255);
            sum_g += un((p >> 8) & 255);
            sum_b += un(p & 255);
            count += 1;
            let rgb = [un((p >> 16) & 255) as u8, un((p >> 8) & 255) as u8, un(p & 255) as u8];
            let (low, high) = (*rgb.iter().min().unwrap_or(&0) as f32 / 255.0, *rgb.iter().max().unwrap_or(&0) as f32 / 255.0);
            let score = (high - low) * (0.35 + high * 0.65);
            if score > best_score {
                best_score = score;
                best = rgb;
            }
        }
    }
    if count == 0 {
        fallback
    } else {
        if best_score > 0.08 {
            C::from_f(best[0] as f32 / 255.0, best[1] as f32 / 255.0, best[2] as f32 / 255.0)
        } else {
            C::from_f(sum_r as f32 / count as f32 / 255.0, sum_g as f32 / count as f32 / 255.0, sum_b as f32 / count as f32 / 255.0)
        }
    }
}

fn hue_color(i: i32, n: i32) -> C {
    let h = i as f32 / n.max(1) as f32 * 6.0;
    let x = 1.0 - (h.rem_euclid(2.0) - 1.0).abs();
    match h.floor() as i32 % 6 {
        0 => C::from_f(1.0, x, 0.0),
        1 => C::from_f(x, 1.0, 0.0),
        2 => C::from_f(0.0, 1.0, x),
        3 => C::from_f(0.0, x, 1.0),
        4 => C::from_f(x, 0.0, 1.0),
        _ => C::from_f(1.0, 0.0, x),
    }
}

/// ecualizador de música: doce estilos con color y tamaño de celda compartidos.
pub fn viz(ui: &mut Ui, st: &State, r: R, style: &str, c: C) {
    if r.w <= 0 || r.h <= 0 {
        return;
    }
    let frame = r;
    let reflect = st.set.media_viz_reflect && r.h >= 44 && matches!(style, "bars" | "blocks" | "line" | "dots");
    let r = if reflect { R::new(r.x, r.y, r.w, r.h * 3 / 4) } else { r };
    let t = ui.t;
    let bands = &st.viz;
    let idle = bands.is_empty() || !st.media.playing();
    let color_mode = st.set.media_viz_color.as_str();
    let base = if color_mode == "cover" { cover_color(st, c) } else { c };
    let q = if r.h < 28 { 1 } else { st.set.media_viz_cell.clamp(1, 4) };
    let n = bands.len().max(1).min((r.w / (2 * q)).max(1) as usize) as i32;
    let bw = (r.w / n).max(1);
    let band_index = |i: i32| i as usize * bands.len() / n as usize;
    let value = |i: i32| {
        let ix = band_index(i);
        if idle { 0.04 } else { bands.get(ix).copied().unwrap_or(0.0).clamp(0.0, 1.0) }
    };
    let peak_value = |i: i32| st.viz_peaks.get(band_index(i)).copied().unwrap_or_else(|| value(i)).clamp(0.0, 1.0);
    let color = |i: i32| match color_mode {
        "hue" => hue_color(i, n),
        "mono" => {
            let (r, g, b) = base.rgbf();
            let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            C::from_f(l, l, l)
        }
        _ => base,
    };
    ui.cv.push_clip(frame);
    if style == "ring" {
        let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
        let outer = (r.w.min(r.h) / 2 - 2).max(1) as f32;
        let inner = (outer * 0.48).max(1.0);
        for i in 0..n {
            let v = value(i);
            let col = color(i);
            let angle = std::f32::consts::TAU * i as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
            let radius = inner + (outer - inner) * v;
            let x = cx + (angle.cos() * radius).round() as i32;
            let y = cy + (angle.sin() * radius).round() as i32;
            let dot = (q + 1).min(4);
            ui.cv.fill(R::new(x - dot / 2, y - dot / 2, dot, dot), col.lerp(t.ember, v * 0.65));
            if st.set.media_viz_peaks {
                let peak_radius = inner + (outer - inner) * peak_value(i);
                let px = cx + (angle.cos() * peak_radius).round() as i32;
                let py = cy + (angle.sin() * peak_radius).round() as i32;
                ui.cv.fill(R::new(px - q / 2, py - q / 2, q, q), t.text_hi);
            }
        }
        ui.cv.pop_clip();
        return;
    }
    if style == "city" {
        let columns = (r.w / 6).max(1).min(n);
        let cell = (r.w / columns).max(1);
        let base = r.bottom();
        for i in 0..columns {
            let v = value(i * n / columns);
            let col = color(i * n / columns);
            let h = (((r.h as f32 * (0.25 + 0.72 * v)).round() as i32 / q).max(1) * q).min(r.h);
            let x = r.x + i * cell;
            let top = base - h;
            ui.cv.fill(R::new(x, top, (cell - 1).max(1), h), col.fade(0.75));
            if st.set.media_viz_peaks {
                let ph = ((peak_value(i * n / columns) * r.h as f32).round() as i32 / q).max(1) * q;
                ui.cv.fill(R::new(x, base - ph, (cell - 1).max(1), q.min(r.h)), t.text_hi);
            }
            for wy in (top + 3..base - 2).step_by(5) {
                for wx in (x + 2..x + cell - 1).step_by(4) {
                    let pulse = (v + st.viz_beat * 0.18).clamp(0.0, 1.0);
                    let lit = ((wx + wy + i * 3) % 4) as f32 / 4.0 < pulse;
                    if lit {
                        ui.cv.fill(R::new(wx, wy, 1, 2), t.ember.fade(0.8));
                    }
                }
            }
        }
        ui.cv.pop_clip();
        return;
    }
    for i in 0..n {
        let v = value(i);
        let col = color(i);
        let x = r.x + i * bw;
        let h = (((v * r.h as f32).round() as i32 / q).max(1) * q).min(r.h);
        match style {
            "wave" => {
                let mid = r.y + r.h / 2;
                ui.cv.fill(R::new(x, mid - h / 2, bw - 1, h.max(q)), col);
            }
            "dots" => {
                ui.cv.fill(R::new(x, r.bottom() - h, (bw - 1).max(1), q.max(1)), col);
            }
            "blocks" => {
                let cell_h = 4 * q;
                let cells = (h / cell_h).max(1);
                for k in 0..cells {
                    let top = k + 1 == cells;
                    ui.cv.fill(R::new(x, r.bottom() - (k + 1) * cell_h + q, (bw - 1).max(1), cell_h - q), if top { t.ember } else { col });
                }
            }
            "line" => {
                let y = r.bottom() - h;
                ui.cv.fill(R::new(x, y, bw, q.max(1)), col);
            }
            "scope" => {
                let mid = r.y + r.h / 2;
                let half = (h / 2 / q).max(1) * q;
                ui.cv.fill(R::new(x, mid - half, (bw - 1).max(1), half), col.lerp(t.ember, v * 0.5));
                ui.cv.fill(R::new(x, mid + q, (bw - 1).max(1), half), col);
            }
            "flame" => {
                let cell_h = 3 * q;
                let cells = (h / cell_h).max(1);
                for k in 0..cells {
                    let heat = 1.0 - k as f32 / cells.max(1) as f32;
                    let flicker = ((i * 13 + k * 7) % 5) as f32 * 0.035;
                    let flame = col.lerp(t.ember, (heat + flicker).min(1.0));
                    ui.cv.fill(R::new(x, r.bottom() - (k + 1) * cell_h, (bw - 1).max(1), cell_h - q), flame);
                }
            }
            "fall" => {
                let cell_h = 3 * q;
                let cells = (h / cell_h).max(1);
                for k in 0..cells {
                    let cool = k as f32 / cells.max(1) as f32;
                    let tone = col.lerp(t.ember, 0.2 + cool * 0.65);
                    ui.cv.fill(R::new(x, r.bottom() - (k + 1) * cell_h, (bw - 1).max(1), cell_h - q), tone);
                }
            }
            "stars" => {
                let y = r.bottom() - h;
                ui.cv.fill(R::new(x + (bw - q) / 2, y, q, (r.bottom() - y).max(q)), col.fade(0.55));
                ui.cv.fill(R::new(x, y, (bw - 1).max(1), q), col.lerp(t.ember, v * 0.7));
                if bw >= 5 * q {
                    ui.cv.fill(R::new(x + bw / 2, y - 2 * q, q, 6 * q), t.ember);
                    ui.cv.fill(R::new(x + bw / 2 - 2 * q, y, 5 * q, q), t.ember);
                }
            }
            "rain" => {
                let phase = (i * 7 + (v * r.h as f32).round() as i32).rem_euclid(r.h.max(1));
                let drop_h = h.max(3 * q);
                let head_y = r.y + phase;
                let tail_y = (head_y - drop_h).max(r.y);
                ui.cv.fill(R::new(x, tail_y, (bw - 1).max(1), (head_y - tail_y).max(q)), col.fade(0.42));
                ui.cv.fill(R::new(x, head_y.min(r.bottom() - q), (bw - 1).max(1), q.max(1)), t.ember);
            }
            _ => {
                ui.cv.fill(R::new(x, r.bottom() - h, (bw - 1).max(1), h), col);
                ui.cv.fill(R::new(x, r.bottom() - h, (bw - 1).max(1), q.min(h)), t.ember);
            }
        }
        if st.set.media_viz_peaks && !matches!(style, "rain" | "stars") {
            let ph = ((peak_value(i) * r.h as f32).round() as i32 / q).max(1) * q;
            if ph > h {
                ui.cv.fill(R::new(x, r.bottom() - ph, (bw - 1).max(1), q.min(r.h)), t.text_hi);
            }
        }
    }
    if reflect {
        let floor = r.bottom();
        let height = frame.bottom() - floor;
        for i in 0..n {
            let v = value(i);
            let col = color(i);
            let x = r.x + i * bw;
            let h = ((v * r.h as f32).round() as i32 / q).max(1) * q;
            let mirrored = h.min(height);
            for y in (0..mirrored).step_by(q as usize) {
                let fade = 0.48 * (1.0 - y as f32 / mirrored.max(1) as f32);
                ui.cv.fill(R::new(x, floor + y, (bw - 1).max(1), (mirrored - y).min(q)), col.fade(fade));
            }
        }
    }
    if st.set.media_viz_sparks && !idle && st.viz_beat > 0.12 && frame.h >= 28 && st.set.anim() {
        let phase = st.started.elapsed().as_millis() as u32 / 90;
        for i in 0..n {
            let mut hash = (i as u32).wrapping_mul(0x9e37_79b1) ^ phase.wrapping_mul(0x85eb_ca77);
            hash ^= hash >> 15;
            hash = hash.wrapping_mul(0x2c1b_3c6d);
            if hash & 3 != 0 || value(i) < 0.16 || st.viz_beat < 0.45 {
                continue;
            }
            let x = r.x + i * bw + ((hash >> 8) as i32).rem_euclid(bw.max(1));
            let y = r.bottom() - (value(i) * r.h as f32 * 0.72) as i32 - ((hash >> 16) % 7) as i32;
            if y >= frame.y && y < r.bottom() {
                ui.cv.fill(R::new(x, y, q, q), color(i).lerp(t.text_hi, 0.45 + st.viz_beat * 0.45));
            }
        }
        ui.anim = true;
    }
    ui.cv.pop_clip();
}

fn panel(ui: &mut Ui, w: &Widget, r: R) {
    let t = ui.t;
    let prev = ui.cv.style;
    if w.soft {
        ui.cv.style = Style::PLAIN;
    }
    if w.frame {
        ui.cv.pxbox(r, &BoxStyle::new(t.glass_bg(), t.red).shadow(4));
    }
    ui.cv.style = prev;
}

/// средняя яркость обоев (0..1) под прямоугольником r монитора ow×oh. Картинка обоев ложится на
/// монитор «как обложка» (wall::cover) — тем же пересчётом; берётся сетка ~48×24 точек
pub fn wall_luma(img: &crate::gfx::Img, ow: i32, oh: i32, r: R) -> Option<f32> {
    if img.w <= 0 || img.h <= 0 || r.w <= 0 || r.h <= 0 {
        return None;
    }
    let k = (ow as f32 / img.w as f32).max(oh as f32 / img.h as f32);
    let (offx, offy) = ((ow as f32 - img.w as f32 * k) / 2.0, (oh as f32 - img.h as f32 * k) / 2.0);
    let (sx, sy) = ((r.w / 48).max(1), (r.h / 24).max(1));
    let (mut sum, mut n) = (0.0f32, 0u32);
    for y in (r.y..r.bottom()).step_by(sy as usize) {
        for x in (r.x..r.right()).step_by(sx as usize) {
            let ix = (((x as f32 - offx) / k) as i32).clamp(0, img.w - 1);
            let iy = (((y as f32 - offy) / k) as i32).clamp(0, img.h - 1);
            let p = img.px[(iy * img.w + ix) as usize];
            let (rr, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
            sum += (0.299 * rr as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
            n += 1;
        }
    }
    (n > 0).then(|| sum / n as f32)
}

/// виджет прямо на обоях: тема под их яркость (светлая — тёмный текст) и тень у букв в
/// противоположный тон. Решает замер App::widget_contrast; с подложкой — тема шелла как есть
pub fn draw(ui: &mut Ui, st: &State, id: u32, sw: i32, sh: i32) {
    let Some(w) = st.set.widgets.iter().find(|x| x.id == id) else { return };
    let (saved, bright) = (ui.t, st.widget_bg.get(&id).copied().filter(|_| !w.frame && st.set.widget_contrast));
    if let Some(light) = bright {
        let s = &st.set;
        if light != saved.light {
            ui.t = Theme::new(s.accent_rgb(), s.tint, s.glass, s.lift, s.inner, light);
        }
        ui.cv.text_shade = Some(if light { C(0xffffffff).alpha(0.55) } else { C(0xff000000).alpha(0.6) });
    }
    draw_widget(ui, st, w, sw, sh);
    ui.t = saved;
    ui.cv.text_shade = None;
}

fn draw_widget(ui: &mut Ui, st: &State, w: &Widget, sw: i32, sh: i32) {
    let id = w.id;
    let t = ui.t;
    let r = R::new(0, 0, sw - 4, sh - 4);
    let c = color(&t, &w.color);
    let phase = st.sys_phase();
    match w.kind.as_str() {
        "clock" => {
            panel(ui, w, r);
            let tm = local_now();
            let big = match w.size.as_str() {
                "s" => 48,
                "l" => 96,
                _ => 64,
            };
            let face = font::px(big);
            let pad = if w.frame { 14 } else { 4 };
            let mut x = pad;
            let y = pad;
            x += ui.text(face, x, y, &format!("{:02}", tm.hour), t.text);
            let colon = if w.seconds && tm.sec % 2 == 1 { t.dim } else { c };
            x += ui.text(face, x, y, ":", colon);
            ui.text(face, x, y, &format!("{:02}", tm.min), t.text);
            let mut yy = y + ui.f.line(face) + 6;
            if w.date {
                let s = aspire_px::i18n::long_date(crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]), tm.day as u32, (tm.mon - 1) as usize, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]));
                ui.text(PX, pad, yy, &s, t.text_dim);
                yy += 24;
            }
            if w.seconds {
                // секунды: 12 клеток по 5 секунд
                let cw = ((r.w - 2 * pad) / 12 - 2).clamp(6, 22);
                for i in 0..12 {
                    let on = i < (tm.sec / 5) as i32 + 1;
                    ui.cv.fill(R::new(pad + i * (cw + 2), yy, cw, 4), if on { c } else { t.border.fade(0.7) });
                }
            }
        }
        "graph" => {
            panel(ui, w, r);
            let (ser, full) = st.sys.series(&w.source);
            let data: Vec<f32> = ser.tail(160).iter().map(|v| v / full).collect();
            let (label, val) = match w.source.as_str() {
                "ram" => ("память", crate::tf!("{:.0}%  {:.1}/{:.0} ГБ", "{:.0}%  {:.1}/{:.0} GB", "{:.0}%  {:.1}/{:.0} GB", st.sys.mem * 100.0, st.sys.mem_used, st.sys.mem_total)),
                "temp" => ("температура", format!("{:.0}°C", st.sys.temp)),
                "gpu" if st.sys.gpu_sleep => ("видеокарта", "сон".into()),
                "gpu" => {
                    let mut metrics = Vec::new();
                    if st.sys.gpu_temp > 0.0 { metrics.push(format!("{:.0}°C", st.sys.gpu_temp)); }
                    if st.sys.gpu_load_available { metrics.push(format!("{:.0}%", st.sys.gpu_load * 100.0)); }
                    ("видеокарта", if metrics.is_empty() { "—".into() } else { metrics.join("  ") })
                }
                _ => ("процессор", format!("{:.0}%", st.sys.cpu * 100.0)),
            };
            let pad = if w.frame { 10 } else { 2 };
            let mut gy = pad;
            if w.label {
                ui.cv.icon(match w.source.as_str() {
                    "ram" => "ram",
                    "temp" | "gpu" => "temp",
                    _ => "cpu",
                }, pad, pad + 1, 2, c);
                ui.text_in(PX, R::new(pad + 20, pad, r.w / 2, 18), label, t.text_dim);
                ui.text_right(PX, R::new(pad, pad, r.w - 2 * pad, 18), &val, t.text);
                gy += 24;
            }
            let graph_rect = R::new(pad, gy, r.w - 2 * pad, r.h - gy - pad);
            if w.source == "gpu" && st.sys.gpu_temp <= 0.0 {
                ui.text_in(PX, graph_rect, &crate::tf!("temperatura no disponible", "temperature unavailable", "temperatura indisponível"), t.text_faint);
            } else {
                graph(ui, graph_rect, &data, &w.style, &w.anim, phase, c, None);
            }
            if w.anim != "none" {
                ui.anim = false;
            }
        }
        "net" => {
            panel(ui, w, r);
            let full = st.sys.h_rx.max().max(st.sys.h_tx.max()).max(64.0 * 1024.0);
            let rx: Vec<f32> = st.sys.h_rx.tail(160).iter().map(|v| v / full).collect();
            let tx: Vec<f32> = st.sys.h_tx.tail(160).iter().map(|v| v / full).collect();
            let pad = if w.frame { 10 } else { 2 };
            let mut gy = pad;
            if w.label {
                ui.cv.icon("net", pad, pad + 1, 2, c);
                let s = crate::tf!("↓{}/с", "↓{}/s", "↓{}/s", crate::sys::rate(st.sys.rx));
                let s2 = crate::tf!("↑{}/с", "↑{}/s", "↑{}/s", crate::sys::rate(st.sys.tx));
                let w1 = ui.text_in(PX, R::new(pad + 20, pad, 120, 18), &s, c);
                ui.text_in(PX, R::new(pad + 32 + w1, pad, 120, 18), &s2, t.text_dim);
                ui.text_right(PX, R::new(pad, pad, r.w - 2 * pad, 18), &st.sys.iface, t.text_faint);
                gy += 24;
            }
            graph(ui, R::new(pad, gy, r.w - 2 * pad, r.h - gy - pad), &rx, &w.style, &w.anim, phase, c, Some((&tx, t.text_dim)));
        }
        "media" => {
            panel(ui, w, r);
            media_card(ui, st, R::new(10, 10, r.w - 20, r.h - 20), &w.style, c, w.label, true);
        }
        "poster" => {
            panel(ui, w, r);
            media_poster(ui, st, w, R::new(8, 8, r.w - 16, r.h - 16), c);
        }
        "strip" => {
            panel(ui, w, r);
            media_strip(ui, st, w, R::new(8, 8, r.w - 16, r.h - 16), c);
        }
        "scene" => {
            panel(ui, w, r);
            music_scene(ui, st, w, R::new(8, 8, r.w - 16, r.h - 16), c);
        }
        "viz" => {
            panel(ui, w, r);
            let pad = if w.frame { 12 } else { 2 };
            let mut y = pad;
            if w.label {
                ui.cv.icon("music", pad, pad + 1, 2, c);
                ui.text_in(PX, R::new(pad + 22, pad, r.w - 2 * pad - 22, 18), &crate::tf!("спектр", "spectrum", "espectro"), t.text_dim);
                y += 24;
            }
            viz(ui, st, R::new(pad, y, r.w - 2 * pad, r.h - y - pad), &w.style, c);
        }
        "cal" => {
            panel(ui, w, r);
            let pad = if w.frame { 12 } else { 2 };
            calendar(ui, st, R::new(pad, pad, r.w - 2 * pad, r.h - 2 * pad), 0, c, false);
        }
        "weather" | "script" | "bt" => {
            panel(ui, w, r);
            let pad = if w.frame { 12 } else { 4 };
            let f = match w.kind.as_str() {
                "weather" => weather,
                "bt" => bt,
                _ => script,
            };
            f(ui, st, w, R::new(pad, pad, r.w - 2 * pad, r.h - 2 * pad), c);
        }
        _ => {}
    }

    // patrón de aparición: revelado progresivo del widget al salir del estado inicial
    let reveal = match w.appear.as_str() {
        "circle" => aspire_px::gfx::Reveal::Fade,
        "doors" => aspire_px::gfx::Reveal::Wipe,
        "rain" => aspire_px::gfx::Reveal::Scan,
        "diamonds" => aspire_px::gfx::Reveal::Blocks,
        "spiral" => aspire_px::gfx::Reveal::Noise,
        _ => aspire_px::gfx::Reveal::Off,
    };
    if reveal != aspire_px::gfx::Reveal::Off {
        let k = st.sys_phase();
        ui.cv.dissolve_rect_as(r, k, 6, reveal, 2);
    }

    // режим расстановки: рамка, весь виджет — ручка; ПКМ — настройки
    if st.editing {
        ui.cv.fill(r, t.red.fade(0.08));
        ui.cv.outline(r, t.red, 2);
        let tag = R::new(r.x + 2, r.y + 2, 120, 22);
        ui.cv.fill(tag, t.red);
        ui.text_in(PX, R::new(tag.x + 6, tag.y, tag.w, tag.h), name_of(KINDS, &w.kind), t.on_accent);
        ui.zone(r, Act::WDrag(id), Cur::Grab);
        ui.button(R::new(r.right() - 28, r.y + 4, 24, 22), "", "gear", Tone::Primary, false, true, Act::WMenu(id));
    }
}

/// карточка музыки: обложка, трек, полоса, кнопки, эквалайзер
/// плеер: обложка (show_art; без неё строки начинаются от края), название, исполнитель, кнопки,
/// полоса позиции и под ними эквалайзер стилем style ("off" — без него)
#[allow(clippy::too_many_arguments)]
pub fn media_card(ui: &mut Ui, st: &State, r: R, style: &str, c: C, label: bool, show_art: bool) {
    let t = ui.t;
    let m = &st.media;
    let c = cover_color(st, c);
    if m.title.is_empty() {
        ui.cv.icon("music", r.x, r.y + 2, 2, t.text_faint);
        ui.text_in(PX, R::new(r.x + 22, r.y, r.w, 18), "тишина — ничего не играет", t.text_faint);
        if style != "off" {
            viz(ui, st, R::new(r.x, r.bottom() - 24, r.w, 24), style, t.border);
        }
        return;
    }
    let art = st.art.get(&m.art).cloned().flatten();
    let side = (r.h - 30).clamp(32, 64);
    let mut x = r.x;
    if show_art {
        let a = R::new(r.x, r.y, side, side);
        match &art {
            Some(photo) => {
                draw_cover(ui, st, photo, a);
                ui.cv.outline(a, t.border, 1);
            }
            None => {
                ui.cv.pxbox(a, &BoxStyle::new(t.surface, t.border));
                ui.cv.icon_in("music", a, 3, t.dim);
            }
        }
        x += side + 10;
    }
    let tw = r.right() - x;
    ui.text_in(PX, R::new(x, r.y, tw, 18), &m.title, t.text);
    if label || !m.artist.is_empty() {
        ui.text_in(PX, R::new(x, r.y + 20, tw, 18), if m.artist.is_empty() { &m.player } else { &m.artist }, t.text_dim);
    }
    // кнопки
    let by = r.y + side - 22;
    ui.button(R::new(x, by, 26, 22), "", "prev", Tone::Ghost, false, true, Act::MediaPrev);
    ui.button(R::new(x + 30, by, 30, 22), "", if m.playing() { "pause" } else { "play" }, Tone::Primary, false, true, Act::MediaPlay);
    ui.button(R::new(x + 64, by, 26, 22), "", "next", Tone::Ghost, false, true, Act::MediaNext);
    // полоса позиции: щёлкнуть или потянуть — перемотка (пока тянут, бегунок там, где курсор)
    if m.length > 0.0 {
        let px0 = x + 100;
        let pw = r.right() - px0;
        if pw > 40 {
            let k = st.seek.unwrap_or((m.now_pos() / m.length) as f32).clamp(0.0, 1.0);
            let zr = R::new(px0, by, pw, 22);
            let hov = ui.hover(zr) || st.seek.is_some();
            ui.cv.fill(R::new(px0, by + 10, pw, 2), if hov { t.text_faint } else { t.border });
            ui.cv.fill(R::new(px0, by + 10, (pw as f32 * k) as i32, 2), c);
            ui.cv.fill(R::new(px0 + (pw as f32 * k) as i32 - 2, by + if hov { 7 } else { 8 }, 4, if hov { 8 } else { 6 }), t.ember);
            ui.zone(zr, Act::MediaSeek, Cur::Pointer);
            if m.playing() {
                ui.anim = false;
            }
        }
    }
    let vy = r.y + side + 6;
    if style != "off" && r.bottom() - vy >= 8 {
        viz(ui, st, R::new(r.x, vy, r.w, r.bottom() - vy), style, c);
    }
}

fn cover_sample(photo: &aspire_px::photo::Photo, r: R, u: f32, v: f32) -> u32 {
    let img = &photo.full;
    let scale = (r.w as f32 / img.w.max(1) as f32).max(r.h as f32 / img.h.max(1) as f32);
    let sw = r.w as f32 / scale;
    let sh = r.h as f32 / scale;
    let x = (((img.w as f32 - sw) / 2.0) + u.clamp(0.0, 1.0) * sw).clamp(0.0, (img.w - 1).max(0) as f32) as i32;
    let y = (((img.h as f32 - sh) / 2.0) + v.clamp(0.0, 1.0) * sh).clamp(0.0, (img.h - 1).max(0) as f32) as i32;
    img.px.get((y * img.w + x) as usize).copied().unwrap_or(0xff202030) | 0xff00_0000
}

fn draw_cover(ui: &mut Ui, st: &State, photo: &std::rc::Rc<aspire_px::photo::Photo>, r: R) {
    draw_cover_mode(ui, st, photo, r, &st.set.media_cover);
}

fn draw_cover_mode(ui: &mut Ui, st: &State, photo: &std::rc::Rc<aspire_px::photo::Photo>, r: R, mode: &str) {
    if photo.full.w <= 0 || photo.full.h <= 0 || r.w <= 0 || r.h <= 0 {
        return;
    }
    match mode {
        "cubes" => {
            let (cols, rows) = (9, 9);
            let (cw, ch) = ((r.w / cols).max(1), (r.h / rows).max(1));
            ui.cv.push_clip(r);
            for gy in 0..rows {
                for gx in 0..cols {
                    let u = (gx as f32 + 0.5) / cols as f32;
                    let v = (gy as f32 + 0.5) / rows as f32;
                    let color = C(cover_sample(photo, r, u, v));
                    let light = ((gx * 7 + gy * 11) % 5) as f32 * 0.025 + 0.035;
                    let tile = R::new(r.x + gx * cw + 1, r.y + gy * ch + 1, (cw - 2).max(1), (ch - 2).max(1));
                    ui.cv.fill(tile, color.lerp(ui.t.text_hi, light));
                }
            }
            ui.cv.pop_clip();
        }
        "disc" => draw_disc(ui, photo, r),
        "vinyl" => {
            let t = ui.t;
            let side = r.w.min(r.h);
            let radius = (side / 2 - 2).max(1) as f32;
            let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
            let spin = if st.media.playing() && st.set.anim() { st.media.now_pos() as f32 * 0.9 } else { 0.25 };
            ui.cv.push_clip(r);
            for ring in [1.0, 0.96, 0.88, 0.78, 0.68, 0.58, 0.48] {
                let rr = radius * ring;
                for i in 0..128 {
                    let a = std::f32::consts::TAU * i as f32 / 128.0 + spin;
                    let x = cx + (a.cos() * rr).round() as i32;
                    let y = cy + (a.sin() * rr).round() as i32;
                    let col = if ring == 1.0 { t.ember } else if (i / 8) % 2 == 0 { t.surface_hi } else { t.border };
                    ui.cv.fill(R::new(x, y, 2, 2), col);
                }
            }
            let label = R::new(cx - side / 4, cy - side / 4, side / 2, side / 2);
            draw_disc(ui, photo, label);
            let marker = radius * 0.93;
            let mx = cx + (spin.cos() * marker).round() as i32;
            let my = cy + (spin.sin() * marker).round() as i32;
            ui.cv.fill(R::new(mx - 2, my - 2, 4, 4), t.ember);
            ui.cv.pop_clip();
        }
        _ => ui.cv.photo(photo, r),
    }
}

fn draw_disc(ui: &mut Ui, photo: &std::rc::Rc<aspire_px::photo::Photo>, r: R) {
    let (cols, rows) = (24, 24);
    let (cw, ch) = ((r.w / cols).max(1), (r.h / rows).max(1));
    ui.cv.push_clip(r);
    for gy in 0..rows {
        for gx in 0..cols {
            let u = (gx as f32 + 0.5) / cols as f32;
            let v = (gy as f32 + 0.5) / rows as f32;
            if (u * 2.0 - 1.0).powi(2) + (v * 2.0 - 1.0).powi(2) <= 1.0 {
                ui.cv.fill(R::new(r.x + gx * cw, r.y + gy * ch, cw, ch), C(cover_sample(photo, r, u, v)));
            }
        }
    }
    ui.cv.pop_clip();
}

pub fn cover_image(ui: &mut Ui, st: &State, photo: &std::rc::Rc<aspire_px::photo::Photo>, r: R) {
    draw_cover(ui, st, photo, r);
}

fn media_poster(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let c = cover_color(st, c);
    let side = (r.h - 70).min(r.w - 24).max(64);
    let cover = R::new(r.x + (r.w - side) / 2, r.y, side, side);
    if let Some(photo) = st.art.get(&st.media.art).and_then(|photo| photo.as_ref()) {
        cover_image(ui, st, photo, cover);
    } else {
        ui.cv.fill(cover, t.surface);
        viz(ui, st, R::new(cover.x + 5, cover.y + 5, cover.w - 10, cover.h - 10), "ring", c);
        ui.cv.icon("music", cover.x + cover.w / 2 - 7, cover.y + cover.h / 2 - 7, 2, t.ember);
    }
    let title = if st.media.title.is_empty() { crate::tf!("тишина — ничего не играет", "nothing is playing", "no hay nada reproduciéndose") } else { st.media.title.clone() };
    ui.text_center(PX, R::new(r.x + 8, cover.bottom() + 6, r.w - 16, 20), &title, t.text_hi);
    if w.label {
        ui.text_center(PX, R::new(r.x + 8, cover.bottom() + 26, r.w - 16, 18), &st.media.artist, t.text_dim);
    }
    if r.bottom() - (cover.bottom() + 48) > 10 && st.set.media_viz != "off" {
        viz(ui, st, R::new(r.x + 12, cover.bottom() + 48, r.w - 24, r.bottom() - cover.bottom() - 52), st.set.media_viz.as_str(), c);
    }
}

fn media_strip(ui: &mut Ui, st: &State, _w: &Widget, r: R, c: C) {
    let t = ui.t;
    let c = cover_color(st, c);
    let side = (r.h - 8).clamp(32, 64).min(r.w);
    let cover = R::new(r.x, r.y + (r.h - side) / 2, side, side);
    if let Some(photo) = st.art.get(&st.media.art).and_then(|photo| photo.as_ref()) {
        cover_image(ui, st, photo, cover);
    } else {
        ui.cv.fill(cover, t.surface);
        ui.cv.icon_in("music", cover, 2, t.text_faint);
    }
    let buttons_w = 82;
    let visual_w = if st.set.media_viz == "off" { 0 } else { 42 };
    let text_x = cover.right() + 10;
    let controls_x = r.right() - buttons_w;
    let text_w = (controls_x - visual_w - text_x - 8).max(8);
    let title = if st.media.title.is_empty() { crate::tf!("тишина — ничего не играет", "nothing is playing", "no hay nada reproduciéndose") } else { st.media.title.clone() };
    ui.text_in(PX, R::new(text_x, r.y + 10, text_w, 20), &title, t.text_hi);
    if !st.media.artist.is_empty() {
        ui.text_in(PX, R::new(text_x, r.y + 32, text_w, 18), &st.media.artist, t.text_dim);
    }
    if visual_w > 0 {
        viz(ui, st, R::new(controls_x - visual_w - 4, r.y + 8, visual_w, r.h - 16), st.set.media_viz.as_str(), c);
    }
    ui.button(R::new(controls_x, r.y + (r.h - 24) / 2, 24, 24), "", "prev", Tone::Ghost, false, true, Act::MediaPrev);
    ui.button(R::new(controls_x + 28, r.y + (r.h - 24) / 2, 26, 24), "", if st.media.playing() { "pause" } else { "play" }, Tone::Primary, false, true, Act::MediaPlay);
    ui.button(R::new(controls_x + 58, r.y + (r.h - 24) / 2, 24, 24), "", "next", Tone::Ghost, false, true, Act::MediaNext);
    if st.media.length > 0.0 {
        let progress = (st.media.now_pos() / st.media.length).clamp(0.0, 1.0) as f32;
        ui.cv.fill(R::new(text_x, r.bottom() - 5, (controls_x - text_x - 8).max(1), 2), t.border);
        ui.cv.fill(R::new(text_x, r.bottom() - 5, ((controls_x - text_x - 8) as f32 * progress) as i32, 2), c);
    }
}

fn stage_scene(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let m = &st.media;
    let c = cover_color(st, c);
    let side = (r.h - 42).min(r.w / 3).clamp(64, 144);
    let cover = R::new(r.x, r.y, side, side);
    match st.art.get(&m.art).cloned().flatten() {
        Some(photo) => draw_cover_mode(ui, st, &photo, cover, "cubes"),
        None => {
            ui.cv.fill(cover, t.surface);
            ui.cv.outline(cover, t.border, 1);
            viz(ui, st, R::new(cover.x + 5, cover.y + 5, cover.w - 10, cover.h - 10), "ring", c);
            ui.cv.icon("music", cover.x + cover.w / 2 - 7, cover.y + cover.h / 2 - 7, 2, t.ember);
        }
    }
    let x = cover.right() + 14;
    let width = r.right() - x;
    ui.text_in(PX, R::new(x, r.y + 4, width, 22), if m.title.is_empty() { "Aspire Music" } else { &m.title }, t.text_hi);
    ui.text_in(PX, R::new(x, r.y + 28, width, 18), if m.artist.is_empty() { &m.player } else { &m.artist }, t.text_dim);
    let visualizer = if st.set.media_viz == "off" { "wave" } else { st.set.media_viz.as_str() };
    let viz_y = r.y + 54;
    let controls_y = r.bottom() - 34;
    if controls_y - viz_y > 20 {
        viz(ui, st, R::new(x, viz_y, width, controls_y - viz_y - 4), visualizer, c);
    }
    ui.button(R::new(x, controls_y, 26, 22), "", "prev", Tone::Ghost, false, true, Act::MediaPrev);
    ui.button(R::new(x + 30, controls_y, 30, 22), "", if m.playing() { "pause" } else { "play" }, Tone::Primary, false, true, Act::MediaPlay);
    ui.button(R::new(x + 64, controls_y, 26, 22), "", "next", Tone::Ghost, false, true, Act::MediaNext);
    if m.length > 0.0 {
        let progress = R::new(x + 100, controls_y, (width - 100).max(1), 22);
        let ratio = st.seek.unwrap_or((m.now_pos() / m.length) as f32).clamp(0.0, 1.0);
        ui.cv.fill(R::new(progress.x, controls_y + 10, progress.w, 2), t.border);
        ui.cv.fill(R::new(progress.x, controls_y + 10, (progress.w as f32 * ratio) as i32, 2), c);
        ui.cv.fill(R::new(progress.x + (progress.w as f32 * ratio) as i32 - 2, controls_y + 8, 4, 6), t.ember);
        ui.zone(progress, Act::MediaSeek, Cur::Pointer);
    }
    if w.label && width > 0 && !m.title.is_empty() {
        ui.text_in(PX, R::new(cover.x, cover.bottom() + 5, r.w, 18), &m.player, t.text_faint);
    }
}

fn music_scene(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let c = cover_color(st, c);
    match w.style.as_str() {
        "stage" => stage_scene(ui, st, w, r, c),
        "city" => media_card(ui, st, r, "city", c, w.label, true),
        "karaoke" => {
            if let Some(photo) = st.art.get(&st.media.art).and_then(|photo| photo.as_ref()) {
                ui.cv.photo(photo, r);
                ui.cv.fill(r, t.panel.alpha(0.82));
            } else {
                ui.cv.fill(r, t.surface);
            }
            let lyric_i = st.lyrics.now(st.media.now_pos()).or_else(|| (!st.lyrics.lines.is_empty()).then_some(0));
            let lyric = lyric_i.and_then(|i| st.lyrics.lines.get(i));
            let next = lyric_i.and_then(|i| st.lyrics.lines.get(i + 1));
            let primary = lyric.map(|line| line.text.as_str()).filter(|text| !text.is_empty()).unwrap_or(&st.media.title);
            ui.wrap(PX, R::new(r.x + 14, r.y + r.h / 4, r.w - 28, r.h / 3), primary, t.text_hi, 3);
            if let Some(line) = next {
                ui.text_center(PX, R::new(r.x + 10, r.y + r.h * 2 / 3, r.w - 20, 22), &line.text, t.ember);
            } else {
                ui.text_center(PX, R::new(r.x + 10, r.y + r.h * 2 / 3, r.w - 20, 22), &st.media.artist, t.text_dim);
            }
            viz(ui, st, R::new(r.x + 10, r.bottom() - 24, r.w - 20, 18), "wave", c);
        }
        "turntable" => {
            let disc = (r.h - 84).min(r.w / 2).max(64);
            let c = cover_color(st, c);
            let cx = r.x + r.w / 2;
            let cy = r.y + disc / 2;
            let radius = (disc / 2 - 3).max(1) as f32;
            let spin = if st.media.playing() && st.set.anim() { st.media.now_pos() as f32 * 1.5 } else { 0.6 };
            for ring in [0.55, 0.72, 0.88, 1.0] {
                let rr = radius * ring;
                for i in 0..96 {
                    let a = std::f32::consts::TAU * i as f32 / 96.0 + spin;
                    let x = cx + (a.cos() * rr).round() as i32;
                    let y = cy + (a.sin() * rr).round() as i32;
                    ui.cv.fill(R::new(x, y, 2, 2), if ring == 1.0 { t.ember } else { t.border });
                }
            }
            let ratio = if st.media.length > 0.0 { (st.media.now_pos() / st.media.length).clamp(0.0, 1.0) as f32 } else { 0.3 };
            let base = (cx + radius as i32 + 8, cy - radius as i32 / 2);
            let arm_angle = 2.2 + ratio * 0.45;
            let arm_len = radius * 0.9;
            let tip = (cx + (arm_angle.cos() * arm_len) as i32, cy + (arm_angle.sin() * arm_len) as i32);
            for step in 0..=48 {
                let f = step as f32 / 48.0;
                let x = base.0 + ((tip.0 - base.0) as f32 * f) as i32;
                let y = base.1 + ((tip.1 - base.1) as f32 * f) as i32;
                ui.cv.fill(R::new(x, y, 2, 2), if step % 4 == 0 { t.text_hi } else { t.text_dim });
            }
            ui.cv.fill(R::new(base.0 - 4, base.1 - 4, 8, 8), t.border);
            ui.cv.fill(R::new(tip.0 - 2, tip.1 - 2, 5, 5), t.ember);
            let cover = R::new(cx - disc / 6, cy - disc / 6, disc / 3, disc / 3);
            if let Some(photo) = st.art.get(&st.media.art).and_then(|photo| photo.as_ref()) {
                draw_cover(ui, st, photo, cover);
            } else {
                ui.cv.pxbox(cover, &BoxStyle::new(t.red, t.ember));
                ui.cv.icon_in("music", cover, 2, t.on_accent);
            }
            ui.cv.fill(R::new(cx - 2, cy - 2, 4, 4), t.text_hi);
            ui.text_center(PX, R::new(r.x + 8, r.y + disc + 2, r.w - 16, 18), &st.media.title, t.text);
            if w.label {
                ui.text_center(PX, R::new(r.x + 8, r.y + disc + 18, r.w - 16, 16), &st.media.artist, t.text_dim);
            }
            let controls = r.y + disc + 36;
            ui.button(R::new(cx - 43, controls, 26, 22), "", "prev", Tone::Ghost, false, true, Act::MediaPrev);
            ui.button(R::new(cx - 13, controls, 26, 22), "", if st.media.playing() { "pause" } else { "play" }, Tone::Primary, false, true, Act::MediaPlay);
            ui.button(R::new(cx + 17, controls, 26, 22), "", "next", Tone::Ghost, false, true, Act::MediaNext);
            viz(ui, st, R::new(r.x + 12, r.bottom() - 22, r.w - 24, 16), "ring", c);
        }
        _ => media_card(ui, st, r, "bars", c, w.label, true),
    }
}

/// месяц сеткой: сегодня — в акценте, выходные — тусклее
pub fn calendar(ui: &mut Ui, _st: &State, r: R, month_shift: i32, c: C, nav: bool) {
    let t = ui.t;
    let now = local_now();
    let mut y = now.year;
    let mut m = now.mon as i32 - 1 + month_shift;
    y += m.div_euclid(12);
    m = m.rem_euclid(12);
    let title = format!("{} {}", crate::i18n::tr(RU_MON_NOM[m as usize]), y);
    let head = R::new(r.x, r.y, r.w, 22);
    if nav {
        ui.button(R::new(head.x, head.y, 24, 22), "", "left", Tone::Ghost, false, true, Act::CalMonth(-1));
        ui.button(R::new(head.right() - 24, head.y, 24, 22), "", "right", Tone::Ghost, false, true, Act::CalMonth(1));
        ui.text_center(PX, head, &title, if month_shift == 0 { t.text } else { c });
        ui.zone(R::new(head.x + 30, head.y, head.w - 60, head.h), Act::CalMonth(0), Cur::Pointer);
    } else {
        ui.text_in(PX, head, &title, t.text);
    }
    let cw = r.w / 7;
    let ch = ((r.h - 50) / 6).max(16);
    for (i, d) in ["пн", "вт", "ср", "чт", "пт", "сб", "вс"].iter().enumerate() {
        ui.text_center(PX, R::new(r.x + i as i32 * cw, r.y + 26, cw, 18), d, if i >= 5 { t.red.fade(0.7) } else { t.text_faint });
    }
    // первый день месяца
    let first = days_from_civil(y, m as u32 + 1, 1);
    let wd = ((first + 3).rem_euclid(7)) as i32; // 0 = пн
    let dim = days_in_month(y, m as u32 + 1);
    let gy = r.y + 48;
    for d in 1..=dim as i32 {
        let cell = d - 1 + wd;
        let (cx, cy) = (r.x + (cell % 7) * cw, gy + (cell / 7) * ch);
        let rr = R::new(cx + 1, cy, cw - 2, ch - 2);
        let today = month_shift == 0 && d == now.day as i32;
        if today {
            ui.cv.pxbox(rr, &BoxStyle::new(c, t.ember).bevel(true));
        }
        let col = if today { t.on_accent } else if cell % 7 >= 5 { t.red.lerp(t.text, 0.4) } else { t.text };
        ui.text_center(PX, rr, &d.to_string(), col);
    }
}

pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// ширина панели расстановки
pub const EDITBAR_W: i32 = 640;

pub fn draw_editbar(ui: &mut Ui, _st: &State, w: i32, _h: i32) {
    let t = ui.t;
    let r = R::new(0, 0, w - 4, 40);
    ui.cv.pxbox(r, &BoxStyle::new(t.glass_panel(), t.red).shadow(4));
    ui.zone(r, Act::Block, Cur::Default);
    ui.cv.icon("grid", 12, 13, 2, t.red);
    let mut x = r.right() - 6;
    for (label, icon, act, tone) in [("готово", "check", Act::EditDone, Tone::Primary), ("виджеты", "gear", Act::SEdit, Tone::Plain)] {
        let bw = ui.w(PX, label) + 34;
        x -= bw;
        ui.button(R::new(x, 8, bw, 24), label, icon, tone, false, true, act);
        x -= 6;
    }
    ui.text_in(PX, R::new(34, 0, x - 40, 40), "тащи: липнет к сетке и соседям, Shift — свободно", t.text);
}

/// шаг сетки расстановки, px; линии идут от креста посередине монитора (из aspire-lite)
pub const GRID: i32 = 32;
/// откуда притягивают края монитора, крест, бары и соседи; сетка — слабее
const MAGNET: i32 = 12;
const GRID_MAGNET: i32 = 8;
/// поверхность виджета выше видимой части на запас под всплытие (render.rs) и больше на тень
pub const RISE: i32 = 16;
pub const SHADOW: i32 = 4;

/// видимая часть виджета, чья поверхность w×h стоит на (x, y): к ней и притягивать
pub fn visible(x: i32, y: i32, w: i32, h: i32) -> R {
    R::new(x, y + RISE, w - SHADOW, h - RISE - SHADOW)
}

/// одна ось: начало pos у отрезка длиной size. guides — линии (координата, это крест); к линии
/// прилипает начало или конец отрезка, к кресту — ещё и середина. Нет линии рядом — сетка от
/// середины монитора origin (начало или конец на её линии). Возвращает начало и прилип ли к кресту
fn snap_axis(pos: i32, size: i32, origin: i32, guides: &[(i32, bool)]) -> (i32, bool) {
    let mut best: Option<(i32, i32, bool)> = None;
    for &(g, cross) in guides {
        let mid = if cross { Some(g - size / 2) } else { None };
        for c in [Some(g), Some(g - size), mid].into_iter().flatten() {
            let d = (c - pos).abs();
            if d <= MAGNET && best.is_none_or(|b| d < b.0) {
                best = Some((d, c, cross));
            }
        }
    }
    if let Some((_, c, cross)) = best {
        return (c, cross);
    }
    let round = |v: i32| origin + ((v - origin) as f32 / GRID as f32).round() as i32 * GRID;
    let (a, b) = (round(pos), round(pos + size) - size);
    let c = if (a - pos).abs() <= (b - pos).abs() { a } else { b };
    if (c - pos).abs() <= GRID_MAGNET {
        (c, false)
    } else {
        (pos, false)
    }
}

/// куда встать видимой части w×h, которую тянут в (x, y), на мониторе ow×oh: края монитора, крест
/// посередине, кромки баров (bars — горизонтальные линии), стороны других виджетов — встык и
/// вровень; дальше — сетка. Третье — к какой линии креста прилипло (её подсветить)
#[allow(clippy::too_many_arguments)]
pub fn snap(x: i32, y: i32, w: i32, h: i32, ow: i32, oh: i32, bars: &[i32], bars_x: &[i32], others: &[R]) -> (i32, i32, (bool, bool)) {
    let mut gx = vec![(0, false), (ow, false), (ow / 2, true)];
    let mut gy = vec![(0, false), (oh, false), (oh / 2, true)];
    gy.extend(bars.iter().filter(|b| **b > 0 && **b < oh).map(|b| (*b, false)));
    gx.extend(bars_x.iter().filter(|b| **b > 0 && **b < ow).map(|b| (*b, false)));
    for o in others {
        gx.extend([(o.x, false), (o.right(), false)]);
        gy.extend([(o.y, false), (o.bottom(), false)]);
    }
    let (nx, cx) = snap_axis(x, w, ow / 2, &gx);
    let (ny, cy) = snap_axis(y, h, oh / 2, &gy);
    (nx, ny, (cx, cy))
}

/// сетка расстановки под виджетами: лёгкая вуаль для контраста, линии через GRID точками от креста
/// посередине; линия креста горит, пока к ней прилип виджет
pub fn draw_grid(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    ui.cv.fill(R::new(0, 0, w, h), t.bg.alpha(0.3));
    let dot = t.text.fade(0.22);
    for x in ((w / 2) % GRID..w).step_by(GRID as usize) {
        for y in (0..h).step_by(4) {
            ui.cv.fill(R::new(x, y, 1, 1), dot);
        }
    }
    for y in ((h / 2) % GRID..h).step_by(GRID as usize) {
        for x in (0..w).step_by(4) {
            ui.cv.fill(R::new(x, y, 1, 1), dot);
        }
    }
    let (cx, cy) = st.snap_cross;
    let line = |on: bool| if on { (t.red, 2) } else { (t.red.fade(0.45), 1) };
    let (c, lw) = line(cx);
    ui.cv.fill(R::new(w / 2 - lw / 2, 0, lw, h), c);
    let (c, lw) = line(cy);
    ui.cv.fill(R::new(0, h / 2 - lw / 2, w, lw), c);
}

impl State {
    /// доля секунды с последнего замера датчиков — для бегущих графиков
    pub fn sys_phase(&self) -> f32 {
        self.sys.at.map(|a| a.elapsed().as_secs_f32().min(1.0)).unwrap_or(0.0)
    }
}

impl App {
    /// какие виджеты без подложки стоят на светлых обоях: замер по готовой картинке обоев под
    /// каждым (после новых обоев, перестановки, смены настроек). Порог с запасом в обе стороны,
    /// чтобы виджет на границе не мигал темой при каждом пересчёте
    pub fn widget_contrast(&mut self) {
        let out = self.focus_out();
        let (ow, oh) = self.output_size(&out);
        let mut res = std::collections::HashMap::new();
        for s in self.surfs.values() {
            let SKind::Widget(id) = s.kind else { continue };
            let r = R::new(s.margin.0, s.margin.1, s.w, s.h);
            let luma = match &self.st.wall {
                Some(img) => wall_luma(img, ow, oh, r),
                None => Some(if self.st.t.light { 0.9 } else { 0.1 }),
            };
            let Some(l) = luma else { continue };
            let was = self.st.widget_bg.get(&id).copied();
            let light = match was {
                Some(true) => l > 0.45,
                Some(false) => l > 0.58,
                None => l > 0.52,
            };
            res.insert(id, light);
        }
        if res != self.st.widget_bg {
            self.st.widget_bg = res;
            self.dirty_where(|k| matches!(k, SKind::Widget(_)));
        }
    }

    /// поверхности виджетов — по списку из настроек
    pub fn sync_widgets(&mut self) {
        let out = self.focus_out();
        if out.is_empty() {
            return;
        }
        let want: Vec<Widget> = self.st.set.widgets.iter().filter(|w| w.on && !self.st.locked).cloned().collect();
        // лишние — закрыть
        let have: Vec<(u32, u32)> = self.surfs.iter().filter_map(|(sid, s)| if let SKind::Widget(id) = s.kind { if s.closing { None } else { Some((*sid, id)) } } else { None }).collect();
        for (sid, id) in &have {
            if !want.iter().any(|w| w.id == *id) {
                self.close(*sid);
            }
        }
        let (top, _, _, left) = self.bar_reserve(&out);
        let mut auto_y = top + 40;
        for w in want {
            let (ww, wh) = size_of(&w);
            let (mut x, mut y) = (w.x, w.y);
            if x < 0 || y < 0 {
                // место по умолчанию — у левого края, за боковым баром, если он там
                x = left + 48;
                y = auto_y;
                auto_y += wh + 16;
            }
            let (x0, x1, y0, y1) = self.widget_bounds(&out, ww, wh);
            x = x.clamp(x0, x1);
            y = y.clamp(y0, y1);
            let raised = self.st.editing;
            let sid = have.iter().find(|(_, id)| *id == w.id).map(|(s, _)| *s);
            match sid {
                None => {
                    let s = self.mk(SKind::Widget(w.id), &out, if raised { Layer::Top } else { Layer::Bottom }, "aspire-widget", Anchor::TOP | Anchor::LEFT, (ww, wh), (y, 0, 0, x), -1, KeyboardInteractivity::None);
                    if let Some(s) = self.surfs.get_mut(&s) {
                        s.margin = (x, y);
                        s.applied = (x, y);
                    }
                }
                Some(sid) => {
                    // этот виджет сейчас тащат — его ведёт on_drag
                    let dragged = self.press.as_ref().map(|p| p.sid == sid && p.moved).unwrap_or(false);
                    if !dragged {
                        self.move_surface(sid, x, y);
                    }
                    if let Some(s) = self.surfs.get_mut(&sid) {
                        if s.w != ww || s.h != wh {
                            s.layer.set_size(ww as u32, wh as u32);
                        }
                        s.layer.set_layer(if raised { Layer::Top } else { Layer::Bottom });
                        s.layer.commit();
                        s.dirty = true;
                    }
                }
            }
        }
        self.widget_contrast();
    }

    /// где может стоять поверхность виджета ww×wh на out: видимая часть — между барами и внутри
    /// монитора (запас под всплытие может уйти под верхний бар; выше края — нет: y < 0 значит «ещё не ставили»)
    pub fn widget_bounds(&self, out: &str, ww: i32, wh: i32) -> (i32, i32, i32, i32) {
        let (ow, oh) = self.output_size(out);
        let (bt, br, bb, bl) = self.bar_reserve(out);
        let top = (bt - RISE).max(0);
        (bl, (ow - br - ww + SHADOW).max(bl), top, (oh - bb - wh + SHADOW).max(top))
    }

    pub fn set_editing(&mut self, on: bool) {
        self.st.editing = on;
        if on {
            let out = self.focus_out();
            if self.find(&SKind::EditGrid).is_empty() {
                // над обоями, под окнами и под поднятыми виджетами; мышь проходит насквозь
                let id = self.mk(SKind::EditGrid, &out, Layer::Bottom, "aspire-grid", Anchor::all(), (0, 0), (0, 0, 0, 0), -1, KeyboardInteractivity::None);
                if let Some(s) = self.surfs.get_mut(&id) {
                    s.input = Some(vec![]);
                }
            }
            if self.find(&SKind::EditBar).is_empty() {
                let top = self.bar_bottom(&out) + 12;
                self.mk(SKind::EditBar, &out, Layer::Overlay, "aspire-menu", Anchor::TOP, (EDITBAR_W, 52), (top, 0, 0, 0), -1, KeyboardInteractivity::Exclusive);
            }
        } else {
            self.close_kind(&SKind::EditBar);
            self.close_kind(&SKind::EditGrid);
            self.st.snap_cross = (false, false);
        }
        self.sync_widgets();
        self.dirty_where(|k| matches!(k, SKind::Widget(_)));
    }

    pub fn open_widget_menu(&mut self, id: u32) {
        let Some(w) = self.st.set.widgets.iter().find(|w| w.id == id).cloned() else { return };
        let (x, y) = self.surfs.values().find(|s| s.kind == SKind::Widget(id)).map(|s| s.margin).unwrap_or((100, 100));
        let (ww, _) = size_of(&w);
        let out = self.focus_out();
        let title = crate::tf!("виджет: {}", "widget: {}", "widget: {}", crate::i18n::tr(name_of(KINDS, &w.kind)));
        self.open_menu(MenuState::new(&out, x + ww - 30, y + 30, &title, widget_menu(&w)));
    }

    pub fn widget_key(&mut self, e: &KeyEvent) {
        if e.keysym == Keysym::Escape && self.st.editing {
            self.set_editing(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_visualizer_palette_spans_the_hue_wheel() {
        assert_eq!(VIZ_STYLES.len(), 12);
        let colors: std::collections::HashSet<u32> = (0..6).map(|i| hue_color(i, 6).0).collect();
        assert_eq!(colors.len(), 6);
    }

    #[test]
    fn widgets_stick_to_edges_neighbours_cross_and_grid() {
        let (ow, oh) = (1920, 1080);
        // у левого края — к краю; правым краем — к правому краю монитора
        assert_eq!(snap(9, 300, 200, 100, ow, oh, &[], &[], &[]).0, 0);
        assert_eq!(snap(1715, 300, 200, 100, ow, oh, &[], &[], &[]).0, 1720);
        // серединой к кресту — и он горит
        let (x, _, cross) = snap(855, 300, 200, 100, ow, oh, &[], &[], &[]);
        assert_eq!((x, cross.0), (860, true));
        // встык справа к соседу и вровень с его верхом
        let n = R::new(400, 300, 200, 100);
        assert_eq!(snap(607, 500, 100, 100, ow, oh, &[], &[], &[n]).0, 600);
        assert_eq!(snap(700, 306, 100, 100, ow, oh, &[], &[], &[n]).1, 300);
        // к нижней кромке бара сверху
        assert_eq!(snap(300, 40, 100, 100, ow, oh, &[36], &[], &[]).1, 36);
        // к кромке бокового бара слева
        assert_eq!(snap(41, 300, 100, 100, ow, oh, &[], &[36], &[]).0, 36);
        // в стороне от всего — линия сетки (от середины: 960 + клетки), далеко от неё — как есть
        assert_eq!(snap(990, 701, 100, 100, ow, oh, &[], &[], &[]).0, 992);
        assert_eq!(snap(1010, 701, 100, 100, ow, oh, &[], &[], &[]).0, 1010);
        assert_eq!(snap(300, 703, 100, 100, ow, oh, &[], &[], &[]).1, 700);
    }

    #[test]
    fn visible_part_leaves_rise_and_shadow() {
        let v = visible(48, 100, 364, 132);
        assert_eq!((v.x, v.y, v.w, v.h), (48, 116, 360, 112));
    }
}
