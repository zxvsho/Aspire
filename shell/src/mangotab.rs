// Configuración → compilador: ajuste rápido de MangoWM desde la shell.
// Animaciones, radio/marco/espaciados de ventanas y reglas «aplicación → espacio» se escriben
// en fragmentos generados por la shell (aspire-shell.toml / aspire-rule.toml, prefs.rs);
// el diseño de cada espacio se edita directamente en ~/.config/mango/tag.toml (con copia de seguridad).

use crate::app::{App, SKind, State};
use crate::font::PX;
use crate::gfx::R;
use crate::settings::{num_btn, opt_btn, title};
use crate::ui::{Act, Field, Tone, Ui};

/// tipos de animación de ventanas de MangoWM (animation_type_open/close)
pub const ANIM_KINDS: &[&str] = &["slide", "fade", "zoom", "none"];
const ANIM_SPEEDS: &[f32] = &[0.5, 1.0, 1.5, 2.0];
/// diseños que recorre cycle_layout de MangoWM (circle_layout en config/mango/config.toml)
pub const LAYOUTS: &[&str] = &[
    "tile", "scroller", "grid", "monocle", "deck", "center_tile", "right_tile", "vertical_scroller", "vertical_tile", "vertical_grid", "vertical_deck", "dwindle", "fair", "vertical_fair",
];

#[derive(Default)]
pub struct Comp {
    /// diseño de cada espacio (1..9), leído de tag.toml al abrir la pestaña
    pub layouts: Vec<String>,
    /// app-id de la regla nueva («aplicaciones por espacios»)
    pub app_field: Field,
    /// espacio elegido para la regla nueva
    pub tag: i32,
}

fn tag_path() -> std::path::PathBuf {
    crate::config::config_dir().join("mango/tag.toml")
}

fn default_layouts() -> Vec<String> {
    (0..9).map(|_| "dwindle".to_string()).collect()
}

/// "app_id=tag, app_id=tag" → pares; tag fuera de 1..9 o app-id raro se descartan
pub fn parse_app_tags(s: &str) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = Vec::new();
    for part in s.split(',') {
        let Some((id, tag)) = part.split_once('=') else { continue };
        let id = id.trim();
        let Ok(tag) = tag.trim().parse::<i32>() else { continue };
        if id.is_empty() || !(1..=9).contains(&tag) || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
            continue;
        }
        if let Some(e) = out.iter_mut().find(|e| e.0 == id) {
            e.1 = tag;
        } else {
            out.push((id.to_string(), tag));
        }
    }
    out
}

fn app_tags_string(entries: &[(String, i32)]) -> String {
    entries.iter().map(|(id, t)| format!("{id}={t}")).collect::<Vec<_>>().join(",")
}

/// diseños de tag.toml: nueve, los que falten quedan «dwindle»
pub fn parse_layouts(text: &str) -> Vec<String> {
    let mut out = default_layouts();
    let mut id: Option<i32> = None;
    for line in text.lines() {
        let l = line.trim();
        if l == "[[rule.tag_rule]]" {
            id = None;
        } else if let Some(v) = l.strip_prefix("id").map(str::trim_start).and_then(|r| r.strip_prefix('=')).and_then(|v| v.trim().parse::<i32>().ok()) {
            id = Some(v);
        } else if let Some(v) = l.strip_prefix("layout_name").and_then(|r| r.split_once('=')).map(|(_, v)| v.trim().trim_matches('"')) {
            if let Some(i) = id.filter(|i| (1..=9).contains(i)) {
                out[(i - 1) as usize] = v.to_string();
            }
        }
    }
    out
}

/// pone el diseño del espacio id conservando el resto del archivo; si falta la sección, la añade
pub fn set_layout(text: &str, id: i32, layout: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let val = |l: &str| l.split_once('=').map(|(_, v)| v.trim().to_string());
    let mut bounds: Vec<(i32, usize, usize)> = Vec::new(); // (id, inicio, fin)
    let mut start: Option<usize> = None;
    let mut cur: i32 = 0;
    for (i, l) in lines.iter().enumerate() {
        if l.trim() == "[[rule.tag_rule]]" {
            if let Some(s0) = start.take() {
                bounds.push((cur, s0, i));
            }
            start = Some(i);
            cur = 0;
        } else if start.is_some() && cur == 0 && l.trim_start().starts_with("id") {
            if let Some(v) = val(l).and_then(|v| v.parse::<i32>().ok()) {
                cur = v;
            }
        }
    }
    if let Some(s0) = start {
        bounds.push((cur, s0, lines.len()));
    }
    match bounds.iter().find(|b| b.0 == id) {
        Some(&(_, s0, e0)) => {
            let at = (s0..e0).find(|&i| lines[i].trim_start().starts_with("layout_name"));
            match at {
                Some(i) => lines[i] = format!("layout_name = \"{layout}\""),
                None => {
                    let at = (s0..e0).find(|&i| lines[i].trim_start().starts_with("id")).map(|i| i + 1).unwrap_or(s0 + 1);
                    lines.insert(at, format!("layout_name = \"{layout}\""));
                }
            }
        }
        None => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push("[[rule.tag_rule]]".into());
            lines.push(format!("id = {id}"));
            lines.push(format!("layout_name = \"{layout}\""));
        }
    }
    lines.join("\n") + "\n"
}

fn generated_layouts(layouts: &[String]) -> String {
    let mut s = String::from("# written by aspire-shell (settings → compositor); loaded from config.toml\n");
    for (i, l) in layouts.iter().enumerate() {
        s += &format!("\n[[rule.tag_rule]]\nid = {}\nlayout_name = \"{l}\"\n", i + 1);
    }
    s
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let t = ui.t;
    let c = &st.comp;
    let half = (b.w - 12) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "анимации композитора");
    ui.toggle(R::new(b.x, y, half, 40), "анимации окон", "", s.mango_anim, Act::Comp("anim"));
    let kind_name = match s.mango_anim_kind.as_str() {
        "fade" => "затухание",
        "zoom" => "увеличение",
        "none" => "нет",
        _ => "скольжение",
    };
    opt_btn(ui, R::new(b.x + half + 12, y + 6, half, 26), "тип анимации", kind_name, Act::Comp("anim_kind"));
    y += 46;
    let speed = ANIM_SPEEDS.iter().copied().find(|v| (v - s.mango_anim_speed).abs() < 0.01).unwrap_or(1.0);
    opt_btn(ui, R::new(b.x, y, half, 26), "скорость анимации", &crate::tf!("×{}", "×{}", "×{}", speed), Act::Comp("anim_speed"));
    ui.text_in(PX, R::new(b.x + half + 20, y + 2, half - 8, 22), "это анимации окон MangoWM, не панелей шелла", t.text_faint);
    y += 40;
    y = title(ui, b.x, y, b.w, "окна: быстро");
    num_btn(ui, R::new(b.x, y, half, 26), "углы", s.num("win_radius"), "win_radius");
    num_btn(ui, R::new(b.x + half + 12, y, half, 26), "рамка окна", s.num("win_border"), "win_border");
    y += 32;
    num_btn(ui, R::new(b.x, y, half, 26), "между окнами", s.num("win_gap"), "win_gap");
    num_btn(ui, R::new(b.x + half + 12, y, half, 26), "снаружи по горизонтали", s.num("win_left"), "win_left");
    y += 32;
    num_btn(ui, R::new(b.x, y, half, 26), "снаружи по вертикали", s.num("win_top"), "win_top");
    y += 40;
    y = title(ui, b.x, y, b.w, "дизайны пространств");
    let layouts = if c.layouts.len() == 9 { &c.layouts } else { &default_layouts() };
    let common = layouts.iter().all(|l| l == &layouts[0]);
    let all_val = if common { layouts[0].clone() } else { crate::i18n::tr("разные").to_string() };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "все пространства сразу", &all_val, Act::Comp("layout_all"));
    y += 32;
    for (i, l) in layouts.iter().enumerate() {
        let key: &'static str = ["tag1", "tag2", "tag3", "tag4", "tag5", "tag6", "tag7", "tag8", "tag9"][i];
        let n = (i + 1) as i32;
        opt_btn(ui, R::new(b.x, y, b.w, 26), &crate::tf!("пространство {}", "workspace {}", "espaço {}", n), l, Act::Comp(key));
        y += 30;
    }
    y += 6;
    y = title(ui, b.x, y, b.w, "приложения по пространствам");
    let focused = st.field_focus == Some("app_rule");
    let tag = if (1..=9).contains(&c.tag) { c.tag } else { 1 };
    ui.field(R::new(b.x, y, b.w - 350, 28), &c.app_field, "app-id", focused, false, Act::SField("app_rule"));
    opt_btn(ui, R::new(b.x + b.w - 340, y + 1, 170, 26), "пространство", &tag.to_string(), Act::Comp("rule_tag"));
    ui.button(R::new(b.right() - 160, y + 1, 160, 26), "добавить", "plus", Tone::Primary, false, !c.app_field.text.trim().is_empty(), Act::Comp("rule_add"));
    y += 36;
    for (i, (id, tg)) in parse_app_tags(&s.app_tags).into_iter().enumerate() {
        opt_btn(ui, R::new(b.x, y, b.w, 26), &id, &crate::tf!("пространство {}", "workspace {}", "espaço {}", tg), Act::CompDel(i));
        y += 30;
    }
    y += ui.wrap(PX, R::new(b.x, y, b.w, 36), "щелчок по строке — следующее пространство; после девятого строка убирается. Правила пишутся в ~/.config/mango/aspire-rule.toml", t.text_faint, 2);
    y += 8;
    y = title(ui, b.x, y, b.w, "фокус и ввод");
    ui.toggle(R::new(b.x, y, b.w, 40), "фокус за мышью", "окно под курсором получает клавиатуру; без него — по щелчку", s.focus_follows_mouse, Act::SBool("focus_follows_mouse"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), "касание — щелчок", "лёгкое касание тачпада", s.touchpad_tap, Act::SBool("touchpad_tap"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), "естественная прокрутка", "тачпад листает, как телефон", s.touchpad_natural, Act::SBool("touchpad_natural"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("warp cursor", "Warp cursor", "Mover cursor"), &crate::tf!("warp_cursor", "warp_cursor", "warp_cursor"), s.mango_warp_cursor, Act::Comp("warp_cursor"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), &crate::tf!("focus on activate", "Focus on activate", "Foco ao ativar"), &crate::tf!("focus_on_activate", "focus_on_activate", "focus_on_activate"), s.mango_focus_on_activate, Act::Comp("focus_on_activate"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("cross monitor", "Cross monitor focus", "Foco entre monitores"), &crate::tf!("focus_cross_monitor", "focus_cross_monitor", "focus_cross_monitor"), s.mango_focus_cross_monitor, Act::Comp("focus_cross_monitor"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), &crate::tf!("cross tag", "Cross tag focus", "Foco entre espaços"), &crate::tf!("focus_cross_tag", "focus_cross_tag", "focus_cross_tag"), s.mango_focus_cross_tag, Act::Comp("focus_cross_tag"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("numlock on", "NumLock on start", "NumLock ao iniciar"), &crate::tf!("numlock_on", "numlock_on", "numlock_on"), s.mango_numlock, Act::Comp("numlock"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), &crate::tf!("disable while typing", "Disable while typing", "Desativar ao digitar"), &crate::tf!("trackpad_disable_while_typing", "trackpad_disable_while_typing", "trackpad_disable_while_typing"), s.mango_trackpad_dwt, Act::Comp("trackpad_dwt"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("mouse natural scroll", "Mouse natural scroll", "Rolagem natural mouse"), &crate::tf!("mouse_natural_scrolling", "mouse_natural_scrolling", "mouse_natural_scrolling"), s.mango_mouse_natural, Act::Comp("mouse_natural"));
    y += 52;
    y = title(ui, b.x, y, b.w, &crate::tf!("effects and borders", "Effects & borders", "Efeitos e bordas"));
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("window blur", "Window blur", "Desfoque de janelas"), &crate::tf!("blur", "blur", "blur"), s.mango_blur, Act::Comp("blur"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), &crate::tf!("layer blur", "Layer blur", "Desfoque de camadas"), &crate::tf!("blur_layer", "blur_layer", "blur_layer"), s.mango_blur_layer, Act::Comp("blur_layer"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("shadows", "Window shadows", "Sombras de janelas"), &crate::tf!("shadows", "shadows", "shadows"), s.mango_shadows, Act::Comp("shadows"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), &crate::tf!("smart gaps", "Smart gaps", "Gaps inteligentes"), &crate::tf!("smart_gaps", "smart_gaps", "smart_gaps"), s.mango_smart_gaps, Act::Comp("smart_gaps"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("no border single", "No border if single", "Sem borda (1 janela)"), &crate::tf!("no_border_when_single", "no_border_when_single", "no_border_when_single"), s.mango_no_border_single, Act::Comp("no_border_single"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), &crate::tf!("no radius single", "No radius if single", "Sem raio (1 janela)"), &crate::tf!("no_radius_when_single", "no_radius_when_single", "no_radius_when_single"), s.mango_no_radius_single, Act::Comp("no_radius_single"));
    y += 52;
    y = title(ui, b.x, y, b.w, &crate::tf!("windows behavior", "Window behavior", "Comportamento"));
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("floating snap", "Floating snap", "Encaixe flutuante"), &crate::tf!("enable_floating_snap", "enable_floating_snap", "enable_floating_snap"), s.mango_floating_snap, Act::Comp("floating_snap"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), &crate::tf!("drag tile to tile", "Drag tile to tile", "Arrastar entre ladrilhos"), &crate::tf!("drag_tile_to_tile", "drag_tile_to_tile", "drag_tile_to_tile"), s.mango_drag_tile, Act::Comp("drag_tile"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("new is master", "New window is master", "Nova janela é mestre"), &crate::tf!("new_is_master", "new_is_master", "new_is_master"), s.mango_new_is_master, Act::Comp("new_is_master"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), &crate::tf!("single scratchpad", "Single scratchpad", "Scratchpad único"), &crate::tf!("single_scratchpad", "single_scratchpad", "single_scratchpad"), s.mango_single_scratchpad, Act::Comp("single_scratchpad"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("scroller center", "Scroller focus center", "Centralizar no scroller"), &crate::tf!("scroller_focus_center", "scroller_focus_center", "scroller_focus_center"), s.mango_scroller_center, Act::Comp("scroller_center"));
}

impl App {
    /// leer tag.toml al abrir la pestaña «compilador»
    pub fn comp_open(&mut self) {
        let text = std::fs::read_to_string(tag_path()).unwrap_or_default();
        self.st.comp.layouts = parse_layouts(&text);
        if !(1..=9).contains(&self.st.comp.tag) {
            self.st.comp.tag = 1;
        }
    }

    fn comp_write_layouts(&mut self) {
        let path = tag_path();
        if let Some(dir) = path.parent() {
            if std::fs::create_dir_all(dir).is_err() {
                return;
            }
        }
        let existed = path.exists();
        let mut text = std::fs::read_to_string(&path).unwrap_or_else(|_| generated_layouts(&self.st.comp.layouts));
        if existed {
            let backup = path.with_file_name("tag.toml.bak-aspire-shell");
            if !backup.exists() {
                let _ = std::fs::copy(&path, &backup);
            }
        }
        for (i, l) in self.st.comp.layouts.iter().enumerate() {
            text = set_layout(&text, (i + 1) as i32, l);
        }
        if crate::config::write_atomic(&path, &text).is_ok() {
            crate::mango::run("reload_config");
        }
    }

    fn comp_next_layout(cur: &str) -> String {
        let i = LAYOUTS.iter().position(|l| *l == cur).map(|i| (i + 1) % LAYOUTS.len()).unwrap_or(0);
        LAYOUTS[i].to_string()
    }

    /// clics de la pestaña «compilador»; true — procesado
    pub fn comp_click(&mut self, a: &Act) -> bool {
        match a {
            Act::CompDel(i) => {
                let mut entries = parse_app_tags(&self.st.set.app_tags);
                if let Some(e) = entries.get_mut(*i) {
                    if e.1 >= 9 {
                        entries.remove(*i);
                    } else {
                        e.1 += 1;
                    }
                    self.st.set.app_tags = app_tags_string(&entries);
                    self.settings_changed();
                }
                true
            }
            Act::Comp(key) => {
                match *key {
                    "anim" => {
                        self.st.set.mango_anim = !self.st.set.mango_anim;
                        self.settings_changed();
                    }
                    "blur" => {
                        self.st.set.mango_blur = !self.st.set.mango_blur;
                        self.settings_changed();
                    }
                    "blur_layer" => {
                        self.st.set.mango_blur_layer = !self.st.set.mango_blur_layer;
                        self.settings_changed();
                    }
                    "shadows" => {
                        self.st.set.mango_shadows = !self.st.set.mango_shadows;
                        self.settings_changed();
                    }
                    "no_border_single" => {
                        self.st.set.mango_no_border_single = !self.st.set.mango_no_border_single;
                        self.settings_changed();
                    }
                    "no_radius_single" => {
                        self.st.set.mango_no_radius_single = !self.st.set.mango_no_radius_single;
                        self.settings_changed();
                    }
                    "smart_gaps" => {
                        self.st.set.mango_smart_gaps = !self.st.set.mango_smart_gaps;
                        self.settings_changed();
                    }
                    "warp_cursor" => {
                        self.st.set.mango_warp_cursor = !self.st.set.mango_warp_cursor;
                        self.settings_changed();
                    }
                    "focus_cross_monitor" => {
                        self.st.set.mango_focus_cross_monitor = !self.st.set.mango_focus_cross_monitor;
                        self.settings_changed();
                    }
                    "focus_cross_tag" => {
                        self.st.set.mango_focus_cross_tag = !self.st.set.mango_focus_cross_tag;
                        self.settings_changed();
                    }
                    "focus_on_activate" => {
                        self.st.set.mango_focus_on_activate = !self.st.set.mango_focus_on_activate;
                        self.settings_changed();
                    }
                    "floating_snap" => {
                        self.st.set.mango_floating_snap = !self.st.set.mango_floating_snap;
                        self.settings_changed();
                    }
                    "drag_tile" => {
                        self.st.set.mango_drag_tile = !self.st.set.mango_drag_tile;
                        self.settings_changed();
                    }
                    "new_is_master" => {
                        self.st.set.mango_new_is_master = !self.st.set.mango_new_is_master;
                        self.settings_changed();
                    }
                    "single_scratchpad" => {
                        self.st.set.mango_single_scratchpad = !self.st.set.mango_single_scratchpad;
                        self.settings_changed();
                    }
                    "scroller_center" => {
                        self.st.set.mango_scroller_center = !self.st.set.mango_scroller_center;
                        self.settings_changed();
                    }
                    "numlock" => {
                        self.st.set.mango_numlock = !self.st.set.mango_numlock;
                        self.settings_changed();
                    }
                    "trackpad_dwt" => {
                        self.st.set.mango_trackpad_dwt = !self.st.set.mango_trackpad_dwt;
                        self.settings_changed();
                    }
                    "mouse_natural" => {
                        self.st.set.mango_mouse_natural = !self.st.set.mango_mouse_natural;
                        self.settings_changed();
                    }
                    "anim_kind" => {
                        let cur = self.st.set.mango_anim_kind.clone();
                        let i = ANIM_KINDS.iter().position(|k| *k == cur).map(|i| (i + 1) % ANIM_KINDS.len()).unwrap_or(0);
                        self.st.set.mango_anim_kind = ANIM_KINDS[i].into();
                        self.settings_changed();
                    }
                    "anim_speed" => {
                        let cur = self.st.set.mango_anim_speed;
                        let i = ANIM_SPEEDS.iter().position(|v| (v - cur).abs() < 0.01).map(|i| (i + 1) % ANIM_SPEEDS.len()).unwrap_or(1);
                        self.st.set.mango_anim_speed = ANIM_SPEEDS[i];
                        self.settings_changed();
                    }
                    "layout_all" => {
                        if self.st.comp.layouts.len() != 9 {
                            self.comp_open();
                        }
                        let next = Self::comp_next_layout(&self.st.comp.layouts[0]);
                        self.st.comp.layouts = vec![next; 9];
                        self.comp_write_layouts();
                    }
                    k if k.starts_with("tag") => {
                        if self.st.comp.layouts.len() != 9 {
                            self.comp_open();
                        }
                        if let Ok(n) = k[3..].parse::<usize>() {
                            if (1..=9).contains(&n) {
                                let next = Self::comp_next_layout(&self.st.comp.layouts[n - 1].clone());
                                self.st.comp.layouts[n - 1] = next;
                                self.comp_write_layouts();
                            }
                        }
                    }
                    "rule_tag" => {
                        let t = if (1..=9).contains(&self.st.comp.tag) { self.st.comp.tag } else { 1 };
                        self.st.comp.tag = t % 9 + 1;
                    }
                    "rule_add" => {
                        let id = self.st.comp.app_field.text.trim().to_string();
                        let tag = if (1..=9).contains(&self.st.comp.tag) { self.st.comp.tag } else { 1 };
                        if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
                            let mut entries = parse_app_tags(&self.st.set.app_tags);
                            entries.retain(|e| e.0 != id);
                            entries.push((id, tag));
                            self.st.set.app_tags = app_tags_string(&entries);
                            self.st.comp.app_field.text.clear();
                            self.st.field_focus = None;
                            self.settings_changed();
                        }
                    }
                    _ => return false,
                }
                self.dirty(&SKind::Modal);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_parse_and_replace_keep_the_rest_of_the_file() {
        let text = "# mío\n[[rule.tag_rule]]\nid = 2\nlayout_name = \"tile\"\nfoo = 1\n\n[[rule.tag_rule]]\nid = 1\nlayout_name = \"grid\"\n";
        let ls = parse_layouts(text);
        assert_eq!(ls[0], "grid");
        assert_eq!(ls[1], "tile");
        assert_eq!(ls[8], "dwindle");
        let out = set_layout(text, 2, "scroller");
        assert!(out.contains("layout_name = \"scroller\""));
        assert!(out.contains("foo = 1"));
        assert!(out.contains("layout_name = \"grid\""));
        let out = set_layout(&out, 9, "monocle");
        assert!(out.contains("id = 9\nlayout_name = \"monocle\""));
        assert_eq!(parse_layouts(&out)[8], "monocle");
    }

    #[test]
    fn app_tag_rules_parse_validate_and_roundtrip() {
        let es = parse_app_tags("kitty=2, org.telegram.desktop=5, malo=0, sin-tag=x, kitty=3");
        assert_eq!(es, vec![("kitty".to_string(), 3), ("org.telegram.desktop".to_string(), 5)]);
        assert_eq!(app_tags_string(&es), "kitty=3,org.telegram.desktop=5");
    }
}
