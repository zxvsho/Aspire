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
    /// diseños por salida: None hereda el diseño global del espacio
    pub output_layouts: std::collections::BTreeMap<String, Vec<Option<String>>>,
    /// monitor seleccionado en el editor de diseños
    pub output: String,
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
    let lines = text.lines().collect::<Vec<_>>();
    for range in rule_ranges(&lines) {
        if (range.0 + 1..range.1).any(|i| value(lines[i], "monitor_name").is_some()) {
            continue;
        }
        let id = (range.0 + 1..range.1).find_map(|i| value(lines[i], "id").and_then(|v| v.parse::<usize>().ok()));
        let layout = (range.0 + 1..range.1).find_map(|i| value(lines[i], "layout_name"));
        if let (Some(id), Some(layout)) = (id.filter(|i| (1..=9).contains(i)), layout) {
            out[id - 1] = layout;
        }
    }
    out
}

/// pone el diseño del espacio id conservando el resto del archivo; si falta la sección, la añade
pub fn set_layout(text: &str, id: i32, layout: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let refs = lines.iter().map(String::as_str).collect::<Vec<_>>();
    match rule_ranges(&refs).into_iter().find(|range| global_rule_has(&refs, *range, id)) {
        Some((s0, e0)) => {
            let at = (s0 + 1..e0).find(|&i| value(&lines[i], "layout_name").is_some());
            match at {
                Some(i) => lines[i] = format!("layout_name = \"{layout}\""),
                None => {
                    let at = (s0 + 1..e0).find(|&i| value(&lines[i], "id").is_some()).map(|i| i + 1).unwrap_or(s0 + 1);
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

fn value(line: &str, key: &str) -> Option<String> {
    let (name, value) = line.trim().split_once('=')?;
    (name.trim() == key).then(|| value.trim().trim_matches('"').to_string())
}

fn rule_ranges(lines: &[&str]) -> Vec<(usize, usize)> {
    let starts = lines.iter().enumerate().filter_map(|(i, line)| (line.trim() == "[[rule.tag_rule]]").then_some(i)).collect::<Vec<_>>();
    starts.iter().enumerate().map(|(i, start)| (*start, starts.get(i + 1).copied().unwrap_or(lines.len()))).collect()
}

fn rule_has(lines: &[&str], range: (usize, usize), id: i32, output: &str) -> bool {
    let mut rule_id = None;
    let mut monitor = None;
    for line in &lines[range.0 + 1..range.1] {
        if let Some(v) = value(line, "id").and_then(|v| v.parse::<i32>().ok()) {
            rule_id = Some(v);
        } else if let Some(v) = value(line, "monitor_name") {
            monitor = Some(v);
        }
    }
    rule_id == Some(id) && monitor.as_deref() == Some(output)
}

fn global_rule_has(lines: &[&str], range: (usize, usize), id: i32) -> bool {
    let mut rule_id = None;
    let mut monitor = false;
    for line in &lines[range.0 + 1..range.1] {
        if let Some(v) = value(line, "id").and_then(|v| v.parse::<i32>().ok()) {
            rule_id = Some(v);
        }
        monitor |= value(line, "monitor_name").is_some();
    }
    rule_id == Some(id) && !monitor
}

fn valid_output(output: &str) -> bool {
    !output.is_empty() && output.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}

/// Lee reglas de Mango limitadas a una salida; los tags sin excepción heredan el diseño global.
pub fn parse_output_layouts(text: &str) -> std::collections::BTreeMap<String, Vec<Option<String>>> {
    let lines = text.lines().collect::<Vec<_>>();
    let mut out = std::collections::BTreeMap::new();
    for range in rule_ranges(&lines) {
        let mut id = None;
        let mut output = None;
        let mut layout = None;
        for line in &lines[range.0 + 1..range.1] {
            if let Some(v) = value(line, "id").and_then(|v| v.parse::<usize>().ok()) {
                id = Some(v);
            } else if let Some(v) = value(line, "monitor_name") {
                output = Some(v);
            } else if let Some(v) = value(line, "layout_name") {
                layout = Some(v);
            }
        }
        let (Some(id), Some(output), Some(layout)) = (id, output, layout) else { continue };
        if !(1..=9).contains(&id) || !valid_output(&output) || !LAYOUTS.contains(&layout.as_str()) {
            continue;
        }
        let layouts = out.entry(output).or_insert_with(|| vec![None; 9]);
        layouts[id - 1] = Some(layout);
    }
    out
}

/// Cambia solo el layout de la regla id+monitor, conservando el resto de tag.toml.
pub fn set_output_layout(text: &str, output: &str, id: usize, layout: &str) -> String {
    if !valid_output(output) || !(1..=9).contains(&id) || !LAYOUTS.contains(&layout) {
        return text.to_string();
    }
    let mut lines = text.lines().map(str::to_string).collect::<Vec<_>>();
    let refs = lines.iter().map(String::as_str).collect::<Vec<_>>();
    let range = rule_ranges(&refs).into_iter().find(|r| rule_has(&refs, *r, id as i32, output));
    if let Some((start, end)) = range {
        if let Some(i) = (start + 1..end).find(|i| value(&lines[*i], "layout_name").is_some()) {
            lines[i] = format!("layout_name = \"{layout}\"");
        } else {
            lines.insert(end, format!("layout_name = \"{layout}\""));
        }
    } else {
        if lines.last().is_some_and(|line| !line.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.extend([
            "[[rule.tag_rule]]".into(),
            format!("id = {id}"),
            format!("monitor_name = \"{output}\""),
            format!("layout_name = \"{layout}\""),
        ]);
    }
    lines.join("\n") + "\n"
}

/// Quita únicamente los overrides de layout de una salida; otras propiedades de sus reglas siguen intactas.
pub fn clear_output_layouts(text: &str, output: &str) -> String {
    if !valid_output(output) {
        return text.to_string();
    }
    let lines = text.lines().map(str::to_string).collect::<Vec<_>>();
    let refs = lines.iter().map(String::as_str).collect::<Vec<_>>();
    let ranges = rule_ranges(&refs);
    let mut clear = std::collections::HashSet::new();
    for range in ranges {
        if rule_has(&refs, range, 1, output)
            || (2..=9).any(|id| rule_has(&refs, range, id, output))
        {
            clear.extend((range.0 + 1..range.1).filter(|i| value(&lines[*i], "layout_name").is_some()));
        }
    }
    lines.into_iter().enumerate().filter_map(|(i, line)| (!clear.contains(&i)).then_some(line)).collect::<Vec<_>>().join("\n") + "\n"
}

fn monitor_names(st: &State) -> Vec<String> {
    let mut names = Vec::new();
    for name in st.wm.ws.iter().map(|ws| ws.output.as_str()).chain(st.disp.outs.iter().map(|out| out.name.as_str())) {
        if !name.is_empty() && !names.iter().any(|known| known == name) {
            names.push(name.to_string());
        }
    }
    names
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let t = ui.t;
    let c = &st.comp;
    let half = (b.w - 12) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "анимации композитора");
    ui.button(R::new(b.x, y, half, 28), &crate::tf!("vista general", "overview", "visão geral"), "grid", Tone::Primary, false, true, Act::Comp("overview_now"));
    ui.button(R::new(b.x + half + 12, y, half, 28), &crate::tf!("recargar mango", "reload config", "recarregar mango"), "reboot", Tone::Plain, false, true, Act::Comp("reload_now"));
    y += 36;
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
    ui.text_in(PX, R::new(b.x + half + 20, y + 2, half - 8, 22), &crate::tf!("эффекты окон MangoWM", "MangoWM window effects only", "efeitos de janela MangoWM"), t.text_faint);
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
    let outputs = monitor_names(st);
    if !outputs.is_empty() {
        y += 6;
        y = title(ui, b.x, y, b.w, &crate::tf!("дизайны независимо по мониторам", "independent layouts per monitor", "layouts independentes por monitor"));
        let output = if outputs.contains(&c.output) { c.output.as_str() } else { outputs[0].as_str() };
        let reset_enabled = c.output_layouts.get(output).is_some_and(|ls| ls.iter().any(Option::is_some));
        let half = (b.w - 8) / 2;
        opt_btn(ui, R::new(b.x, y, half, 26), &crate::tf!("монитор", "monitor", "monitor"), output, Act::Comp("layout_output"));
        ui.button(R::new(b.x + half + 8, y, half, 26), &crate::tf!("наследовать общие", "inherit shared", "herdar comuns"), "reboot", Tone::Plain, false, reset_enabled, Act::Comp("layout_output_reset"));
        y += 32;
        for (i, global) in layouts.iter().enumerate() {
            let key: &'static str = ["out_tag1", "out_tag2", "out_tag3", "out_tag4", "out_tag5", "out_tag6", "out_tag7", "out_tag8", "out_tag9"][i];
            let layout = c.output_layouts.get(output).and_then(|ls| ls.get(i)).and_then(Option::as_ref).unwrap_or(global);
            opt_btn(ui, R::new(b.x, y, b.w, 26), &crate::tf!("espacio {} — {}", "workspace {} — {}", "espaço {} — {}", i + 1, output), layout, Act::Comp(key));
            y += 30;
        }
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
    ui.toggle(R::new(b.x, y, b.w, 40), "фокус за мышью", "фокус следует за курсором; иначе — щелчок", s.focus_follows_mouse, Act::SBool("focus_follows_mouse"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), "касание — щелчок", "лёгкое касание тачпада", s.touchpad_tap, Act::SBool("touchpad_tap"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), "естественная прокрутка", "прокрутка следует за пальцами", s.touchpad_natural, Act::SBool("touchpad_natural"));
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
    y += 46;
    ui.slider(R::new(b.x, y, b.w, 40), &crate::tf!("скорость мыши", "Mouse speed", "Velocidade do mouse"), (s.mango_mouse_speed + 1.0) / 2.0, &format!("{:.1}", s.mango_mouse_speed), 20, Act::SSlider("mango_mouse_speed", -1.0, 1.0, 20));
    y += 46;
    ui.slider(R::new(b.x, y, b.w, 40), &crate::tf!("скорость тачпада", "Touchpad speed", "Velocidade do touchpad"), (s.mango_trackpad_speed + 1.0) / 2.0, &format!("{:.1}", s.mango_trackpad_speed), 20, Act::SSlider("mango_trackpad_speed", -1.0, 1.0, 20));
    y += 46;
    ui.slider(R::new(b.x, y, b.w, 40), &crate::tf!("шаг прокрутки мыши и тачпада", "Mouse + touchpad scroll", "Deslocamento da rolagem do mouse e do touchpad"), (s.mango_axis_scroll_factor - 0.1) / 9.9, &format!("{:.1}×", s.mango_axis_scroll_factor), 20, Act::SSlider("mango_axis_scroll_factor", 0.1, 10.0, 20));
    y += 52;
    y = title(ui, b.x, y, b.w, &crate::tf!("effects and borders", "Effects & borders", "Efeitos e bordas"));
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("window blur", "Window blur", "Desfoque de janelas"), &crate::tf!("blur", "blur", "blur"), s.mango_blur, Act::Comp("blur"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), &crate::tf!("layer blur", "Layer blur", "Desfoque de camadas"), &crate::tf!("blur_layer", "blur_layer", "blur_layer"), s.mango_blur_layer, Act::Comp("blur_layer"));
    y += 46;
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("shadows", "Window shadows", "Sombras de janelas"), &crate::tf!("shadows", "shadows", "shadows"), s.mango_shadows, Act::Comp("shadows"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), &crate::tf!("solo flotantes", "Floating only", "Só flutuantes"), &crate::tf!("shadow_only_floating", "shadow_only_floating", "shadow_only_floating"), s.mango_shadow_only_floating, Act::Comp("shadow_only_floating"));
    y += 46;
    let sh_color_lbl = match s.mango_shadow_color.as_str() {
        "accent" => crate::tf!("acento", "accent", "destaque"),
        "theme" => crate::tf!("fondo", "theme bg", "fundo"),
        "slate" => crate::tf!("pizarra", "slate", "ardósia"),
        _ => crate::tf!("negro", "black", "preto"),
    };
    opt_btn(ui, R::new(b.x, y, half, 26), &crate::tf!("color sombra", "shadow color", "cor sombra"), &sh_color_lbl, Act::Comp("shadow_color"));
    num_btn(ui, R::new(b.x + half + 12, y, half, 26), &crate::tf!("intensidad %", "intensity %", "intensidade %"), s.num("mango_shadow_alpha"), "mango_shadow_alpha");
    y += 32;
    num_btn(ui, R::new(b.x, y, half, 26), &crate::tf!("tamaño sombra", "shadow size", "tamanho sombra"), s.num("mango_shadow_size"), "mango_shadow_size");
    num_btn(ui, R::new(b.x + half + 12, y, half, 26), &crate::tf!("difuminado sombra", "shadow blur", "desfoque sombra"), s.num("mango_shadow_blur"), "mango_shadow_blur");
    y += 36;
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("smart gaps", "Smart gaps", "Gaps inteligentes"), &crate::tf!("smart_gaps", "smart_gaps", "smart_gaps"), s.mango_smart_gaps, Act::Comp("smart_gaps"));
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
    y += 52;
    y = title(ui, b.x, y, b.w, &crate::tf!("vista general y hotarea (MangoWM)", "Overview & hot area (MangoWM)", "Visão geral e hot area (MangoWM)"));
    ui.toggle(R::new(b.x, y, half, 40), &crate::tf!("esquina activa", "Hot corner", "Canto ativo"), &crate::tf!("enable_hotarea", "enable_hotarea", "enable_hotarea"), s.mango_hotarea, Act::Comp("hotarea"));
    ui.toggle(R::new(b.x + half + 12, y, half, 40), &crate::tf!("desactivar en pantalla completa", "Disable in fullscreen", "Desativar em tela cheia"), &crate::tf!("hotarea_disable_on_fullscreen", "hotarea_disable_on_fullscreen", "hotarea_disable_on_fullscreen"), s.mango_hotarea_no_fs, Act::Comp("hotarea_no_fs"));
    y += 46;
    let corner_name = match s.mango_hotarea_corner.clamp(0, 3) {
        0 => crate::tf!("sup. izq.", "top-left", "sup. esq."),
        1 => crate::tf!("sup. der.", "top-right", "sup. dir."),
        3 => crate::tf!("inf. der.", "bottom-right", "inf. dir."),
        _ => crate::tf!("inf. izq.", "bottom-left", "inf. esq."),
    };
    opt_btn(ui, R::new(b.x, y, half, 26), &crate::tf!("esquina", "corner", "canto"), &corner_name, Act::Comp("hotarea_corner"));
    num_btn(ui, R::new(b.x + half + 12, y, half, 26), &crate::tf!("tamaño px", "size px", "tamanho px"), s.num("mango_hotarea_size"), "mango_hotarea_size");
    y += 32;
    num_btn(ui, R::new(b.x, y, half, 26), &crate::tf!("gap interno", "inner gap", "gap interno"), s.num("mango_ov_gappi"), "mango_ov_gappi");
    num_btn(ui, R::new(b.x + half + 12, y, half, 26), &crate::tf!("gap externo", "outer gap", "gap externo"), s.num("mango_ov_gappo"), "mango_ov_gappo");
}

impl App {
    /// leer tag.toml al abrir la pestaña «compilador»
    pub fn comp_open(&mut self) {
        let text = std::fs::read_to_string(tag_path()).unwrap_or_default();
        self.st.comp.layouts = parse_layouts(&text);
        self.st.comp.output_layouts = parse_output_layouts(&text);
        let outputs = monitor_names(&self.st);
        let focused = self.st.wm.focused_output();
        self.st.comp.output = if outputs.contains(&focused) { focused } else { outputs.first().cloned().unwrap_or_default() };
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
        for (output, layouts) in &self.st.comp.output_layouts {
            for (i, layout) in layouts.iter().enumerate() {
                if let Some(layout) = layout {
                    text = set_output_layout(&text, output, i + 1, layout);
                }
            }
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
                    "overview_now" => {
                        crate::mango::run("toggleoverview");
                    }
                    "reload_now" => {
                        crate::mango::run("reload_config");
                    }
                    "hotarea" => {
                        self.st.set.mango_hotarea = !self.st.set.mango_hotarea;
                        self.settings_changed();
                    }
                    "hotarea_no_fs" => {
                        self.st.set.mango_hotarea_no_fs = !self.st.set.mango_hotarea_no_fs;
                        self.settings_changed();
                    }
                    "hotarea_corner" => {
                        self.st.set.mango_hotarea_corner = (self.st.set.mango_hotarea_corner.clamp(0, 3) + 1) % 4;
                        self.settings_changed();
                    }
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
                    "shadow_only_floating" => {
                        self.st.set.mango_shadow_only_floating = !self.st.set.mango_shadow_only_floating;
                        self.settings_changed();
                    }
                    "shadow_color" => {
                        const SH_COLORS: [&str; 4] = ["black", "accent", "theme", "slate"];
                        let cur = self.st.set.mango_shadow_color.as_str();
                        let i = SH_COLORS.iter().position(|c| *c == cur).map(|i| (i + 1) % SH_COLORS.len()).unwrap_or(0);
                        self.st.set.mango_shadow_color = SH_COLORS[i].into();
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
                    "layout_output" => {
                        let outputs = monitor_names(&self.st);
                        if !outputs.is_empty() {
                            let at = outputs.iter().position(|o| o == &self.st.comp.output).unwrap_or(0);
                            self.st.comp.output = outputs[(at + 1) % outputs.len()].clone();
                        }
                    }
                    "layout_output_reset" => {
                        let output = self.st.comp.output.clone();
                        let path = tag_path();
                        if valid_output(&output) {
                            let mut text = std::fs::read_to_string(&path).unwrap_or_default();
                            if path.exists() {
                                let backup = path.with_file_name("tag.toml.bak-aspire-shell");
                                if !backup.exists() {
                                    let _ = std::fs::copy(&path, &backup);
                                }
                            }
                            text = clear_output_layouts(&text, &output);
                            if crate::config::write_atomic(&path, &text).is_ok() {
                                self.st.comp.output_layouts.remove(&output);
                                crate::mango::run("reload_config");
                            }
                        }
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
                    k if k.starts_with("out_tag") => {
                        if self.st.comp.layouts.len() != 9 {
                            self.comp_open();
                        }
                        let output = self.st.comp.output.clone();
                        if let Some(n) = k.strip_prefix("out_tag").and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=9).contains(n)) {
                            if valid_output(&output) {
                                let global = self.st.comp.layouts.get(n - 1).map(String::as_str).unwrap_or("dwindle");
                                let current = self.st.comp.output_layouts.get(&output).and_then(|ls| ls.get(n - 1)).and_then(Option::as_deref).unwrap_or(global);
                                let next = Self::comp_next_layout(current);
                                let layouts = self.st.comp.output_layouts.entry(output).or_insert_with(|| vec![None; 9]);
                                layouts[n - 1] = Some(next);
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
    fn monitor_layouts_override_only_the_selected_output_and_can_inherit_again() {
        let text = "# user settings\n[[rule.tag_rule]]\nid = 1\nlayout_name = \"tile\"\n\n[[rule.tag_rule]]\nid = 1\nmonitor_name = \"DP-1\"\nlayout_name = \"scroller\"\nno_hide = 1\n";
        assert_eq!(parse_layouts(text)[0], "tile");
        let parsed = parse_output_layouts(text);
        assert_eq!(parsed["DP-1"][0].as_deref(), Some("scroller"));

        let changed = set_layout(text, 1, "grid");
        assert_eq!(parse_layouts(&changed)[0], "grid");
        assert_eq!(parse_output_layouts(&changed)["DP-1"][0].as_deref(), Some("scroller"));
        let changed = set_output_layout(&changed, "DP-1", 1, "monocle");
        assert_eq!(parse_output_layouts(&changed)["DP-1"][0].as_deref(), Some("monocle"));

        let inherited = clear_output_layouts(&changed, "DP-1");
        assert_eq!(parse_layouts(&inherited)[0], "grid");
        assert!(!parse_output_layouts(&inherited).contains_key("DP-1"));
        assert!(inherited.contains("no_hide = 1"));
        assert!(inherited.contains("monitor_name = \"DP-1\""));
    }

    #[test]
    fn monitor_layout_rules_reject_unsafe_names_and_unknown_layouts() {
        let original = "[[rule.tag_rule]]\nid = 1\nlayout_name = \"tile\"\n";
        assert_eq!(set_output_layout(original, "DP-1\n[[rule.window_rule]]", 1, "grid"), original);
        assert_eq!(set_output_layout(original, "DP-1", 1, "bad-layout"), original);
        assert!(parse_output_layouts("[[rule.tag_rule]]\nid = 1\nmonitor_name = \"bad/name\"\nlayout_name = \"tile\"\n").is_empty());
    }

    #[test]
    fn app_tag_rules_parse_validate_and_roundtrip() {
        let es = parse_app_tags("kitty=2, org.telegram.desktop=5, malo=0, sin-tag=x, kitty=3");
        assert_eq!(es, vec![("kitty".to_string(), 3), ("org.telegram.desktop".to_string(), 5)]);
        assert_eq!(app_tags_string(&es), "kitty=3,org.telegram.desktop=5");
    }
}
