// Ajustes: dibujo de las pestañas sencillas (color, widgets, aspecto, sistema, dock, ventanas,
// capturas y acerca de). Las pestañas más extensas están en sus módulos; los clics se gestionan
// en setclick.rs.

use crate::app::State;
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, C, R};
use crate::settings::{num_btn, opt_btn, title};
use crate::theme::{parse_hex, PRESETS, WHITE};
use crate::ui::{Act, Cur, Tone, Ui};
use crate::widgets::{self, name_of, ANIMS, APPEARS, COLORS, KINDS, SIZES, SOURCES, STYLES};

pub(crate) fn tab_color(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    // три раздела: палитра, свои темы (#8), программы в цветах палитры (#17)
    // кнопки разделов справа налево, каждая по своей надписи (по-английски она короче)
    let mut x = b.right();
    for (i, (name, icon, act)) in [("палитра", "drop", "color_page_pal"), ("темы", "grid", "color_page_themes"), ("программы", "term", "color_page_apps")].into_iter().enumerate().rev() {
        let bw = ui.w(PX, name) + 36;
        x -= bw;
        ui.button(R::new(x, b.y - 3, bw, 22), name, icon, Tone::Ghost, st.color_page == i as u8, true, Act::SCycle(act));
        x -= 6;
    }
    let tw = x - b.x - 6;
    match st.color_page {
        1 => return crate::themetab::tab(ui, st, b, tw),
        2 => return app_themes(ui, st, b, tw),
        _ => {}
    }
    let mut y = title(ui, b.x, b.y, tw, "палитра — красит весь райс");
    let n = PRESETS.len() as i32;
    let cols = ((b.w + 8) / 120).clamp(1, n);
    let rows = (n + cols - 1) / cols;
    let cw = (b.w - (cols - 1) * 8) / cols;
    for (i, p) in PRESETS.iter().enumerate() {
        let col = i as i32 % cols;
        let row = i as i32 / cols;
        let r = R::new(b.x + col * (cw + 8), y + row * 60, cw, 48);
        let sel = s.accent.is_empty() && s.palette == p.id;
        let hov = ui.hover(r);
        ui.cv.pxbox(r, &BoxStyle::new(if sel { t.selection } else { t.surface }, if sel { t.ember } else if hov { t.red } else { t.border }).bevel(true).shadow(2));
        let sw = R::new(r.x + 8, r.y + 6, r.w - 16, 20);
        let c = C(0xff000000 | p.accent);
        ui.cv.pxbox(sw, &BoxStyle::new(c, c.lerp(WHITE, 0.3)).bevel(true));
        ui.text_center(PX, R::new(r.x, r.y + 30, r.w, 16), p.name, if sel { t.text_hi } else { t.text_dim });
        ui.zone(r, Act::SPreset(i), Cur::Pointer);
    }
    y += rows * 60;
    // палитра из обоев: акцент из картинка, от него фон, paneles, ramки y 16 цветов терминала
    let ph = if s.wall_skwd && s.wall_skwd_colors { "палитру ведёт skwd-wall" } else { "акцент из картинки, с новыми обоями — заново" };
    ui.toggle(R::new(b.x, y, b.w, 40), "палитра из обоев", ph, s.wall_accent, Act::SWall("accent"));
    y += 50;
    // схема: какой тон картинки брать
    if s.wall_accent && !(s.wall_skwd && s.wall_skwd_colors) {
        let name = crate::wall::SCHEMES.iter().find(|x| x.0 == s.wall_scheme).map_or("тональная", |x| x.1);
        opt_btn(ui, R::new(b.x, y, b.w, 26), "схема палитры из обоев", name, Act::SWall("scheme"));
        y += 34;
    }
    y = title(ui, b.x, y, b.w, "свой цвет");
    let ok = parse_hex(&st.hex.text).is_some();
    let focused = st.field_focus == Some("hex");
    ui.field(R::new(b.x, y, 200, 30), &st.hex, "#rrggbb", focused, false, Act::SField("hex"));
    if let Some(h) = parse_hex(&st.hex.text) {
        let c = C(0xff000000 | h);
        ui.cv.pxbox(R::new(b.x + 210, y, 30, 30), &BoxStyle::new(c, t.border).bevel(true));
    }
    ui.button(R::new(b.x + 250, y + 2, 110, 26), "применить", "check", Tone::Primary, false, ok, Act::SCycle("hex_apply"));
    y += 36;
    y += 10;
    y = title(ui, b.x, y, b.w, "оттенки");
    // по два ползунка в ряд: цвет фона слева, прозрачность справа
    let hw = (b.w - 24) / 2;
    let (lx, rx) = (b.x, b.x + hw + 24);
    let pct = |v: f32| format!("{:.0}%", v * 100.0);
    ui.slider(R::new(lx, y, hw, 40), "насыщенность фона", s.tint / 2.0, &format!("{:.1}", s.tint), 12, Act::SSlider("tint", 0.0, 2.0, 20));
    ui.slider(R::new(rx, y, hw, 40), "плотность панелей", (s.glass - 0.15) / 0.85, &pct(s.glass), 12, Act::SSlider("glass", 0.15, 1.0, 17));
    y += 50;
    ui.slider(R::new(lx, y, hw, 40), "яркость панелей", s.lift, &pct(s.lift), 12, Act::SSlider("lift", 0.0, 1.0, 20));
    ui.slider(R::new(rx, y, hw, 40), "карточки и графики", (s.inner - 0.2) / 0.8, &pct(s.inner), 12, Act::SSlider("inner", 0.2, 1.0, 16));
    y += 50;
    ui.slider(R::new(lx, y, hw, 40), "затемнение под меню", s.dim / 0.8, &pct(s.dim), 12, Act::SSlider("dim", 0.0, 0.8, 16));
    // тема: тёмная или светлая — та же палитра, весь райс вместе с шеллом
    ui.text_in(PX, R::new(rx, y, hw, 20), "тема", t.text);
    let bw = (hw - 8) / 2;
    ui.button(R::new(rx, y + 20, bw, 24), "тёмная", "moon", Tone::Plain, !s.light, true, Act::SCycle("theme_dark"));
    ui.button(R::new(rx + bw + 8, y + 20, bw, 24), "светлая", "sun", Tone::Plain, s.light, true, Act::SCycle("theme_light"));
    // origen de la paleta: el último tema .yaml importado o el sistema de color del shell
    y += 56;
    // образец
    let r = R::new(b.x, y, b.w, (b.bottom() - y).min(70));
    if r.h > 30 {
        ui.cv.pxbox(r, &BoxStyle::new(t.glass_panel(), t.border));
        let mut x = r.x + 10;
        for c in [t.bg, t.panel, t.surface, t.surface_hi, t.border, t.dim, t.blood, t.red, t.glow, t.ember, t.text_dim, t.text] {
            ui.cv.pxbox(R::new(x, r.y + 10, 26, r.h - 20), &BoxStyle::new(c, t.border));
            x += 32;
        }
    }
}

/// Una app del catálogo: gestionada por recolor (themeApps) o mediante una plantilla.
enum AppRow {
    Managed(&'static str),
    Template(usize),
}

/// Fila del catálogo de apps: categoría, nombre, pista y qué hace el interruptor.
struct AppEntry {
    cat: &'static str,
    name: String,
    hint: String,
    row: AppRow,
}

/// ¿La app está instalada? Por su programa, su carpeta de configuración o la de datos.
pub(crate) fn app_installed(id: &str) -> bool {
    let cfg = aspire_px::paths::config_dir();
    let home = aspire_px::paths::home();
    match id {
        "omp" => crate::proc::have("oh-my-posh") || cfg.join("ohmyposh/aspire-dinamico.omp.json").is_file(),
        "gtk" => cfg.join("gtk-3.0").is_dir() || cfg.join("gtk-4.0").is_dir(),
        "qt" => cfg.join("qt6ct").is_dir() || cfg.join("kdeglobals").exists(),
        "vscode" => crate::recolor_apps::vscode_installed(),
        "firefox" => cfg.join("zen").is_dir() || cfg.join("mozilla/firefox").is_dir() || [".mozilla/firefox", ".librewolf", ".zen", ".floorp"].iter().any(|p| home.join(p).is_dir()),
        "kitty" | "foot" | "alacritty" | "ghostty" => crate::proc::terminal_theme_available(id),
        _ => crate::proc::have(id) || cfg.join(id).is_dir() || aspire_px::paths::data_dir().join(id).is_dir(),
    }
}

/// ¿La app de una plantilla del catálogo está instalada? Existe la primera carpeta de su salida.
fn template_installed(file: &str) -> bool {
    let Some((_, _, _, body)) = crate::catalog::ALL.iter().find(|t| t.0 == file) else { return false };
    let Some(out) = body.lines().find_map(|l| l.split_once("aspire-output:").map(|(_, r)| r.trim())) else { return false };
    let out = out.strip_prefix("~/").map(|r| aspire_px::paths::home().join(r)).unwrap_or_else(|| std::path::PathBuf::from(out));
    [aspire_px::paths::config_dir(), aspire_px::paths::data_dir()].iter().any(|root| {
        out.strip_prefix(root).ok().and_then(|rel| rel.components().next()).is_some_and(|top| root.join(top).is_dir())
    })
}

/// Categorías de integración que se exponen en el panel de color.
fn app_category(id: &str) -> Option<&'static str> {
    match id {
        "kitty" | "foot" | "alacritty" | "ghostty" | "starship" | "omp" => Some("терминалы"),
        "helix" | "zed" | "vscode" => Some("редакторы"),
        "gtk" | "qt" => Some("интерфейс"),
        _ => None,
    }
}

/// Apps instaladas que usan directamente la paleta; no repite plantillas cubiertas por themeApps.
fn app_entries() -> Vec<AppEntry> {
    const ORDER: &[&str] = &["терминалы", "редакторы", "интерфейс"];
    let mut v: Vec<AppEntry> = vec![];
    for (id, name, hint) in crate::config::THEME_APPS {
        let Some(cat) = app_category(id) else { continue };
        if app_installed(id) {
            v.push(AppEntry { cat, name: name.to_string(), hint: hint.to_string(), row: AppRow::Managed(id) });
        }
    }
    for (i, (file, app, hint, _)) in crate::catalog::ALL.iter().enumerate() {
        let Some(cat) = app_category(file) else { continue };
        if crate::config::THEME_APPS.iter().any(|(id, _, _)| id == file) || !template_installed(file) {
            continue;
        }
        v.push(AppEntry { cat, name: app.to_string(), hint: hint.to_string(), row: AppRow::Template(i) });
    }
    v.sort_by_key(|e| ORDER.iter().position(|c| *c == e.cat).unwrap_or(ORDER.len()));
    v
}

/// Apps instaladas a las que se les puede dar la paleta, por categorías: cada interruptor decide si usa
/// los colores de la shell (themeApps para las gestionadas, plantilla activa para las demás).
fn app_themes(ui: &mut Ui, st: &State, b: R, _tw: i32) {
    let t = ui.t;
    let s = &st.set;
    let mut y = b.y;
    let mut last = "";
    let mut terminals_done = false;
    for e in app_entries() {
        if e.cat == "терминалы" {
            if terminals_done { continue; }
            terminals_done = true;
            y = title(ui, b.x, y, b.w, e.cat);
            ui.button(R::new(b.x, y, b.w, 30), &crate::tf!("настроить терминалы", "configure terminals", "configurar terminais"), "term", Tone::Primary, false, true, Act::STab("terminal"));
            y += 34;
            last = e.cat;
            continue;
        }
        if e.cat != last {
            last = e.cat;
            y = title(ui, b.x, y, b.w, e.cat);
        }
        match e.row {
            AppRow::Managed(id) => {
                let on = s.theme_enabled(id);
                ui.toggle(R::new(b.x, y, b.w, 40), &e.name, &e.hint, on, Act::SThemeApp(id));
                y += 46;
                // #31: Nautilus и другие приложения libadwaita — в своём виде, остальной GTK — в палитре
                if id == "gtk" && on {
                    ui.toggle(R::new(b.x, y, b.w, 40), "GTK 4 тоже", "libadwaita: Nautilus, приложения GNOME; выкл — их собственный вид", s.theme_gtk4, Act::SBool("theme_gtk4"));
                    y += 46;
                }
            }
            AppRow::Template(i) => {
                let file = crate::catalog::ALL[i].0;
                let have = st.restyle.tpls.iter().any(|tp| tp.file == file);
                let on = have && !s.templates_off.iter().any(|x| x == file);
                ui.toggle(R::new(b.x, y, b.w, 40), &e.name, &e.hint, on, Act::STplPick(i));
                y += 46;
            }
        }
    }
    // propia paleta starship (#27): aspire no la sobreescribe y lo dice
    for n in crate::restyle::app_notes(&st.restyle) {
        ui.wrap(PX, R::new(b.x, y, b.w, 40), &n, t.text_dim, 2);
        y += 40;
    }
    y += 6;
    y = title(ui, b.x, y, b.w, "свои шаблоны");
    ui.button(R::new(b.x, y, 220, 28), &crate::tf!("добавить шаблон", "add template", "adicionar modelo"), "folder", Tone::Plain, false, true, Act::SCycle("templates_open"));
    ui.button(R::new(b.x + 230, y, 220, 28), "перекрасить сейчас", "reboot", Tone::Plain, false, true, Act::SCycle("theme_rerun"));
    y += 32;
    // что вышло у каждого шаблона en el último restyle
    crate::restyle::draw(ui, st, b, y);
}

pub(crate) fn tab_widgets(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    let y0 = title(ui, b.x, b.y, b.w, "виджеты рабочего стола");
    // список слева
    let lw = 200;
    let mut y = y0;
    for w in &s.widgets {
        let r = R::new(b.x, y, lw, 28);
        let sel = st.sel_widget == w.id;
        ui.button(r, "", "", Tone::Ghost, sel, true, Act::SWidgetSel(w.id));
        let c = if w.on { t.ok } else { t.text_faint };
        ui.cv.fill(R::new(r.x + 8, r.cy() - 3, 6, 6), c);
        let extra = if w.kind == "graph" { format!(" · {}", crate::i18n::tr(name_of(SOURCES, &w.source))) } else { String::new() };
        ui.text_in(PX, R::new(r.x + 22, r.y, r.w - 26, r.h), &format!("{}{}", crate::i18n::tr(name_of(KINDS, &w.kind)), extra), if sel { t.text_hi } else if w.on { t.text } else { t.text_faint });
        y += 30;
    }
    y += 8;
    ui.text_in(PX, R::new(b.x, y, lw, 20), "добавить:", t.text_dim);
    y += 22;
    for (i, (k, n)) in KINDS.iter().enumerate() {
        let r = R::new(b.x + (i as i32 % 2) * (lw / 2 + 2), y + (i as i32 / 2) * 28, lw / 2 - 2, 24);
        ui.button(r, n, "", Tone::Plain, false, true, Act::SWidgetAdd(k));
    }
    // параметры справа
    let px = b.x + lw + 20;
    let pw = b.right() - px;
    let Some(w) = s.widgets.iter().find(|w| w.id == st.sel_widget) else {
        ui.text_in(PX, R::new(px, y0, pw, 20), "выбери виджет слева", t.text_faint);
        return;
    };
    let id = w.id;
    let mut y = y0;
    ui.toggle(R::new(px, y, pw, 26), "показывать", "", w.on, Act::SWidgetOpt(id, "on"));
    y += 34;
    let row = |ui: &mut Ui, y: &mut i32, label: &str, val: &str, key: &'static str| {
        opt_btn(ui, R::new(px, *y, pw, 26), label, val, Act::SWidgetOpt(id, key));
        *y += 30;
    };
    match w.kind.as_str() {
        "graph" => {
            row(ui, &mut y, "источник", name_of(SOURCES, &w.source), "source");
            row(ui, &mut y, "вид графика", name_of(STYLES, &w.style), "style");
            row(ui, &mut y, "анимация", name_of(ANIMS, &w.anim), "anim");
        }
        "net" => {
            row(ui, &mut y, "вид графика", name_of(STYLES, &w.style), "style");
            row(ui, &mut y, "анимация", name_of(ANIMS, &w.anim), "anim");
        }
        "media" | "viz" => row(ui, &mut y, "эквалайзер", name_of(STYLES, &w.style), "style"),
        "script" => {
            // имя файла — как есть, не переводится
            opt_btn(ui, R::new(px, y, pw, 26), "скрипт", if w.source.is_empty() { "—" } else { &w.source }, Act::SWidgetOpt(id, "source"));
            y += 30;
            if crate::plugins::scripts().is_empty() {
                ui.wrap(crate::font::PX, R::new(px, y, pw, 40), "положи исполняемый скрипт в ~/.config/aspire-shell/scripts (как модуль бара)", t.text_faint, 2);
                y += 40;
            }
        }
        _ => {}
    }
    row(ui, &mut y, "размер", name_of(SIZES, &w.size), "size");
    row(ui, &mut y, "цвет", name_of(COLORS, &w.color), "color");
    y += 4;
    ui.toggle(R::new(px, y, if w.kind == "clock" { pw / 3 } else { pw / 2 }, 26), "подложка", "", w.frame, Act::SWidgetOpt(id, "frame"));
    if matches!(w.kind.as_str(), "graph" | "net" | "media" | "viz") {
        ui.toggle(R::new(px + pw / 2, y, pw / 2, 26), "подпись", "", w.label, Act::SWidgetOpt(id, "label"));
    }
    if w.kind == "clock" {
        ui.toggle(R::new(px + pw / 3, y, pw / 3, 26), "секунды", "", w.seconds, Act::SWidgetOpt(id, "seconds"));
        ui.toggle(R::new(px + pw * 2 / 3, y, pw / 3, 26), "дата", "", w.date, Act::SWidgetOpt(id, "date"));
    }
    y += 4;
    ui.toggle(R::new(px, y, pw / 2, 26), "estilo suave", "líneas en vez de píxeles", w.soft, Act::SWidgetOpt(id, "soft"));
    let appear_name = name_of(APPEARS, &w.appear);
    opt_btn(ui, R::new(px + pw / 2, y, pw / 2, 26), "aparición", appear_name, Act::SWidgetOpt(id, "appear"));
    y += 38;
    y += 40;
    let bw = (pw - 12) / 3;
    ui.button(R::new(px, y, bw, 28), "расставить", "drag", Tone::Primary, false, true, Act::SEdit);
    ui.button(R::new(px + bw + 6, y, bw, 28), "на место", "reboot", Tone::Plain, false, true, Act::SResetPos);
    ui.button(R::new(px + 2 * (bw + 6), y, bw, 28), "убрать", "trash", Tone::Danger, false, true, Act::SWidgetDel(id));
    y += 44;
    // для всех виджетов без подложки: читаемы на любых обоях
    y = title(ui, px, y, pw, "без подложки");
    ui.toggle(R::new(px, y, pw, 40), "в тон обоям", "на светлом — тёмный текст с тенью", s.widget_contrast, Act::SBool("widget_contrast"));
}

/// пиксельность одним ползунком: 0 — гладко, 1 — мягче, 2 — только aspire, 3 — всё пиксельное (по умолчанию)
pub(crate) const PIXEL_LEVELS: [&str; 4] = ["гладко", "мягче", "только aspire", "всё пиксельное"];

/// где сейчас ползунок пиксельности: по шрифтам, значкам и курсору (свои сочетания — ближайшее)
pub(crate) fn pixel_level(s: &crate::config::Settings) -> usize {
    let smooth = |f: &str| !f.is_empty() && !font::is_pixel_family(f);
    if smooth(&s.font_shell) {
        0
    } else if !s.icon_pixel || smooth(&s.font_files) || smooth(&s.font_view) {
        1
    } else if smooth(&s.font_ui) {
        2
    } else {
        3
    }
}

pub(crate) fn tab_look(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    // El estilo se comparte entre el shell y los módulos (style.json); un módulo puede tener el suyo.
    let mut y = title(ui, b.x, b.y, b.w, "стиль всех модулей");
    opt_btn(ui, R::new(b.x, y, half, 26), "стиль", if s.preset == "plain" { "нейтральный" } else { "пиксельный" }, Act::SCycle("preset"));
    opt_btn(ui, R::new(b.x + half + 20, y, half, 26), "углы", corners_name(&s.corners), Act::SCycle("corners"));
    y += 34;
    opt_btn(ui, R::new(b.x, y, half, 26), "тень", shadow_name(&s.shadow), Act::SCycle("shadow"));
    let rad = if s.radius < 0 { "как у стиля".to_string() } else { format!("{} px", s.radius) };
    opt_btn(ui, R::new(b.x + half + 20, y, half, 26), "радиус углов", &rad, Act::SCycle("radius"));
    y += 38;
    // Pixelado y modo ligero aparecen primero: son opciones habituales para cambiar el aspecto o reducir carga.
    y = title(ui, b.x, y, b.w, "пиксельность и нагрузка");
    let lvl = pixel_level(s);
    ui.slider(R::new(b.x, y, half, 40), "пиксельность", lvl as f32 / 3.0, PIXEL_LEVELS[lvl], 4, Act::SSlider("pixel_level", 0.0, 3.0, 3));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "лёгкий режим", "без размытия и анимаций", s.lite, Act::SBool("lite"));
    y += 48;
    // размытие рисует композитор (ext-background-effect), каждый кадр; en modo ligero se apaga
    let blur_ok = !s.lite;
    ui.toggle(R::new(b.x, y, half, 26), "размытие под панелями", if s.lite { "apagado por modo ligero" } else { "" }, s.blur_shell && blur_ok, Act::SBool("blur_shell"));
    ui.toggle(R::new(b.x + half + 20, y, half, 26), "размытие под терминалами", if s.lite { "apagado por modo ligero" } else { "" }, s.blur_term && blur_ok, Act::SBool("blur_term"));
    y += 38;
    // анимации — своя вкладка (animtab.rs); развёртка — только шелл
    ui.toggle(R::new(b.x, y, b.w, 26), "строки развёртки на панелях шелла (как на старом мониторе)", "", s.scanlines, Act::SBool("scanlines"));
    y += 34;
    ui.button(R::new(b.x, y, b.w, 28), "цвета для терминалов, GTK и Qt…", "term", Tone::Plain, false, true, Act::SCycle("open_color_apps"));
    y += 40;
    y = title(ui, b.x, y, b.w, "значки программ");
    y = crate::iconsets::draw_icons(ui, st, b, y);
    y = title(ui, b.x, y, b.w, "курсор");
    crate::iconsets::draw_cursors(ui, st, b, y);
}

fn corners_name(id: &str) -> &'static str {
    match id {
        "round" => "redondeadas",
        "square" => "cuadradas",
        _ => "redondeadas",
    }
}

fn shadow_name(id: &str) -> &'static str {
    match id {
        "hard" => "жёсткая",
        "soft" => "мягкая",
        "none" => "нет",
        _ => "как у стиля",
    }
}

/// подпись узора проявления (gfx::Reveal)
pub(crate) fn reveal_name(id: &str) -> &'static str {
    match id {
        "fade" => "плавно",
        "none" => "сразу",
        "scan" => "развёртка",
        "noise" => "шум",
        "wipe" => "диагональ",
        "blocks" => "блоки",
        _ => "дизеринг",
    }
}

pub(crate) fn tab_system(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    // navegador, archivos y editor predeterminados
    let mut y = title(ui, b.x, b.y, b.w, "по умолчанию");
    let br = if s.default_browser.is_empty() {
        "система".to_string()
    } else {
        st.apps.iter().find(|a| a.id == s.default_browser).map(|a| a.name.clone()).unwrap_or_else(|| s.default_browser.clone())
    };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "браузер", &br, Act::SCycle("default_browser"));
    y += 32;
    let files = match s.default_files.as_str() {
        "system" => "система",
        _ => "Aspire Files",
    };
    opt_btn(ui, R::new(lx, y, half, 26), "файлы", files, Act::SCycle("default_files"));
    let editor = st.apps.iter().find(|app| app.id == s.default_editor).map(|app| app.name.as_str()).unwrap_or("система");
    opt_btn(ui, R::new(rx, y, half, 26), &crate::tf!("редактор", "editor", "editor"), editor, Act::SCycle("default_editor"));
    y += 38;
    y = title(ui, b.x, y, b.w, "простой");
    let mins = |m: u32| if m == 0 { "никогда".to_string() } else { crate::tf!("{m} мин", "{m} min", "{m} min") };
    ui.slider(R::new(lx, y, half, 40), "заблокировать через", s.lock_after as f32 / 60.0, &mins(s.lock_after), 12, Act::SSlider("lock_after", 0.0, 60.0, 20));
    ui.slider(R::new(rx, y, half, 40), "погасить экран через", s.screen_off_after as f32 / 60.0, &mins(s.screen_off_after), 12, Act::SSlider("screen_off_after", 0.0, 60.0, 20));
    y += 52;
    ui.toggle(R::new(lx, y, half, 40), "запирать перед сном", "крышка, suspend, таймер системы", s.lock_sleep, Act::SBool("lock_sleep"));
    y += 46;
    y = title(ui, b.x, y, b.w, "приватность камеры");
    let blocked = crate::camera_block::blocked();
    let pending = st.camera_block_pending;
    let label = if pending {
        crate::tf!("ждем подтверждения администратора", "Waiting…", "Aguardando…")
    } else if blocked {
        crate::tf!("разблокировать камеру", "Unblock camera", "Desbloquear câmera")
    } else {
        crate::tf!("блокировать камеру", "Block camera", "Bloquear câmera")
    };
    let hint = if pending {
        crate::tf!("подтверди запрос в окне авторизации", "Confirm the administrator request", "Confirme a solicitação do administrador")
    } else if blocked {
        crate::tf!("блокировка сохраняется", "Software block persists", "Bloqueio por software persistente")
    } else {
        crate::tf!("для блокировки нужны права администратора", "Administrator authorization required", "É necessária autorização do administrador")
    };
    ui.button(R::new(lx, y, half, 30), &label, "camera", Tone::Plain, blocked, !pending, Act::CameraBlock(!blocked));
    ui.text_in(PX, R::new(rx + 4, y + 2, half - 4, 26), &hint, ui.t.text_faint);
    y += 38;
    y = title(ui, b.x, y, b.w, "ночной свет");
    let has = crate::doctor::which("wlsunset");
    let manual = crate::tf!("только вручную", "manual only", "somente manual");
    ui.toggle(R::new(lx, y, half, 40), "ночной свет", if has { &manual } else { "нужен wlsunset" }, s.night, Act::SBool("night"));
    num_btn(ui, R::new(rx, y + 6, half, 26), "temperatura, K", s.num("night_temp"), "night_temp");
    y += 48;
    y = title(ui, b.x, y, b.w, "язык и вход");
    // название языка — на нём самом (не переводится: opt_btn пропускает его через таблицу как есть)
    let lang = if s.lang.is_empty() { "авто" } else { aspire_px::i18n::name(&s.lang) };
    opt_btn(ui, R::new(lx, y, half, 26), "язык", lang, Act::SCycle("lang"));
    ui.toggle(R::new(rx, y, half, 26), "вернуть программы при входе", "", s.session_restore, Act::SBool("session_restore"));
    y += 40;
    y = title(ui, b.x, y, b.w, "быстро");
    let bw = (b.w - 18) / 4;
    for (i, (label, icon, act)) in [("заблокировать", "lock", Act::SCycle("do_lock")), ("микшер", "speaker", Act::STab("sound")), ("процессы", "cpu", Act::SysMon), ("перечитать", "reboot", Act::SCycle("reload"))].into_iter().enumerate() {
        ui.button(R::new(b.x + i as i32 * (bw + 6), y, bw, 28), label, icon, Tone::Plain, false, true, act);
    }
    y += 34;
    // для тех, кто правит руками: файл открывается в редакторе, справка — aspire-shell config
    ui.button(R::new(b.x, y, bw * 2 + 6, 28), "файл настроек", "pen", Tone::Plain, false, true, Act::SCycle("open_config"));
}

/// уведомления: как ведут себя карточки, где они и где громкость с яркостью
pub(crate) fn tab_notif(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = title(ui, b.x, b.y, b.w, "карточки");
    ui.toggle(R::new(lx, y, half, 40), "не беспокоить", "только срочные", s.dnd, Act::SBool("dnd"));
    ui.slider(R::new(rx, y, half, 40), "сколько висит", (s.notif_timeout as f32 - 2.0) / 28.0, &crate::tf!("{} с", "{} s", "{} s", s.notif_timeout), 12, Act::SSlider("notif_timeout", 2.0, 30.0, 14));
    y += 48;
    ui.toggle(R::new(lx, y, half, 40), "картинки в карточках", "значки и превью от программ", s.notif_images, Act::SBool("notif_images"));
    ui.toggle(R::new(rx, y, half, 40), "в записи и трансляциях", "выкл — зрители их не видят", s.notif_cast, Act::SBool("notif_cast"));
    y += 46;
    opt_btn(ui, R::new(lx, y, half, 26), "на экране сразу", &s.notif_max.to_string(), Act::SCycle("notif_max"));
    opt_btn(ui, R::new(rx, y, half, 26), "в истории", &s.notif_history.to_string(), Act::SCycle("notif_history"));
    y += 40;
    y = title(ui, b.x, y, b.w, "где на экране — щёлкни место на схеме");
    // две схемы экрана: углы карточек и места OSD; бар — у своего края, туда не встают
    let mh = crate::screenmap::draw(ui, st, R::new(lx + 6, y + 4, half - 12, 160), crate::screenmap::Pick::Notif);
    crate::screenmap::draw(ui, st, R::new(rx + 6, y + 4, half - 12, 160), crate::screenmap::Pick::Osd);
    y += mh + 8;
    opt_btn(ui, R::new(lx, y, half, 26), "карточки", crate::widgets::name_of(crate::notif::POS, &s.notif_pos), Act::SCycle("notif_pos"));
    opt_btn(ui, R::new(rx, y, half, 26), "громкость и яркость", crate::widgets::name_of(crate::notif::OSD_POS, &s.osd_pos), Act::SCycle("osd_pos"));
    y += 32;
    num_btn(ui, R::new(lx, y, half, 26), "от края", s.num("notif_offset"), "notif_offset");
    if s.osd_pos != "center" {
        num_btn(ui, R::new(rx, y, half, 26), "от края", s.num("osd_offset"), "osd_offset");
    }
    y += 36;
    // яркость: подсветка ноутбука (bright.rs), у настольного монитора её нет
    ui.toggle(R::new(rx, y, half, 40), "яркость на экране", "при смене подсветки ноутбука", s.osd_bright, Act::SBool("osd_bright"));
    y += 50;
    y = title(ui, b.x, y, b.w, "сервер");
    ui.toggle(R::new(lx, y, b.w, 40), "сервер уведомлений aspire", "выкл — mako, dunst и т.п. (после перезапуска шелла)", s.agent_notif, Act::SBool("agent_notif"));
}

pub(crate) fn tab_dock(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "док");
    ui.toggle(R::new(b.x, y, half, 40), "показывать док", "закреплённое и открытые окна", s.dock, Act::SBool("dock"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "прыжок при запуске", "значок подскакивает ступенями", s.dock_bounce, Act::SBool("dock_bounce"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), "открытые программы", "не только закреплённые", s.dock_running, Act::SBool("dock_running"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "подписи", "имя или заголовок окна", s.dock_labels, Act::SBool("dock_labels"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), "кнопка программ", "в начале дока", s.dock_launcher, Act::SBool("dock_launcher"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "корзина", "в конце дока", s.dock_trash, Act::SBool("dock_trash"));
    y += 48;
    let side = match s.dock_side.as_str() {
        "top" => "сверху",
        "left" => "слева",
        "right" => "справа",
        _ => "снизу",
    };
    let hide = match s.dock_hide.as_str() {
        "never" => "никогда (занимает место)",
        "always" => "всегда — выезжает у края",
        _ => "умно — виден на пустом столе",
    };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "край экрана", side, Act::SCycle("dock_side"));
    y += 32;
    opt_btn(ui, R::new(b.x, y, b.w, 26), "прятать", hide, Act::SCycle("dock_hide"));
    y += 32;
    let style = if s.dock_style == "floating" { crate::tf!("плавающий", "floating", "flutuante") } else { crate::tf!("пиксельный", "pixel", "pixel") };
    opt_btn(ui, R::new(b.x, y, b.w, 26), &crate::tf!("стиль дока", "dock style", "estilo do dock"), &style, Act::SCycle("dock_style"));
    y += 32;
    let anim = match s.dock_anim.as_str() {
        "wave" => "волна — соседи тоже растут",
        "lift" => "подъём без роста",
        "none" => "нет",
        _ => "рост и подъём",
    };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "при наведении", anim, Act::SCycle("dock_anim"));
    y += 34;
    y = title(ui, b.x, y, b.w, "efectos de puntero");
    ui.toggle(R::new(b.x, y, half, 40), "onda bajo el puntero", "los iconos vecinos crecen al pasar el ratón", s.dock_wave, Act::SBool("dock_wave"));
    y += 46;
    ui.slider(R::new(b.x, y, half, 40), "intensidad de la onda", s.dock_wave_intensity, &format!("{:.0}%", s.dock_wave_intensity * 100.0), 10, Act::SSlider("dock_wave_intensity", 0.0, 1.0, 9));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "cuentas no leídas", "badge sobre iconos con notificaciones", s.dock_badge, Act::SBool("dock_badge"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), "barra de progreso", "descargas, copias… sobre el icono", s.dock_progress, Act::SBool("dock_progress"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "acciones secundarias", "menú al mantener pulsado / clic derecho", s.dock_actions, Act::SBool("dock_actions"));
    y += 50;
    ui.slider(R::new(b.x, y, b.w, 40), "размер значков", (s.dock_size as f32 - 24.0) / 40.0, &format!("{} px", s.dock_size), 10, Act::SSlider("dock_size", 24.0, 64.0, 10));
    y += 50;
    y = title(ui, b.x, y, b.w, "закреплённые");
    let mut x = b.x;
    for id in s.dock_pins.iter() {
        let Some(a) = st.apps.iter().find(|a| &a.id == id) else { continue };
        let r = R::new(x, y, 30, 30);
        if x + 30 > b.right() {
            break;
        }
        let hov = ui.hover(r);
        ui.cv.pxbox(r, &BoxStyle::new(if hov { t.surface_hi } else { t.surface }, if hov { t.red } else { t.border }));
        ui.app_icon(&a.icon, r.x + 3, r.y + 3, 24, 1.0);
        ui.zone(r, Act::DockPin(id.clone(), 0), Cur::Pointer);
        x += 36;
    }
}

pub(crate) fn tab_windows(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let t = ui.t;
    let mut y = title(ui, b.x, b.y, b.w, "окна: отступы, углы и рамка");
    let nums = [("win_left", "снаружи по горизонтали"), ("win_top", "снаружи по вертикали"), ("win_gap", "между окнами"), ("win_radius", "углы"), ("win_border", "рамка окна")];
    let cw = (b.w - 12) / 2;
    for (i, (k, label)) in nums.into_iter().enumerate() {
        let i = i as i32;
        num_btn(ui, R::new(b.x + i % 2 * (cw + 12), y + i / 2 * 32, cw, 26), label, s.num(k), k);
    }
    y += 40;
    y = title(ui, b.x, y, b.w, "мышь и тачпад");
    ui.toggle(R::new(b.x, y, b.w, 40), "фокус за мышью", "фокус следует за курсором; иначе — щелчок", s.focus_follows_mouse, Act::SBool("focus_follows_mouse"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), "касание — щелчок", "лёгкое касание тачпада", s.touchpad_tap, Act::SBool("touchpad_tap"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "естественная прокрутка", "прокрутка следует за пальцами", s.touchpad_natural, Act::SBool("touchpad_natural"));
    y += 50;
    y = title(ui, b.x, y, b.w, "плавающие окна");
    ui.toggle(R::new(b.x, y, half, 40), "фото и видео", "Telegram, aspire-view, mpv…", s.float_media, Act::SBool("float_media"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "картинка в картинке", "плавающее окно", s.float_pip, Act::SBool("float_pip"));
    y += 46;
    y = title(ui, b.x, y, b.w, "свои программы");
    let focused = st.field_focus == Some("float_apps");
    ui.field(R::new(b.x, y, b.w - 130, 30), &st.float_field, "app-id через запятую: org.telegram.desktop, imv", focused, false, Act::SField("float_apps"));
    ui.button(R::new(b.right() - 120, y + 2, 120, 26), "применить", "check", Tone::Primary, false, true, Act::SCycle("float_apply"));
    y += 40;
    let hint = "app-id окна: mmsg get all-clients · правила пишутся в ~/.config/mango/aspire-rule.toml";
    ui.text_in(PX, R::new(b.x, y, b.w, 20), hint, t.text_faint);
    y += 28;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), "в MangoWM плавающие окна и раскладка задаются также в ~/.config/mango/bind.toml и rule.toml", t.text_faint);
}

pub(crate) fn tab_shots(ui: &mut Ui, st: &State, b: R) {
    let c = &st.shot_cfg;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "куда");
    ui.toggle(R::new(b.x, y, half, 40), "в буфер обмена", "сразу вставляй куда угодно", c.copy, Act::SBool("shot_copy"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "в папку", "файл png с датой в имени", c.save, Act::SBool("shot_save"));
    y += 50;
    let focused = st.field_focus == Some("shot_dir");
    let shown = c.folder().display().to_string().replace(&crate::config::home().to_string_lossy().to_string(), "~");
    let (pick_w, apply_w) = (110, 110);
    ui.field(R::new(b.x, y, b.w - pick_w - apply_w - 16, 30), &st.shot_field, &shown, focused, false, Act::SField("shot_dir"));
    ui.button(R::new(b.right() - apply_w, y + 2, apply_w, 26), "применить", "check", Tone::Primary, false, true, Act::SCycle("shot_dir_apply"));
    ui.button(R::new(b.right() - apply_w - pick_w - 8, y + 2, pick_w, 26), "папка…", "folder", Tone::Plain, false, crate::proc::files_pick_available(), Act::SCycle("shot_dir_pick"));
    y += 46;
    y = title(ui, b.x, y, b.w, "оверлей");
    ui.toggle(R::new(b.x, y, half, 40), "лупа", "пиксели под мышью, ctrl+c — цвет", c.loupe, Act::SBool("shot_loupe"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "уведомление", "с миниатюрой и кнопками", c.notify, Act::SBool("shot_notify"));
    y += 50;
    ui.toggle(
        R::new(b.x, y, b.w, 40),
        &crate::tf!("захватывать панели и меню", "capture shell panels", "capturar painéis e menus"),
        &crate::tf!("оставить их видимыми в готовом снимке", "leave them visible in the screenshot", "mantê-los visíveis na captura"),
        c.capture_panels,
        Act::SBool("shot_panels"),
    );
    y += 46;
    let d = crate::tf!("{} с", "{} s", "{} s", c.delay);
    opt_btn(ui, R::new(b.x, y, b.w, 26), "таймер (кнопка ◷ в оверлее)", &d, Act::SCycle("shot_delay"));
    y += 32;
    let conf = if c.confirm == "instant" { "сразу, как отпустил мышь" } else { "пробелом или enter" };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "снимок", conf, Act::SCycle("shot_confirm"));
    let t = ui.t;
    y = title(ui, b.x, y, b.w, "клавиши");
    for (k, v) in [("print", "область · окно · экран"), ("в оверлее", "1–7 инструменты · tab режим · enter готово · ctrl+s файл")] {
        ui.text_in(PX, R::new(b.x, y, 130, 20), k, t.red);
        ui.text_in(PX, R::new(b.x + 140, y, b.w - 140, 20), v, t.text_dim);
        y += 22;
    }
}

/// Lectura perezosa (sin caché en `State`) de información estática del equipo desde `/proc` y `/sys`.
/// Solo se ejecuta al dibujar la pestaña «характеристики», por lo que no aumenta el uso de RAM en reposo.
fn read_trimmed(path: &str) -> Option<String> {
    let s = std::fs::read_to_string(path).ok()?;
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

fn parse_cpu_model(cpuinfo: &str) -> (Option<String>, usize) {
    let mut model = None;
    let mut cores = None;
    for line in cpuinfo.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let key = k.trim();
        let val = v.trim();
        if model.is_none() && matches!(key, "model name" | "Hardware" | "cpu model") && !val.is_empty() {
            model = Some(val.to_string());
        } else if cores.is_none() && key == "cpu cores" {
            cores = val.parse::<usize>().ok().filter(|n| *n > 0);
        }
        if model.is_some() && cores.is_some() {
            break;
        }
    }
    (model, cores.unwrap_or(0))
}

fn parse_os_release(content: &str) -> Option<String> {
    let mut fallback = None;
    for line in content.lines() {
        if let Some(v) = line.strip_prefix("PRETTY_NAME=") {
            let v = v.trim().trim_matches('"');
            if !v.is_empty() {
                return Some(v.to_string());
            }
        } else if fallback.is_none() {
            if let Some(v) = line.strip_prefix("NAME=") {
                let v = v.trim().trim_matches('"');
                if !v.is_empty() {
                    fallback = Some(v.to_string());
                }
            }
        }
    }
    fallback
}

fn dmi_device() -> Option<String> {
    let valid = |s: &str| {
        let l = s.to_ascii_lowercase();
        !s.is_empty()
            && !l.contains("default string")
            && !l.contains("to be filled")
            && !l.contains("system product name")
            && !l.contains("system manufacturer")
            && l != "none"
    };
    let vendor = read_trimmed("/sys/class/dmi/id/sys_vendor").filter(|s| valid(s));
    let product = read_trimmed("/sys/class/dmi/id/product_name").filter(|s| valid(s));
    match (vendor, product) {
        (Some(v), Some(p)) if p.to_ascii_lowercase().starts_with(&v.to_ascii_lowercase()) => Some(p),
        (Some(v), Some(p)) => Some(format!("{v} {p}")),
        (Some(v), None) => Some(v),
        (None, Some(p)) => Some(p),
        (None, None) => None,
    }
}

fn gpu_driver() -> Option<String> {
    for entry in std::fs::read_dir("/sys/class/drm").ok()?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let uevent = entry.path().join("device/uevent");
        let Ok(content) = std::fs::read_to_string(uevent) else { continue };
        let mut driver = None;
        let mut slot = None;
        for line in content.lines() {
            if let Some(v) = line.strip_prefix("DRIVER=") {
                driver = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("PCI_SLOT_NAME=") {
                slot = Some(v.trim().to_string());
            }
        }
        if let Some(d) = driver.filter(|d| !d.is_empty()) {
            return Some(match slot {
                Some(s) => format!("{d} ({s})"),
                None => d,
            });
        }
    }
    None
}

fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{days} d {hours} h {mins} min")
    } else if hours > 0 {
        format!("{hours} h {mins} min")
    } else {
        format!("{mins} min")
    }
}

#[allow(clippy::too_many_arguments)]
fn stat_card(ui: &mut Ui, r: R, icon: &str, label: &str, value: &str, sub: &str, ratio: f32, col: crate::gfx::C) {
    let t = ui.t;
    ui.cv.pxbox(r, &BoxStyle::new(t.surface, t.border).bevel(true));
    ui.cv.fill(R::new(r.x + 2, r.y + 2, 3, r.h - 4), col);
    ui.cv.icon(icon, r.x + 12, r.y + 10, 2, col);
    ui.text_in(PX, R::new(r.x + 32, r.y + 7, r.w - 40, 20), label, t.text_faint);
    ui.text_in(PX, R::new(r.x + 12, r.y + 30, r.w - 22, 22), value, t.text_hi);
    if !sub.is_empty() {
        ui.text_in(PX, R::new(r.x + 12, r.y + 50, r.w - 22, 18), sub, t.text_dim);
    }
    let bar = R::new(r.x + 12, r.bottom() - 16, r.w - 24, 8);
    ui.cv.gauge(bar, 18, ratio.clamp(0.0, 1.0), col, t.bg.lerp(t.border, 0.35), 2);
}

#[allow(clippy::too_many_arguments)]
fn info_card_row(ui: &mut Ui, x: i32, y: i32, w: i32, icon: &str, label: &str, value: &str, sep: bool) -> i32 {
    let t = ui.t;
    ui.cv.icon(icon, x + 10, y + 5, 2, t.text_faint);
    ui.text_in(PX, R::new(x + 30, y + 2, 148, 22), label, t.text_faint);
    ui.text_in(PX, R::new(x + 184, y + 2, w - 194, 22), value, t.text);
    if sep {
        ui.cv.fill(R::new(x + 10, y + 25, w - 20, 1), t.border.fade(0.45));
    }
    y + 27
}

pub(crate) fn tab_sysinfo(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let mut y = b.y;

    // Lectura bajo demanda: cero caché adicional en `State` (sin impacto en RAM en reposo).
    let (cpu_model, physical_cores) = std::fs::read_to_string("/proc/cpuinfo").ok().map(|s| parse_cpu_model(&s)).unwrap_or((None, 0));
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let cores_txt = if physical_cores > 0 && physical_cores != threads {
        format!("{physical_cores}C / {threads}T")
    } else {
        format!("{threads}T")
    };
    let device = dmi_device();
    let os = std::fs::read_to_string("/etc/os-release").ok().and_then(|s| parse_os_release(&s));
    let kernel = read_trimmed("/proc/sys/kernel/osrelease");
    let host = read_trimmed("/proc/sys/kernel/hostname");
    let uptime = read_trimmed("/proc/uptime")
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .map(|s| format_uptime(s.max(0.0) as u64));
    let gpu = gpu_driver();

    // Banner principal de referencia (sistema, equipo, kernel y uptime)
    let hero = R::new(b.x, y, b.w, 68);
    ui.cv.pxbox(hero, &BoxStyle::new(t.surface_hi, t.red).bevel(true).shadow(2));
    ui.cv.fill(R::new(hero.x + 2, hero.y + 2, 4, hero.h - 4), t.red);
    ui.cv.icon("aspire", hero.x + 16, hero.y + 18, 4, t.red);
    let os_title = os.as_deref().unwrap_or("Linux");
    ui.text_in(font::px(18), R::new(hero.x + 54, hero.y + 11, hero.w - 190, 24), os_title, t.text_hi);
    let sub_line = format!(
        "{} · {}",
        device.as_deref().or(host.as_deref()).unwrap_or("PC"),
        kernel.as_deref().unwrap_or("—")
    );
    ui.text_in(PX, R::new(hero.x + 54, hero.y + 38, hero.w - 190, 20), &sub_line, t.text_dim);
    if let Some(up) = uptime.as_deref() {
        let pill = R::new(hero.right() - 124, hero.y + 21, 112, 26);
        ui.cv.pxbox(pill, &BoxStyle::new(t.bg.lerp(t.surface, 0.5), t.border));
        ui.cv.icon("clock", pill.x + 8, pill.y + 6, 2, t.red);
        ui.text_in(PX, R::new(pill.x + 26, pill.y + 3, pill.w - 30, 20), up, t.text);
    }
    y += 80;

    // Tarjetas 2×2 de rendimiento en vivo (`st.sys.{cpu,mem,swap,disk}` son razones 0.0..=1.0)
    let gap = 10;
    let cw = (b.w - gap) / 2;
    let ch = 92;
    let cpu_pct = (st.sys.cpu * 100.0).clamp(0.0, 100.0);
    let cpu_val = format!("{cpu_pct:.0}%");
    let cpu_sub = if st.sys.temp > 0.0 {
        format!("{cores_txt} · {:.0}°C", st.sys.temp)
    } else {
        cores_txt.clone()
    };
    let cpu_col = if st.sys.temp >= 80.0 || cpu_pct >= 90.0 { t.ember } else { t.red };
    stat_card(ui, R::new(b.x, y, cw, ch), "cpu", "процессор", &cpu_val, &cpu_sub, st.sys.cpu, cpu_col);

    let mem_pct = (st.sys.mem * 100.0).clamp(0.0, 100.0);
    let ram_val = if st.sys.mem_total > 0.0 {
        format!("{:.1} / {:.1} GiB", st.sys.mem_used, st.sys.mem_total)
    } else {
        "—".to_string()
    };
    let ram_sub = format!("{mem_pct:.0}%");
    let ram_col = if mem_pct >= 85.0 { t.ember } else { t.ok };
    stat_card(ui, R::new(b.x + cw + gap, y, b.w - cw - gap, ch), "ram", "оперативная память", &ram_val, &ram_sub, st.sys.mem, ram_col);
    y += ch + gap;

    let disk_pct = (st.sys.disk * 100.0).clamp(0.0, 100.0);
    let disk_val = format!("{disk_pct:.0}%");
    let disk_col = if disk_pct >= 90.0 { t.ember } else { t.warn };
    stat_card(ui, R::new(b.x, y, cw, ch), "grid", "диск /", &disk_val, "root filesystem", st.sys.disk, disk_col);

    let swap_pct = (st.sys.swap * 100.0).clamp(0.0, 100.0);
    let (swap_val, swap_sub, swap_ratio, swap_col) = if st.sys.swap_total > 0.0 {
        (
            format!("{:.1} / {:.1} GiB", st.sys.swap_used, st.sys.swap_total),
            format!("{swap_pct:.0}%"),
            st.sys.swap,
            if swap_pct >= 75.0 { t.ember } else { t.red },
        )
    } else if st.sys.has_gpu && !st.sys.gpu_sleep && (st.sys.gpu_load_available || st.sys.gpu_temp > 0.0) {
        let gpu_val = match (st.sys.gpu_load_available, st.sys.gpu_temp > 0.0) {
            (true, true) => format!("{:.0}% · {:.0}°C", st.sys.gpu_load * 100.0, st.sys.gpu_temp),
            (true, false) => format!("{:.0}%", st.sys.gpu_load * 100.0),
            (false, true) => format!("{:.0}°C", st.sys.gpu_temp),
            (false, false) => "—".into(),
        };
        (
            gpu_val,
            gpu.clone().unwrap_or_else(|| "GPU".into()),
            if st.sys.gpu_load_available { st.sys.gpu_load } else { 0.0 },
            t.red,
        )
    } else {
        ("—".into(), "swap off".into(), 0.0, t.text_faint)
    };
    let right_label = if st.sys.swap_total > 0.0 { "подкачка (swap)" } else { "видеокарта" };
    let right_icon = if st.sys.swap_total > 0.0 { "gauge" } else { "bolt" };
    stat_card(ui, R::new(b.x + cw + gap, y, b.w - cw - gap, ch), right_icon, right_label, &swap_val, &swap_sub, swap_ratio, swap_col);
    y += ch + 14;

    // Tarjeta de referencia de hardware y entorno
    y = title(ui, b.x, y, b.w, "устройство и система");
    let rows_count = 6 + usize::from(device.is_some()) + usize::from(host.is_some()) + usize::from(gpu.is_some());
    let card_h = rows_count as i32 * 27 + 10;
    let card = R::new(b.x, y, b.w, card_h);
    ui.cv.pxbox(card, &BoxStyle::new(t.surface, t.border));
    let mut ry = card.y + 5;
    ry = info_card_row(ui, card.x, ry, card.w, "cpu", "процессор", cpu_model.as_deref().unwrap_or("—"), true);
    if let Some(drv) = gpu.as_deref() {
        let mut metrics = Vec::new();
        if st.sys.has_gpu && !st.sys.gpu_sleep {
            if st.sys.gpu_temp > 0.0 { metrics.push(format!("{:.0}°C", st.sys.gpu_temp)); }
            if st.sys.gpu_load_available { metrics.push(format!("{:.0}%", st.sys.gpu_load * 100.0)); }
        }
        let gpu_txt = if metrics.is_empty() { drv.to_string() } else { format!("{drv} · {}", metrics.join(" · ")) };
        ry = info_card_row(ui, card.x, ry, card.w, "bolt", "видеокарта", &gpu_txt, true);
    }
    if let Some(dev) = device.as_deref() {
        ry = info_card_row(ui, card.x, ry, card.w, "grid", "устройство", dev, true);
    }
    ry = info_card_row(ui, card.x, ry, card.w, "about", "система", os_title, true);
    ry = info_card_row(ui, card.x, ry, card.w, "sliders", "ядро", kernel.as_deref().unwrap_or("—"), true);
    ry = info_card_row(ui, card.x, ry, card.w, "gear", "архитектура", std::env::consts::ARCH, true);
    if let Some(h) = host.as_deref() {
        ry = info_card_row(ui, card.x, ry, card.w, "net", "имя хоста", h, true);
    }
    ry = info_card_row(ui, card.x, ry, card.w, "tile", "композитор", crate::mango::NAME, true);
    let _ = info_card_row(ui, card.x, ry, card.w, "aspire", "оболочка", &format!("aspire-shell {} · {:.1} MB RSS", env!("CARGO_PKG_VERSION"), st.rss), false);
}

pub(crate) fn tab_about(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let mut y = b.y;
    let face = font::px(32);
    ui.text(face, b.x, y, "ASPIRE", t.red);
    y += ui.f.line(face) + 4;
    ui.text_in(PX, R::new(b.x, y, b.w, 20), &crate::tf!("aspire-shell {} · aspire-px {} — лёгкий Wayland-шелл для MangoWM", "aspire-shell {} · aspire-px {} — a light Wayland shell for MangoWM", "aspire-shell {} · aspire-px {} — um shell Wayland leve para MangoWM", env!("CARGO_PKG_VERSION"), aspire_px::VERSION), t.text_dim);
    y += 34;
    let up = st.started.elapsed().as_secs();
    let rows = [
        ("память шелла", crate::tf!("{:.1} МБ", "{:.1} MB", "{:.1} MB", st.rss)),
        ("работает", crate::tf!("{} ч {} мин", "{} h {} min", "{} h {} min", up / 3600, up / 60 % 60)),
        ("композитор", crate::mango::NAME.to_string()),
        ("окон", st.wm.wins.len().to_string()),
        ("уведомлений в истории", st.notifs.history.len().to_string()),
        ("настройки", "~/.config/aspire-shell/shell.json".to_string()),
        ("команды", "aspire-shell msg launcher|power|settings|lock|…".to_string()),
    ];
    for (k, v) in rows {
        ui.text_in(PX, R::new(b.x, y, 200, 22), k, t.text_faint);
        ui.text_in(PX, R::new(b.x + 210, y, b.w - 210, 22), &v, t.text);
        y += 26;
    }
    y += 10;
    // шкала памяти: шелл против бюджета 64 МБ
    ui.cv.gauge(R::new(b.x, y, b.w, 12), 32, (st.rss / 64.0).min(1.0), t.red, t.surface.lerp(t.border, 0.3), 2);
    y += 30;
    let bw = (b.w - 12) / 2;
    ui.button(R::new(b.x, y, bw, 30), "ассистент настроек заново", "about", Tone::Plain, false, true, Act::SCycle("open_welcome"));
    ui.button(R::new(b.x + bw + 12, y, bw, 30), "модули: поставить или убрать", "gear", Tone::Primary, false, true, Act::SCycle("open_setup"));
}

#[cfg(test)]
mod tests {
    #[test]
    fn color_apps_only_expose_shell_components_editors_and_terminals() {
        for id in ["gtk", "qt"] {
            assert_eq!(super::app_category(id), Some("интерфейс"));
        }
        for id in ["kitty", "foot", "alacritty", "ghostty", "starship", "omp"] {
            assert_eq!(super::app_category(id), Some("терминалы"));
        }
        for id in ["wezterm", "tmux"] {
            assert_eq!(super::app_category(id), None);
        }
        for id in ["zed", "vscode", "helix"] {
            assert_eq!(super::app_category(id), Some("редакторы"));
        }
        for id in ["firefox", "btop", "yazi", "mangohud"] {
            assert_eq!(super::app_category(id), None);
        }
    }
}
