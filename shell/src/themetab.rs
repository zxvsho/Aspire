// Pestaña «color» → «temas» (#8): las propias temas de ~/.config/aspire-shell/themes (bundle.rs) con tarjetas,
// clic aplica, × elimina, el botón guarda el aspecto actual. Los archivos de temas pueden tener decenas de MB
// (imagen de fondo dentro): se leen y escriben en hilos, la respuesta — Msg::Themes.

use crate::app::{App, Msg, SKind, State};
use crate::gfx::{BoxStyle, C, R};
use crate::ui::{Act, Cur, Tone, Ui};
use aspire_px::font::PX;

const COLS: i32 = 4;
const CARD_H: i32 = 58;

pub fn tab(ui: &mut Ui, st: &State, b: R, head_w: i32) {
    let t = ui.t;
    let mut y = crate::settings::title(ui, b.x, b.y, head_w, "свои темы — щелчок применяет");
    ui.button(R::new(b.x, y, 220, 28), "сохранить текущий вид", "save", Tone::Primary, false, true, Act::SCycle("theme_save"));
    ui.cv.text_in(ui.f, PX, R::new(b.x + 232, y, b.w - 232, 28), &st.theme_note, t.text_dim);
    y += 38;
    let cw = (b.w - (COLS - 1) * 8) / COLS;
    // filas, lo que cabe encima de la importación YAML abajo
    let rows = ((b.bottom() - 180 - y) / (CARD_H + 8)).max(1);
    let shown = (rows * COLS) as usize;
    if st.themes.is_empty() {
        ui.text_in(PX, R::new(b.x, y, b.w, 22), "пока пусто — сохрани текущий вид кнопкой выше", t.text_faint);
    }
    for (i, c) in st.themes.iter().take(shown).enumerate() {
        let r = R::new(b.x + (i as i32 % COLS) * (cw + 8), y + (i as i32 / COLS) * (CARD_H + 8), cw, CARD_H);
        let hov = ui.hover(r);
        let card_bg = if c.active { t.selected_fill_on(t.surface) } else { t.surface };
        let card_border = if c.active { card_bg } else if hov { t.red } else { t.border };
        ui.cv.pxbox(r, &BoxStyle::new(card_bg, card_border).bevel(true).shadow(2));
        ui.zone(r, Act::STheme(i), Cur::Pointer);
        // ejemplo: acento en el fondo de su tema (claro o oscuro)
        let sw = R::new(r.x + 8, r.y + 8, r.w - 16, 22);
        let bg = aspire_px::theme::Theme::new(c.accent, 1.0, 1.0, 0.0, 1.0, c.light).panel;
        let ac = C(0xff000000 | c.accent);
        ui.cv.pxbox(sw, &BoxStyle::new(bg, t.border).bevel(true));
        ui.cv.fill(R::new(sw.x + 4, sw.y + 4, sw.w / 2 - 4, sw.h - 8), ac);
        if c.wall {
            ui.cv.icon("image", sw.right() - 18, sw.y + 4, 2, ac);
        }
        // nombre — como lo llamó el propietario, no se traduce
        let name_color = if c.active { t.selected_foreground(card_bg) } else if hov { t.text_hi } else { t.text };
        ui.cv.text_in(ui.f, PX, R::new(r.x + 8, r.y + 34, r.w - 30, 18), &c.name, name_color);
        let x = R::new(r.right() - 22, r.y + 33, 16, 18);
        let xh = ui.hover(x);
        let close_color = if xh { t.ember } else if c.active { name_color } else { t.text_faint };
        ui.cv.icon("close", x.x + 1, x.y + 2, 2, close_color);
        ui.zone(x, Act::SThemeDel(i), Cur::Pointer);
    }
    if st.themes.len() > shown {
        let more = crate::tf!("ещё {} — aspire-shell theme list", "{} more: aspire-shell theme list", "mais {}: aspire-shell theme list", st.themes.len() - shown);
        ui.cv.text_in(ui.f, PX, R::new(b.x, y + rows * (CARD_H + 8), b.w, 18), &more, t.text_faint);
    }
    let import_title = crate::tf!("импорт темы Base16/Base24 из YAML", "import a Base16/Base24 theme from YAML", "importar um tema Base16/Base24 do YAML");
    ui.text_in(PX, R::new(b.x, b.bottom() - 168, b.w, 20), &import_title, t.text);
    // tema base16/base24 desde archivo YAML: ruta + elegir, nombre + importar (guarda y aplica)
    let focused = st.field_focus == Some("yaml_theme");
    let name_focused = st.field_focus == Some("yaml_name_theme");
    let choose = crate::tf!("выбрать", "choose", "escolher");
    let import = crate::tf!("импорт", "import", "importar");
    let path_w = b.w - 84;
    ui.field(R::new(b.x, b.bottom() - 140, path_w, 26), &st.yaml_field, "ruta a archivo base16/base24 (.yaml/.yml)", focused, false, Act::SField("yaml_theme"));
    ui.button(R::new(b.x + path_w + 4, b.bottom() - 140, 80, 26), &choose, "folder", Tone::Plain, false, true, Act::SCycle("theme_base16_pick"));
    let name_w = b.w - 118;
    ui.field(R::new(b.x, b.bottom() - 108, name_w, 26), &st.yaml_name_field, "nombre del tema (vacío = el del YAML)", name_focused, false, Act::SField("yaml_name_theme"));
    ui.button(R::new(b.right() - 110, b.bottom() - 108, 110, 26), &import, "import", Tone::Plain, false, true, Act::SCycle("theme_base16_import"));
    ui.cv.text_in(ui.f, PX, R::new(b.x, b.bottom() - 76, b.w, 20), &st.yaml_theme_note, t.text_dim);
    ui.text_in(PX, R::new(b.x, b.bottom() - 52, b.w, 20), "поделиться своей: aspire-shell theme export ФАЙЛ", t.text_faint);
    ui.text_in(PX, R::new(b.x, b.bottom() - 28, b.w, 20), "поставить чужую: aspire-shell theme import ФАЙЛ или ССЫЛКА", t.text_faint);
}

impl App {
    pub fn theme_base16_pick(&mut self) {
        self.close_modal();
        let tx = self.tx.clone();
        let user_themes = aspire_px::paths::data_dir().join("aspire-shell/themes/base16");
        let from = if user_themes.is_dir() {
            user_themes
        } else {
            aspire_px::paths::data_dirs()
                .into_iter()
                .map(|dir| dir.join("aspire-shell/themes/base16"))
                .find(|dir| dir.is_dir())
                .unwrap_or_else(aspire_px::paths::home)
        };
        let title = crate::tf!("Выбрать тему Base16/Base24 YAML", "Choose a Base16/Base24 YAML theme", "Escolher um tema Base16/Base24 YAML");
        std::thread::spawn(move || {
            let filter = "Temas Base16/Base24 YAML|*.yaml;*.yml";
            let path = crate::proc::files_pick("open", &from, &["--title", &title, "--filter", filter]);
            let _ = tx.send(Msg::Base16Picked(path));
        });
    }

    pub fn theme_base16_picked(&mut self, path: Option<String>) {
        if let Some(path) = path {
            self.st.yaml_field.set(&path);
            // nombre del tema: el declarado en el YAML, si el campo está vacío
            if self.st.yaml_name_field.text.trim().is_empty() {
                if let Ok((Some(n), _)) = crate::base16::load_base16_named(std::path::Path::new(&path)) {
                    self.st.yaml_name_field.set(&n);
                }
            }
        }
        self.st.color_page = 1;
        self.open_settings_tab("color");
    }

    /// list | save | apply | remove (i — tarjeta). La tema lee la configuración desde el disco: primero
    /// se escribe lo que está ahora en memoria
    pub fn theme_do(&mut self, op: &'static str, i: usize) {
        let name = self.st.themes.get(i).map(|c| c.name.clone()).unwrap_or_default();
        if matches!(op, "apply" | "remove") && name.is_empty() {
            return;
        }
        self.save_now();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = match op {
                "apply" => crate::bundle::apply(&name).map(|_| crate::tf!("применена: {}", "applied: {}", "aplicado: {}", name)),
                "remove" => crate::bundle::remove(&name).map(|_| crate::tf!("удалена: {}", "removed: {}", "removido: {}", name)),
                "save" => crate::bundle::save("").map(|n| crate::tf!("сохранена: {}", "saved: {}", "salvo: {}", n)),
                _ => Ok(String::new()),
            };
            let _ = tx.send(Msg::Themes(crate::bundle::cards(), r.unwrap_or_else(|e| e), op == "apply"));
            // tema con imagen — megabytes JSON: la shell no debe mantenerlos
            aspire_px::trim_heap();
        });
    }

    pub fn themes_listed(&mut self, list: Vec<crate::bundle::Card>, note: String, applied: bool) {
        self.st.themes = list;
        self.st.theme_note = note;
        // tema aplicada ya está en el archivo de configuración: releer ahora, sin esperar un tick
        if applied {
            self.check_settings_file();
        }
        self.dirty(&SKind::Modal);
    }
}
