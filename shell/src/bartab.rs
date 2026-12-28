// Ajustes → Barra: módulos en tres grupos (izquierda, centro y derecha), reordenables entre grupos
// y desde la lista «Añadir» (módulos integrados y scripts), con controles de márgenes y separadores.

use crate::app::{App, SKind, State};
use crate::config::ALL_MODULES;
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::settings::*;
use crate::ui::{Act, Cur, Tone, Ui};

/// nombre del grupo de módulos: en barra lateral, izquierda arriba, derecha abajo
pub(crate) fn side_name(i: usize, vert: bool) -> &'static str {
    if vert {
        ["сверху", "по центру", "снизу"][i]
    } else {
        ["слева", "по центру", "справа"][i]
    }
}

/// arrastrar módulos de la barra en la pestaña «barra»
pub struct BarEd {
    pub drag: Option<BDrag>,
    /// lugares de fichas sin la ficha arrastrada: (lado, índice, rectángulo) — para golpear
    pub rects: std::cell::RefCell<Vec<(usize, usize, R)>>,
    /// filas de lados (dónde se puede soltar)
    pub areas: std::cell::Cell<[R; 3]>,
    /// sección de la pestaña: 0 — módulos, 1 — vista (forma, márgenes, separadores), 2 — escritorios
    pub page: u8,
    pub labels: crate::ui::Field,
}

impl Default for BarEd {
    fn default() -> Self {
        Self {
            drag: None,
            rects: Default::default(),
            areas: Default::default(),
            page: 1,
            labels: Default::default(),
        }
    }
}

pub struct BDrag {
    /// de dónde: lado e índice, o nuevo módulo de «añadir»
    pub from: Option<(usize, usize)>,
    pub name: String,
    pub x: i32,
    pub y: i32,
    /// dónde se agarró la ficha
    pub off: (i32, i32),
    pub target: Option<(usize, usize)>,
    /// cuando cambió el lugar — abrimos la brecha
    pub at: std::time::Instant,
}

pub(crate) fn mod_name(m: &str) -> &str {
    // módulo-script — por nombre de archivo
    if let Some(n) = m.strip_prefix("x:") {
        return n;
    }
    ALL_MODULES.iter().find(|x| x.0 == m).map(|x| x.1).unwrap_or(m)
}

pub(crate) fn chip_w(ui: &mut Ui, m: &str) -> i32 {
    // mango 16 + contenido + cruz 20
    if m == "sep" {
        16 + 12 + 20
    } else {
        let name = mod_name(m);
        let width = if m == "layout" { ui.f.width(PX, name) } else { ui.w(PX, name) };
        16 + width + 4 + 20
    }
}

/// fichas en filas en area (salto por ancho); altura de fila 24, paso 28
pub(crate) fn flow(ws: &[i32], area: R) -> Vec<R> {
    let (mut x, mut y) = (area.x + 4, area.y + 4);
    ws.iter()
        .map(|&w| {
            if x + w > area.right() - 4 && x > area.x + 4 {
                x = area.x + 4;
                y += 28;
            }
            let r = R::new(x, y, w, 24);
            x += w + 6;
            r
        })
        .collect()
}

pub(crate) fn chip(ui: &mut Ui, r: R, m: &str, lifted: bool) {
    let t = ui.t;
    let hov = ui.hover(r) && !lifted;
    let st = BoxStyle::new(if lifted || hov { t.surface_hi } else { t.surface }, if lifted { t.ember } else if hov { t.red } else { t.border }).bevel(true);
    ui.cv.pxbox(r, &if lifted { st.shadow(4) } else { st });
    // mango: 2×3 puntos
    let gc = if hov || lifted { t.red } else { t.text_faint };
    for i in 0..3 {
        for j in 0..2 {
            ui.cv.fill(R::new(r.x + 5 + j * 4, r.cy() - 5 + i * 4, 2, 2), gc);
        }
    }
    if m == "sep" {
        ui.cv.sep(r.x + 20, r.cy(), t.text_dim);
    } else {
        let name = mod_name(m);
        let label = R::new(r.x + 16, r.y, r.w - 36, r.h);
        if m == "layout" {
            ui.cv.text_in(ui.f, PX, label, name, t.text);
        } else {
            ui.text_in(PX, label, name, t.text);
        }
    }
}

pub(crate) fn tab_bar(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    let ed = &st.bar_ed;
    let drag = ed.drag.as_ref();
    // tres secciones: módulos (arrastrar), vista (forma de barra, márgenes, separadores), escritorios;
    // botones — por ancho de etiqueta en idioma de interfaz, encabezado de sección — lo que sobró
    let mut pages = vec![("модули", "menu", "bar_page_mods"), ("вид", "eye", "bar_page_look")];
    pages.push(("столы", "grid", "bar_page_ws"));
    let page = ed.page;
    let ws: Vec<i32> = pages.iter().map(|p| (ui.w(PX, p.0) + 14 + 7 + 20).max(72)).collect();
    let total = ws.iter().sum::<i32>() + 6 * (pages.len() as i32 - 1);
    let mut x = b.right() - total;
    for (i, ((label, icon, act), w)) in pages.iter().zip(&ws).enumerate() {
        ui.button(R::new(x, b.y - 3, *w, 22), label, icon, Tone::Ghost, page as usize == i, true, Act::SCycle(act));
        x += w + 6;
    }
    let tw = b.w - total - 12;
    match page {
        1 => return tab_bar_look(ui, st, b, tw),
        2 => return crate::workspaces::tab(ui, st, b, tw),
        _ => {}
    }
    let mut y = title(ui, b.x, b.y, tw, "модули бара");
    // pista — línea de abajo: junto a los botones de sección queda apretado en cualquier idioma
    ui.text_in(PX, R::new(b.x, y - 6, b.w, 20), "тащи мышкой между рядами, × убирает", t.text_faint);
    y += 18;
    let sides = [&s.bar_left, &s.bar_center, &s.bar_right];
    let mut areas = [R::new(0, 0, 0, 0); 3];
    let mut hit = vec![];
    for (si, list) in sides.iter().enumerate() {
        ui.text_in(PX, R::new(b.x, y + 4, 76, 20), side_name(si, crate::bar::vert(&st.set)), t.red);
        // sin ficha arrastrada
        let items: Vec<(usize, &String)> = list.iter().enumerate().filter(|(i, _)| drag.and_then(|d| d.from) != Some((si, *i))).collect();
        let ws: Vec<i32> = items.iter().map(|(_, m)| chip_w(ui, m)).collect();
        let mut area = R::new(b.x + 80, y, b.w - 80, 32);
        let base = flow(&ws, area);
        // brecha para la ficha donde la llevan: se abre escalonadamente de 2 px
        let mut shown_ws = ws.clone();
        let mut gap_at = None;
        if let Some(d) = drag {
            if let Some((ts, ti)) = d.target {
                if ts == si {
                    let full = chip_w(ui, &d.name);
                    let dur = if s.anim() { 110.0 * s.anim_speed.max(0.1) } else { 0.0 };
                    let k = if dur <= 0.0 { 1.0 } else { (d.at.elapsed().as_millis() as f32 / dur).min(1.0) };
                    if k < 1.0 {
                        ui.anim = true;
                    }
                    let w = (((full as f32 * (1.0 - (1.0 - k) * (1.0 - k))) / 2.0).round() as i32 * 2).max(2);
                    let ti = ti.min(shown_ws.len());
                    shown_ws.insert(ti, w);
                    gap_at = Some(ti);
                }
            }
        }
        let shown = flow(&shown_ws, area);
        let rows_h = shown.iter().chain(base.iter()).map(|r| r.bottom()).max().unwrap_or(area.y + 28) - area.y + 4;
        area.h = rows_h.max(32);
        let target_here = drag.and_then(|d| d.target).map(|t| t.0 == si).unwrap_or(false);
        ui.cv.pxbox(area, &BoxStyle::new(t.code_bg, if target_here { t.red } else { t.border }));
        let mut k = 0;
        for (j, r) in shown.iter().enumerate() {
            if Some(j) == gap_at {
                ui.cv.ants(*r, t.ember, 2, 0);
                continue;
            }
            let (i, m) = items[k];
            k += 1;
            chip(ui, *r, m, false);
            ui.zone(*r, Act::SModDrag(si, i), Cur::Grab);
            if drag.is_none() {
                ui.ghost(R::new(r.right() - 20, r.y + 2, 18, 20), "close", Act::SModDel(si, i));
            }
        }
        for (j, r) in base.iter().enumerate() {
            hit.push((si, j, *r));
        }
        areas[si] = area;
        y += area.h + 6;
    }
    *ed.rects.borrow_mut() = hit;
    ed.areas.set(areas);
    // añadir: todo lo que no está en la barra y separador (se pueden cuantos se quiera)
    y += 4;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "добавить — тащи в бар или кликни:", t.text_dim);
    y += 22;
    let all: Vec<&String> = s.bar_left.iter().chain(&s.bar_center).chain(&s.bar_right).collect();
    // y módulos-script desde ~/.config/aspire-shell/scripts
    let plugs = crate::plugins::available();
    let free: Vec<&str> = ALL_MODULES.iter().map(|m| m.0).chain(plugs.iter().map(|p| p.as_str())).filter(|id| *id == "sep" || !all.iter().any(|m| m == id)).collect();
    let ws: Vec<i32> = free.iter().map(|m| chip_w(ui, m)).collect();
    let rs = flow(&ws, R::new(b.x - 4, y - 4, b.w + 8, 0));
    for (r, id) in rs.iter().zip(&free) {
        chip(ui, *r, id, false);
        ui.cv.icon("plus", r.right() - 17, r.cy() - 7, 2, t.text_faint);
        ui.zone(*r, Act::SModNew(id.to_string()), Cur::Grab);
    }
    // ficha en la mano — encima de todo
    if let Some(d) = drag {
        aspire_px::gfx::text_layer();
        let w = chip_w(ui, &d.name);
        chip(ui, R::new(d.x - d.off.0, d.y - d.off.1 - 2, w, 24), &d.name, true);
    }
}

/// Ajustes de aspecto de la barra: forma, márgenes, separadores y presentación del reloj y la CPU.
fn tab_bar_look(ui: &mut Ui, st: &State, b: R, tw: i32) {
    let t = ui.t;
    let s = &st.set;
    // A la izquierda está el esquema de pantalla (pulsa un borde para mover la barra); a la derecha, su aspecto.
    let mut y = title(ui, b.x, b.y, tw, "где бар и какой");
    let cw = (b.w - 24) / 3;
    let col = |i: i32| b.x + i * (cw + 12);
    let mw = cw + 12 + cw / 2;
    let mh = crate::screenmap::draw(ui, st, R::new(b.x + 4, y + 4, mw - 8, 200), crate::screenmap::Pick::Bar);
    let rx = b.x + mw + 12;
    let rw = b.right() - rx;
    let edge = crate::widgets::name_of(crate::bar::EDGES, &s.bar_pos);
    let float_hint = crate::tf!("отступ от краёв, без тени", "margen del borde, sin sombra", "margem da borda, sem sombra");
    let border_label = crate::tf!("рамка", "borde", "borda");
    let border_hint = crate::tf!("цвет контура темы", "color del contorno del tema", "cor do contorno");
    let height_label = crate::tf!("высота бара", "altura de la barra", "altura da barra");
    opt_btn(ui, R::new(rx, y + 4, rw, 26), "край экрана", edge, Act::SCycle("bar_pos"));
    ui.toggle(R::new(rx, y + 38, rw, 40), "плавает", &float_hint, s.bar_float, Act::SBool("bar_float"));
    ui.toggle(R::new(rx, y + 82, rw, 40), &crate::tf!("pila", "pila", "pila"), &crate::tf!("плашки слева/центр/справа", "left/center/right plates", "placas esquerda/centro/direita"), s.bar_pila, Act::SBool("bar_pila"));
    ui.toggle(R::new(rx, y + 126, rw, 40), &border_label, &border_hint, s.bar_border, Act::SBool("bar_border"));
    let len = if crate::bar::vert(s) { "высота, %" } else { "ширина, %" };
    num_btn(ui, R::new(rx, y + 170, rw, 26), len, s.num("bar_width_pc"), "bar_width_pc");
    num_btn(ui, R::new(rx, y + 202, rw, 26), "отступ от краёв", s.num("bar_margin"), "bar_margin");
    num_btn(ui, R::new(rx, y + 234, rw, 26), &height_label, s.num("bar_height"), "bar_height");
    let align = if s.bar_center_align != "after-left" { "по центру" } else if crate::bar::vert(s) { "под верхними" } else { "за левыми" };
    opt_btn(ui, R::new(rx, y + 266, rw, 26), "модули середины", align, Act::SCycle("bar_center_align"));
    let shape: String = if s.bar_pila {
        crate::tf!("отдельные плашки pila", "separate pila plates", "placas separadas pila").to_string()
    } else if crate::bar::strip(s) {
        if crate::bar::vert(s) { "столбец во всю высоту" } else { "полоса во всю ширину" }.to_string()
    } else if s.bar_float {
        "плашка с отступом".to_string()
    } else {
        "плашка у края".to_string()
    };
    ui.text_in(PX, R::new(rx + 4, y + 298, rw - 4, 20), &shape, t.text_faint);
    let mut bot = y + 322;
    let common_size = crate::tf!("одинаковый процент на каждом мониторе", "same percentage on each monitor", "mesma porcentagem em cada monitor");
    bot += ui.wrap(PX, R::new(rx + 4, bot, rw - 4, 38), &common_size, t.text_faint, 2);
    if crate::bar::vert(s) {
        bot += ui.wrap(PX, R::new(rx + 4, bot, rw - 4, 40), "сбоку: левые модули сверху, правые снизу", t.text_faint, 2);
    }
    ui.wrap(PX, R::new(b.x + 4, y + mh + 4, mw - 8, 40), "щёлкни край на схеме — бар переедет туда", t.text_faint, 2);
    y = bot.max(y + mh + 24) + 10;
    y += 40;
    y = title(ui, b.x, y, b.w, "отступы и разделители");
    let style = match s.bar_sep.as_str() {
        "line" => "черта",
        "blocks" => "клетки",
        "gap" => "пусто",
        _ => "точки",
    };
    let color = match s.bar_sep_color.as_str() {
        "accent" => "акцент",
        "dim" => "тусклый",
        _ => "рамка",
    };
    let cpu = match s.cpu_style.as_str() {
        "graph" => "график",
        "number" => "число",
        _ => "шкала",
    };
    // Dos columnas para que quepan las etiquetas en todos los idiomas; los valores se ajustan con flechas o la rueda.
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
    opt_btn(ui, cell(&mut y), "разделитель", style, Act::SCycle("bar_sep"));
    opt_btn(ui, cell(&mut y), "цвет", color, Act::SCycle("bar_sep_color"));
    num_btn(ui, cell(&mut y), "ширина", s.num("bar_sep_w"), "bar_sep_w");
    num_btn(ui, cell(&mut y), "промежуток", s.num("bar_gap"), "bar_gap");
    let (pl, pr) = if crate::bar::vert(s) { ("край сверху", "край снизу") } else { ("край слева", "край справа") };
    num_btn(ui, cell(&mut y), pl, s.num("bar_pad_l"), "bar_pad_l");
    num_btn(ui, cell(&mut y), pr, s.num("bar_pad_r"), "bar_pad_r");
    num_btn(ui, cell(&mut y), "до окон", s.num("bar_mid"), "bar_mid");
    num_btn(ui, cell(&mut y), "зазор окон", s.num("bar_task_gap"), "bar_task_gap");
    num_btn(ui, cell(&mut y), "кнопка окна", s.num("task_width"), "task_width");
    opt_btn(ui, cell(&mut y), "цп/память", cpu, Act::SCycle("cpu_style"));
    // #11: la bandeja usa una flecha y la temperatura, una columna.
    opt_btn(ui, cell(&mut y), "трей", if s.tray_mode == "arrow" { "стрелкой" } else { "значки" }, Act::SCycle("tray_mode"));
    opt_btn(ui, cell(&mut y), "температура", if s.temp_style == "compact" { "коротко" } else { "как цп" }, Act::SCycle("temp_style"));
    let menu_icon = match s.menu_icon.as_str() {
        "distro" => "дистрибутив",
        "aspire" => "aspire",
        _ => "точки",
    };
    opt_btn(ui, cell(&mut y), "значок меню", menu_icon, Act::SCycle("menu_icon"));
    if i % 2 == 1 {
        y += 32;
    }
    // Los interruptores son más compactos y se distribuyen en tres columnas.
    let toggles: [(&str, bool, &'static str); 8] = [
        ("часы с секундами", s.clock_seconds, "clock_seconds"),
        ("дата в часах", s.clock_date, "clock_date"),
        ("трей клетками", s.tray_pixel, "tray_pixel"),
        // #21: laptop desconectado de la red — batería cargada no necesaria en barra
        ("прятать полную батарею", s.bat_hide_full, "bat_hide_full"),
        ("приватность: микрофон", s.privacy_mic, "privacy_mic"),
        ("камера", s.privacy_cam, "privacy_cam"),
        ("показ экрана", s.privacy_screen, "privacy_screen"),
        ("", false, ""),
    ];
    for (j, (label, on, k)) in toggles.into_iter().enumerate() {
        if !k.is_empty() {
            ui.toggle(R::new(b.x + (j as i32 % 2) * (hw + 12), y + (j as i32 / 2) * 32, hw, 26), label, "", on, Act::SBool(k));
        }
    }
    y += 4 * 32 + 8;
    // panel de control (control.rs): qué baldosas en su fila, por orden de activación
    y = title(ui, b.x, y, b.w, "панель управления — ПКМ по пустому месту бара");
    let n = s.control_tiles.len();
    for (i, (k, label, _)) in crate::control::TILES.iter().enumerate() {
        let on = s.control_tiles.iter().any(|x| x == k);
        // fila llena — los nuevos no se activan
        let can = on || n < crate::control::MAX;
        let r = R::new(col(i as i32 % 3), y + (i as i32 / 3) * 32, cw, 26);
        if can {
            ui.toggle(r, label, "", on, Act::SCtlTile(k));
        } else {
            ui.toggle(r, label, "", false, Act::Block);
        }
    }
    y += crate::control::TILES.len().div_ceil(3) as i32 * 32;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), &crate::tf!("в ряду до {} плиток", "up to {} tiles in the row", "até {} blocos na fileira", crate::control::MAX), t.text_faint);
}

impl App {
    /// arrastramos ficha del módulo: lugar calculado por filas del último frame
    pub fn bar_drag(&mut self, a: &Act, zone: R, press: (f64, f64), x: f64, y: f64) {
        let (x, y) = (x as i32, y as i32);
        if self.st.bar_ed.drag.is_none() {
            let (from, name) = match a {
                Act::SModDrag(si, i) => {
                    let l = [&self.st.set.bar_left, &self.st.set.bar_center, &self.st.set.bar_right][*si];
                    let Some(m) = l.get(*i) else { return };
                    (Some((*si, *i)), m.clone())
                }
                Act::SModNew(id) => (None, id.to_string()),
                _ => return,
            };
            let off = (press.0 as i32 - zone.x, press.1 as i32 - zone.y);
            self.st.bar_ed.drag = Some(BDrag { from, name, x, y, off, target: None, at: std::time::Instant::now() });
        }
        let areas = self.st.bar_ed.areas.get();
        let side = areas.iter().position(|r| R::new(r.x - 8, r.y - 8, r.w + 16, r.h + 16).contains(x as f64, y as f64));
        let target = side.map(|si| {
            let n = self.st.bar_ed.rects.borrow().iter().filter(|(s, _, r)| *s == si && (r.bottom() <= y || (r.y <= y + 2 && r.x + r.w / 2 < x))).count();
            (si, n)
        });
        let Some(d) = self.st.bar_ed.drag.as_mut() else { return };
        (d.x, d.y) = (x, y);
        if d.target != target {
            d.target = target;
            d.at = std::time::Instant::now();
        }
        self.dirty(&SKind::Modal);
    }

    /// soltamos: reubicar (fuera de filas — ficha vuelve a su lugar)
    pub fn bar_drop(&mut self) {
        let Some(d) = self.st.bar_ed.drag.take() else { return };
        if let Some((ts, ti)) = d.target {
            let s = &mut self.st.set;
            if let Some((fs, fi)) = d.from {
                let l = s.side_mut(fs);
                if fi < l.len() {
                    l.remove(fi);
                }
            }
            let l = s.side_mut(ts);
            let ti = ti.min(l.len());
            l.insert(ti, d.name);
            self.settings_changed();
        }
        self.dirty(&SKind::Modal);
    }
}

pub fn tab_music(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let mut y = title(ui, b.x, b.y, b.w, "музыка — эквалайзер, обложки и мини-плеер");
    let hw = (b.w - 12) / 2;
    let eq = if s.media_viz == "off" { "выкл" } else { crate::widgets::name_of(crate::widgets::VIZ_STYLES, &s.media_viz) };
    opt_btn(ui, R::new(b.x, y, hw, 26), "эквалайзер", eq, Act::SCycle("media_viz"));
    opt_btn(ui, R::new(b.x + hw + 12, y, hw, 26), "всплывашка музыки", crate::widgets::name_of(crate::config::MEDIA_VIEWS, &s.media_view), Act::SCycle("media_view"));
    y += 34;
    opt_btn(ui, R::new(b.x, y, hw, 26), "цвет эквалайзера", crate::widgets::name_of(crate::widgets::VIZ_COLORS, &s.media_viz_color), Act::SCycle("media_viz_color"));
    opt_btn(ui, R::new(b.x + hw + 12, y, hw, 26), "обложка", crate::widgets::name_of(crate::widgets::MEDIA_COVERS, &s.media_cover), Act::SCycle("media_cover"));
    y += 34;
    opt_btn(ui, R::new(b.x, y, hw, 26), "размер клетки", &format!("{} px", s.media_viz_cell), Act::SCycle("media_viz_cell"));
    ui.text_in(PX, R::new(b.x + hw + 12, y, hw, 26), "widgets: media · poster · strip · viz · scene", ui.t.text_faint);
    y += 38;
    ui.slider(R::new(b.x, y, hw, 40), "чувствительность", (s.media_viz_sensitivity - 0.2) / 2.8, &format!("{:.1}×", s.media_viz_sensitivity), 20, Act::SSlider("media_viz_sensitivity", 0.2, 3.0, 20));
    ui.slider(R::new(b.x + hw + 12, y, hw, 40), "сглаживание", s.media_viz_smooth / 0.95, &format!("{:.2}", s.media_viz_smooth), 20, Act::SSlider("media_viz_smooth", 0.0, 0.95, 19));
    y += 48;
    ui.toggle(R::new(b.x, y, b.w, 26), "пики", "удерживать маркеры пиков над полосами", s.media_viz_peaks, Act::SBool("media_viz_peaks"));
    y += 34;
    ui.toggle(R::new(b.x, y, hw, 26), "отражение", "зеркальная дорожка под полосами", s.media_viz_reflect, Act::SBool("media_viz_reflect"));
    ui.toggle(R::new(b.x + hw + 12, y, hw, 26), "искры", "короткие вспышки в такт спектру", s.media_viz_sparks, Act::SBool("media_viz_sparks"));
    y += 34;
    ui.toggle(R::new(b.x, y, hw, 26), "temporizador rápido", "10m tea… desde el lanzador", s.media_timer, Act::SBool("media_timer"));
    ui.toggle(R::new(b.x + hw + 12, y, hw, 26), "selector de color", "ecualizador y popups de música", s.media_pick_color, Act::SBool("media_pick_color"));
    y += 34;
    let cover_search = match s.media_cover_search.as_str() {
        "off" => "desactivado",
        "local" => "carpeta local",
        _ => "YouTube",
    };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "búsqueda de portadas", cover_search, Act::SCycle("media_cover_search"));
    y += 34;
    ui.toggle(R::new(b.x, y, hw, 26), "portadas de red", "buscar también en enlaces HTTPS", s.media_art_net, Act::SBool("media_art_net"));
    ui.toggle(R::new(b.x + hw + 12, y, hw, 26), "letras de red", "lrclib.net y archivos .lrc junto al track", s.lyrics_net, Act::SBool("lyrics_net"));
}

#[cfg(test)]
mod tests {
    #[test]
    fn bar_settings_open_on_appearance_controls() {
        assert_eq!(super::BarEd::default().page, 1);
    }
}
