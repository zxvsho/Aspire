// Кубики тегов MangoWM в баре: какие теги показывать, чем подписывать и что делают щелчок, колесо и ПКМ.
// Рисует bar.rs (`draw` — полосой, `draw_v` — столбцом),
// настраивает вкладка «бар» → «столы» (`tab`), щелчки — `App::ws_click`.

use crate::app::{App, SKind, State};
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, C, R};
use crate::theme::CLEAR;
use crate::icons;
use crate::wm::Ws;
use crate::settings::{num_act, opt_btn, title};
use crate::ui::{Act, Cur, Tone, Ui};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct WsCfg {
    /// busy — активный, с окнами и именованные; all — все, что знает композитор; fixed — всегда 1…count
    pub show: String,
    pub count: u32,
    /// number | name | roman | kanji | custom | none
    pub label: String,
    /// свои подписи по номеру стола (label = custom); пустая — номер
    pub labels: Vec<String>,
    /// значки окон стола в кубике
    pub icons: bool,
    /// box | flat | dot | line
    pub style: String,
    pub size: i32,
    pub gap: i32,
    /// own — столы монитора этого бара; all — всех мониторов
    pub outputs: String,
    /// колесо над кубиками листает столы
    pub scroll: bool,
    /// щелчок по активному: none | back (прошлый стол) | overview (обзор столов, MangoWM)
    pub click_active: String,
    /// ПКМ по кубику переносит туда окно в фокусе
    pub rmb_move: bool,
    /// срочный стол мигает
    pub blink: bool,
}

impl Default for WsCfg {
    fn default() -> Self {
        WsCfg {
            show: "busy".into(),
            count: 5,
            label: "number".into(),
            labels: vec![],
            icons: false,
            style: "box".into(),
            size: 22,
            gap: 4,
            outputs: "own".into(),
            scroll: true,
            click_active: "none".into(),
            rmb_move: false,
            blink: true,
        }
    }
}

impl WsCfg {
    /// значения из файла — в пределах: правят руками и приносят чужие темы
    pub fn sanitize(&mut self) {
        self.count = self.count.clamp(1, MAX_COUNT);
        self.size = self.size.clamp(14, 32);
        self.gap = self.gap.clamp(0, 16);
        self.labels.truncate(MAX_COUNT as usize);
        for l in &mut self.labels {
            l.retain(|c| !c.is_control());
            if l.chars().count() > 12 {
                *l = l.chars().take(12).collect();
            }
        }
    }
}

const MAX_COUNT: u32 = 20;
/// значков окон в кубике, не больше
const MAX_ICONS: usize = 3;

pub const SHOWS: &[(&str, &str)] = &[("busy", "занятые"), ("all", "все"), ("fixed", "всегда N")];
pub const LABELS: &[(&str, &str)] = &[("number", "номер"), ("name", "имя"), ("roman", "римские"), ("kanji", "иероглифы"), ("custom", "свои"), ("none", "без подписи")];
pub const STYLES: &[(&str, &str)] = &[("box", "кубики"), ("flat", "плоские"), ("badge", "номера"), ("dot", "точки"), ("line", "черта")];
pub const OUTPUTS: &[(&str, &str)] = &[("own", "свой монитор"), ("all", "все мониторы")];
pub const CLICKS: &[(&str, &str)] = &[("none", "ничего"), ("back", "прошлый стол"), ("overview", "обзор столов")];

pub const KEY: &str = "mango";


/// настройки композитора k (нет своих — по умолчанию)
pub fn cfg<'a>(s: &'a crate::config::Settings, k: &str) -> &'a WsCfg {
    static D: std::sync::OnceLock<WsCfg> = std::sync::OnceLock::new();
    s.workspaces.get(k).unwrap_or_else(|| D.get_or_init(WsCfg::default))
}

/// кубик: стол, который есть, или пустое место под номер (show = fixed)
pub struct Slot {
    pub ws: Option<Ws>,
    pub idx: u32,
}

/// кубики бара монитора out
pub fn slots(st: &State, out: &str, c: &WsCfg) -> Vec<Slot> {
    let n = &st.wm;
    let all = c.outputs == "all";
    let mut list: Vec<&Ws> = n.ws.iter().filter(|w| all || w.output == out).collect();
    list.sort_by(|a, b| (a.output != out, &a.output, a.idx).cmp(&(b.output != out, &b.output, b.idx)));
    let busy = |w: &Ws| n.ws_busy(w);
    let slot = |w: &Ws| Slot { ws: Some(w.clone()), idx: w.idx };
    match c.show.as_str() {
        "all" => list.into_iter().map(slot).collect(),
        "fixed" => {
            let mut v: Vec<Slot> = (1..=c.count.clamp(1, MAX_COUNT))
                .map(|i| {
                    if let Some(w) = list.iter().find(|w| w.idx == i && w.output == out) {
                        return slot(w);
                    }
                    Slot { ws: None, idx: i }
                })
                .collect();
            // занятые сверх count и именованные — следом
            for w in list.into_iter().filter(|w| busy(w)) {
                if !v.iter().any(|s| s.ws.as_ref().is_some_and(|x| x.id == w.id)) {
                    v.push(slot(w));
                }
            }
            v
        }
        _ => list.into_iter().filter(|w| busy(w)).map(slot).collect(),
    }
}

fn roman(n: u32) -> String {
    const R: [&str; 21] = ["0", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "XIII", "XIV", "XV", "XVI", "XVII", "XVIII", "XIX", "XX"];
    R.get(n as usize).map(|s| s.to_string()).unwrap_or_else(|| n.to_string())
}

fn kanji(n: u32) -> Option<&'static str> {
    ["一", "二", "三", "四", "五", "六", "七", "八", "九", "十"].get((n as usize).wrapping_sub(1)).copied()
}

/// подпись кубика и её шрифт; длинное имя — целиком только при label = name
fn label(c: &WsCfg, s: &Slot) -> (String, font::Face) {
    let name = s.ws.as_ref().and_then(|w| w.name.clone()).filter(|n| !n.is_empty());
    let first = || name.as_ref().and_then(|n| n.chars().next()).map(|c| c.to_string());
    let num = s.idx.to_string();
    match c.label.as_str() {
        "none" => (String::new(), PX),
        "name" => (name.clone().map(|n| n.chars().take(12).collect()).unwrap_or(num), PX),
        "roman" => (first().unwrap_or_else(|| roman(s.idx)), PX),
        "kanji" => match (first(), kanji(s.idx)) {
            (Some(f), _) => (f, PX),
            (None, Some(k)) => (k.to_string(), font::jp(16)),
            (None, None) => (num, PX),
        },
        "custom" => (c.labels.get((s.idx as usize).wrapping_sub(1)).filter(|l| !l.trim().is_empty()).cloned().or_else(first).unwrap_or(num), PX),
        _ => (first().unwrap_or(num), PX),
    }
}

/// окна стола для значков (без свёрнутых)
fn wins(st: &State, s: &Slot, c: &WsCfg) -> Vec<String> {
    if !c.icons {
        return vec![];
    }
    let Some(w) = s.ws.as_ref() else { return vec![] };
    let mut v: Vec<String> = vec![];
    for x in st.wm.windows_on(w.id) {
        if !v.contains(&x.app_id) {
            v.push(x.app_id);
        }
    }
    v.truncate(MAX_ICONS);
    v
}

/// точка: сторона квадратика и длина активного
fn dot(c: &WsCfg) -> (i32, i32) {
    let d = (c.size / 3).max(6);
    (d, d * 3)
}

/// ширина кубика в полосе
fn width(ui: &mut Ui, st: &State, c: &WsCfg, s: &Slot) -> i32 {
    let (l, face) = label(c, s);
    let lw = if l.is_empty() { 0 } else { ui.f.width(face, &l) };
    let n = wins(st, s, c).len() as i32;
    let inner = lw + if n > 0 { n * 18 + if lw > 0 { 4 } else { 0 } } else { 0 };
    c.size.max(inner + 12)
}

/// состояние кубика для цвета
struct Look {
    active: bool,
    busy: bool,
    urgent: bool,
}

fn look(st: &State, s: &Slot) -> Look {
    match s.ws.as_ref() {
        Some(w) => Look { active: w.active, busy: st.wm.has_windows(w.id), urgent: w.urgent },
        None => Look { active: false, busy: false, urgent: false },
    }
}

fn accent(ui: &Ui, _c: &WsCfg) -> (C, C) {
    let t = ui.t;
    (t.ember, t.bg)
}

/// один кубик в прямоугольнике r (общий для полосы и столбца)
fn cube(ui: &mut Ui, st: &State, c: &WsCfg, s: &Slot, r: R, vert: bool, live: bool) {
    let t = ui.t;
    let lk = look(st, s);
    let hov = live && ui.hover(r);
    let (acc, on_acc) = accent(ui, c);
    // срочный стол мигает
    let blink = c.blink && lk.urgent && !lk.active && (st.started.elapsed().as_millis() / 400) % 2 == 1;
    if c.blink && lk.urgent && !lk.active {
        ui.anim = true;
    }
    if !blink {
        match c.style.as_str() {
            // Puntos: como los números, pero el tag activo cambia su número por un punto.
            "dot" => {
                if lk.active {
                    let (d, _) = dot(c);
                    let dr = R::new(r.x + (r.w - d) / 2, r.cy() - d / 2, d, d);
                    ui.cv.pxbox(dr, &BoxStyle::new(acc, acc));
                } else if hov {
                    ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, t.surface_hi));
                } else if lk.urgent {
                    ui.cv.pxbox(r, &BoxStyle::new(CLEAR, t.ember));
                }
            }
            "line" => {
                if hov {
                    ui.cv.fill(r, t.surface_hi);
                }
                let under = if lk.active { acc } else if lk.urgent { t.ember } else if lk.busy { t.border } else { CLEAR };
                if under != CLEAR {
                    if vert {
                        ui.cv.fill(R::new(r.x, r.y + 2, 2, r.h - 4), under);
                    } else {
                        ui.cv.fill(R::new(r.x + 2, r.bottom() - 2, r.w - 4, 2), under);
                    }
                }
            }
            "flat" => {
                let fill = if lk.active { acc } else if hov { t.surface_hi } else if lk.busy { t.surface } else { CLEAR };
                let edge = if lk.active { acc } else if lk.urgent { t.ember } else if hov { t.red } else if lk.busy { t.surface } else { t.border.fade(0.35) };
                ui.cv.pxbox(r, &BoxStyle::new(fill, edge));
            }
            // Números: solo el número (el activo, en el color de acento); sin bloque salvo el hover.
            "badge" => {
                let (l, face) = label(c, s);
                let bw = (ui.f.width(face, &l) + 10).clamp(4, r.w);
                let br = R::new(r.x + (r.w - bw) / 2, r.y, bw, r.h);
                if hov {
                    ui.cv.pxbox(br, &BoxStyle::new(acc.fade(0.2), acc.fade(0.2)));
                } else if lk.urgent && !lk.active {
                    ui.cv.pxbox(br, &BoxStyle::new(CLEAR, t.ember));
                }
            }
            _ => {
                let fill = if lk.active { acc } else if hov { t.surface_hi } else if lk.busy { t.surface } else { CLEAR };
                let edge = if lk.urgent || lk.active { t.ember } else if lk.busy { t.border } else { t.border.fade(0.5) };
                ui.cv.pxbox(r, &BoxStyle::new(fill, edge).bevel(lk.active || lk.busy).shadow(if lk.active { 2 } else { 0 }));
            }
        }
        if c.style != "dot" || !lk.active {
            let (l, face) = label(c, s);
            let col = if lk.active && c.style == "badge" {
                t.bg
            } else if lk.active && c.style == "box" {
                t.bg
            } else if lk.active && c.style != "line" {
                on_acc
            } else if lk.active {
                t.text_hi
            } else if lk.busy {
                t.text
            } else {
                t.text_faint
            };
            let icons = if vert { vec![] } else { wins(st, s, c) };
            if icons.is_empty() {
                // столбец узкий: подпись, что не влезла, — номером
                let l = if vert && ui.f.width(face, &l) > r.w - 4 { (s.idx.to_string(), PX) } else { (l, face) };
                ui.cv.text_center(ui.f, l.1, r, &l.0, col);
            } else {
                let lw = if l.is_empty() { 0 } else { ui.f.width(face, &l) };
                let total = lw + icons.len() as i32 * 18 - 2 + if lw > 0 { 4 } else { 0 };
                let mut x = r.x + (r.w - total) / 2;
                if lw > 0 {
                    ui.cv.text_center(ui.f, face, R::new(x, r.y, lw, r.h), &l, col);
                    x += lw + 4;
                }
                for app in icons {
                    let icon = icons::icon_for(&st.apps, &app);
                    ui.app_icon(&icon, x, r.cy() - 8, 16, if lk.active || lk.busy { 1.0 } else { 0.5 });
                    x += 18;
                }
            }
        }
    }
    if live {
        let act = match s.ws.as_ref() {
            Some(w) => Act::Ws(w.id),
            None => Act::WsAt(s.idx),
        };
        ui.zone(r, act, Cur::Pointer);
    }
}

/// кубики полосой с x, по центру cy; ширина
pub fn draw(ui: &mut Ui, st: &State, out: &str, x: i32, cy: i32, measure: bool) -> i32 {
    let c = cfg(&st.set, KEY);
    draw_with(ui, st, out, c, x, cy, measure, true)
}

#[allow(clippy::too_many_arguments)]
fn draw_with(ui: &mut Ui, st: &State, out: &str, c: &WsCfg, x: i32, cy: i32, measure: bool, live: bool) -> i32 {
    let list = slots(st, out, c);
    let ws: Vec<i32> = list.iter().map(|s| width(ui, st, c, s)).collect();
    let total = (ws.iter().sum::<i32>() + c.gap * (ws.len() as i32 - 1)).max(0);
    if measure {
        return total;
    }
    let mut wx = x;
    for (s, w) in list.iter().zip(ws) {
        let h = if c.style == "dot" { dot(c).0 } else { c.size };
        cube(ui, st, c, s, R::new(wx, cy - h / 2, w, h), false, live);
        wx += w + c.gap;
    }
    total
}

/// кубики столбцом (бар сбоку) по центру cx с y; высота
pub fn draw_v(ui: &mut Ui, st: &State, out: &str, cx: i32, y: i32, measure: bool) -> i32 {
    let c = cfg(&st.set, KEY);
    let list = slots(st, out, c);
    let hs: Vec<i32> = list.iter().map(|_| c.size).collect();
    let total = (hs.iter().sum::<i32>() + c.gap * (hs.len() as i32 - 1)).max(0);
    if measure {
        return total;
    }
    let mut yy = y;
    for (s, h) in list.iter().zip(hs) {
        let w = c.size;
        cube(ui, st, c, s, R::new(cx - w / 2, yy, w, h), true, true);
        yy += h + c.gap;
    }
    total
}

/// вкладка «бар» → «столы»; tw — ширина заголовка (справа кнопки разделов)
pub fn tab(ui: &mut Ui, st: &State, b: R, tw: i32) {
    let t = ui.t;
    let ed = &st.bar_ed;
    let c = cfg(&st.set, KEY);
    let mut y = title(ui, b.x, b.y, tw, "рабочие столы");
    let note = "у MangoWM теги свои у каждого монитора; все теги остаются на месте";
    y += ui.wrap(PX, R::new(b.x, y, b.w, 40), note, t.text_faint, 2) + 6;
    // как будет в баре: свои столы этого монитора, без щелчков
    let pr = R::new(b.x, y, b.w, c.size.max(22) + 16);
    ui.cv.pxbox(pr, &BoxStyle::new(t.code_bg, t.border));
    let out = st.wm.focused_output();
    ui.cv.push_clip(R::new(pr.x + 2, pr.y + 2, pr.w - 4, pr.h - 4));
    draw_with(ui, st, &out, c, pr.x + 10, pr.cy(), false, false);
    ui.cv.pop_clip();
    y = pr.bottom() + 12;
    let hw = (b.w - 12) / 2;
    let mut i = 0;
    let mut cell = |y: &mut i32| {
        let r = R::new(b.x + (i % 2) * (hw + 12), *y, hw, 26);
        i += 1;
        if i % 2 == 0 {
            *y += 32;
        }
        r
    };
    let name = |l: &[(&str, &'static str)], v: &str| l.iter().find(|x| x.0 == v).map_or(l[0].1, |x| x.1);
    let shows: Vec<(&str, &str)> = SHOWS.to_vec();
    opt_btn(ui, cell(&mut y), "какие", name(&shows, &c.show), Act::SWs("show", 1));
    if c.show == "fixed" {
        num_act(ui, cell(&mut y), "сколько", c.count as i32, Act::SWs("count", -1), Act::SWs("count", 1));
    }
    opt_btn(ui, cell(&mut y), "подпись", name(LABELS, &c.label), Act::SWs("label", 1));
    opt_btn(ui, cell(&mut y), "вид", name(STYLES, &c.style), Act::SWs("style", 1));
    num_act(ui, cell(&mut y), "размер", c.size, Act::SWs("size", -1), Act::SWs("size", 1));
    num_act(ui, cell(&mut y), "промежуток", c.gap, Act::SWs("gap", -1), Act::SWs("gap", 1));
    opt_btn(ui, cell(&mut y), "мониторы", name(OUTPUTS, &c.outputs), Act::SWs("outputs", 1));
    if i % 2 == 1 {
        y += 32;
    }
    // во всю ширину: подпись длинная на любом языке
    let clicks: Vec<(&str, &str)> = CLICKS.to_vec();
    opt_btn(ui, R::new(b.x, y, b.w, 26), "щелчок по активному столу", name(&clicks, &c.click_active), Act::SWs("click_active", 1));
    y += 32;
    y += 4;
    let toggles: [(&str, bool, &'static str); 4] =
        [("значки окон", c.icons, "icons"), ("колесо листает столы", c.scroll, "scroll"), ("ПКМ — перенести окно сюда", c.rmb_move, "rmb_move"), ("мигать срочным", c.blink, "blink")];
    for (j, (label, on, key)) in toggles.into_iter().enumerate() {
        ui.toggle(R::new(b.x + (j as i32 % 2) * (hw + 12), y + (j as i32 / 2) * 32, hw, 26), label, "", on, Act::SWs(key, 1));
    }
    y += 2 * 32 + 6;
    if c.label == "custom" {
        let focused = st.field_focus == Some("ws_labels");
        let ph = if c.labels.is_empty() { crate::i18n::tr("свои подписи через пробел: web код чат музыка").to_string() } else { c.labels.join(" ") };
        ui.field(R::new(b.x, y, b.w - 130, 26), &ed.labels, &ph, focused, false, Act::SField("ws_labels"));
        ui.button(R::new(b.right() - 120, y, 120, 26), "применить", "check", Tone::Plain, false, true, Act::SWs("labels_apply", 1));
        y += 34;
    }
    if st.set.workspaces.contains_key(KEY) {
        ui.button(R::new(b.x, y, 200, 26), "как было", "rotl", Tone::Plain, false, true, Act::SWs("reset", 1));
    }
}

/// следующее значение из списка (d = ±1)
fn step(list: &[(&str, &str)], cur: &str, d: i32) -> String {
    let n = list.len() as i32;
    let i = list.iter().position(|x| x.0 == cur).map_or(0, |i| i as i32);
    list[((i + d).rem_euclid(n)) as usize].0.to_string()
}

impl App {
    /// щелчок по кубику: id — стол, который есть; иначе idx — пустое место под номер (show = fixed)
    pub fn ws_click(&mut self, id: Option<u64>, idx: u32, button: u32, out: &str) {
        let n = &self.st.wm;
        let c = cfg(&self.st.set, KEY);
        let ws = id.and_then(|id| n.ws.iter().find(|w| w.id == id).cloned());
        let idx = ws.as_ref().map_or(idx, |w| w.idx);
        if button == crate::click::RMB && c.rmb_move {
            if let Some(w) = n.focused_win() {
                // известный тег — по Id, пустое место — по номеру
                let r = match &ws {
                    Some(x) => json!({"Id": x.id}),
                    None => json!({"Index": idx}),
                };
                n.act(json!({"MoveWindowToWorkspace": {"window_id": w.id, "reference": r, "focus": false}}));
            }
            return;
        }
        match ws {
            Some(w) if w.focused => match c.click_active.as_str() {
                "back" => n.act(json!({"FocusWorkspacePrevious": {}})),
                "overview" => n.act(json!({"ToggleOverview": {}})),
                _ => {}
            },
            Some(w) => n.focus_ws(&w),
            None => {
                // пустое место: стол с этим номером на мониторе этого бара
                if n.focused_output() != out && !out.is_empty() {
                    n.act(json!({"FocusMonitor": {"output": out}}));
                }
                n.act(json!({"FocusWorkspace": {"reference": {"Index": idx}}}));
            }
        }
    }

    /// колесо над кубиками
    pub fn ws_wheel(&mut self, up: bool) {
        if !cfg(&self.st.set, KEY).scroll {
            return;
        }
        self.st.wm.act(if up { json!({"FocusWorkspaceUp": {}}) } else { json!({"FocusWorkspaceDown": {}}) });
    }

    /// настройки → бар → столы: what — поле, d — шаг (±1)
    pub fn ws_set(&mut self, what: &str, d: i32) {
        let k = KEY;
        if what == "reset" {
            self.st.set.workspaces.remove(k);
            self.settings_changed();
            return;
        }
        let mut c = cfg(&self.st.set, k).clone();
        match what {
            "show" => {
                c.show = step(SHOWS, &c.show, d);
            }
            "count" => c.count = (c.count as i32 + d).clamp(1, MAX_COUNT as i32) as u32,
            "label" => c.label = step(LABELS, &c.label, d),
            "style" => c.style = step(STYLES, &c.style, d),
            "size" => c.size = (c.size + 2 * d).clamp(14, 32),
            "gap" => c.gap = (c.gap + d).clamp(0, 16),
            "outputs" => c.outputs = step(OUTPUTS, &c.outputs, d),
            "click_active" => {
                c.click_active = step(CLICKS, &c.click_active, d);
            }
            "icons" => c.icons = !c.icons,
            "scroll" => c.scroll = !c.scroll,
            "rmb_move" => c.rmb_move = !c.rmb_move,
            "blink" => c.blink = !c.blink,
            "labels_apply" => {
                c.labels = self.st.bar_ed.labels.text.split([' ', ',']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
                self.st.bar_ed.labels.clear();
                self.st.field_focus = None;
            }
            _ => return,
        }
        c.sanitize();
        self.st.set.workspaces.insert(k.to_string(), c);
        self.settings_changed();
        self.dirty(&SKind::Modal);
    }
}

#[cfg(test)]
mod tests {
}
