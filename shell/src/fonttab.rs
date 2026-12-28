// Pestaña «fuentes»: su fuente para el shell y por separado para archivos y visor, programas (GTK, Qt),
// terminal; para el navegador — solo menú clic derecho en la paleta y, opcionalmente, fuente píxel.
// La lista — de los instalados (fc-list) entre los conocidos y con letras del idioma de la interfaz (Noto sin cirílico
// no se ofrece al ruso); para el shell — solo fuentes normales: píxel, excepto Tiny5, no caben en su maquetación
// (Monocraft es ancho, en Terminess a 16 px faltan trazos, en DotGothic16 el cirílico a todo
// ancho). Las familias disponibles se muestran en los selectores de cada uso.

use crate::app::{App, State};
use crate::gfx::{BoxStyle, R};
use crate::settings::{opt_btn, title};
use crate::ui::{Act, Cur, Tone, Ui};

/// Fuentes de interfaz normales, ordenadas primero por las mejores a 13–14 px (probadas en la shell con el hinting de `aspire-px`, `ft.rs`).
const SANS: &[&str] = &[
    "Inter", "Adwaita Sans", "Noto Sans", "Open Sans", "Roboto", "IBM Plex Sans", "Cantarell", "Fira Sans", "Ubuntu", "PT Sans", "Source Sans 3", "Rubik",
    "Manrope", "Golos Text", "Lato", "Plus Jakarta Sans", "DM Sans", "Geist", "Atkinson Hyperlegible", "Barlow", "Space Grotesk", "Work Sans", "Nunito",
    "Liberation Sans", "DejaVu Sans",
];
const PIXEL: &[&str] = &["Monocraft", "Terminess Nerd Font Mono", "DotGothic16", "Silkscreen", "Cozette", "Pixelify Sans", "Press Start 2P", "VT323"];
const MONO: &[&str] = &[
    "JetBrains Mono", "JetBrainsMono Nerd Font Mono", "Fira Code", "FiraCode Nerd Font Mono", "IBM Plex Mono", "Geist Mono", "Roboto Mono", "Adwaita Mono",
    "DejaVu Sans Mono", "Noto Sans Mono", "Hack", "Hack Nerd Font Mono", "Iosevka", "Iosevka Nerd Font Mono", "Cascadia Code", "CaskaydiaCove Nerd Font Mono",
    "Source Code Pro", "Liberation Mono",
];
static INSTALLED: std::sync::Mutex<Vec<(String, Vec<String>)>> = std::sync::Mutex::new(Vec::new());
static MONOSPACE: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);
static STYLES: std::sync::Mutex<Vec<(String, Vec<String>)>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn invalidate_installed() {
    INSTALLED.lock().unwrap_or_else(|e| e.into_inner()).clear();
    *MONOSPACE.lock().unwrap_or_else(|e| e.into_inner()) = None;
    STYLES.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Familias instaladas con los caracteres del idioma según Fontconfig (`:lang=ru`); `""` significa todas. Se consulta una vez por idioma durante la sesión.
fn installed(lang: &str) -> Vec<String> {
    let mut cache = INSTALLED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(v) = cache.iter().find(|x| x.0 == lang) {
        return v.1.clone();
    }
    let pat = if lang.is_empty() { ":".to_string() } else { format!(":lang={lang}") };
    let out = std::process::Command::new("fc-list").args([pat.as_str(), "family"]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let mut v: Vec<String> = out.lines().flat_map(|l| l.split(',')).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    v.sort();
    v.dedup();
    cache.push((lang.to_string(), v.clone()));
    v
}

fn installed_styles(lang: &str) -> Vec<String> {
    let mut cache = STYLES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, styles)) = cache.iter().find(|entry| entry.0 == lang) {
        return styles.clone();
    }
    let pattern = if lang.is_empty() { ":".to_string() } else { format!(":lang={lang}") };
    let output = std::process::Command::new("fc-list")
        .args(["--format", "%{family[0]}\t%{style[0]}\n", pattern.as_str()])
        .output()
        .map(|result| String::from_utf8_lossy(&result.stdout).to_string())
        .unwrap_or_default();
    let mut styles: Vec<String> = output.lines().filter_map(|line| {
        let (family, style) = line.split_once('\t')?;
        let family = family.trim();
        let style = style.trim();
        (!family.is_empty() && !style.is_empty() && !matches!(style.to_lowercase().as_str(), "regular" | "normal" | "roman"))
            .then(|| format!("{family}:style={style}"))
    }).collect();
    styles.sort();
    styles.dedup();
    cache.push((lang.to_string(), styles.clone()));
    styles
}

/// Idioma de Fontconfig para los caracteres de la interfaz: cirílico para ruso y ucraniano, caracteres polacos para polaco y alfabeto latino para los demás.
fn ui_lang() -> &'static str {
    match aspire_px::i18n::code() {
        "ru" => "ru",
        "uk" => "uk",
        "pl" => "pl",
        "de" => "de",
        "fr" => "fr",
        "es" => "es",
        "pt-BR" => "pt",
        _ => "en",
    }
}

/// Opciones del campo: `""` (predeterminado), valores especiales, fuentes instaladas conocidas y el valor actual.
fn options(key: &str, cur: &str) -> Vec<String> {
    // Fontconfig sustituye los caracteres que falten en aplicaciones y terminales, pero no en la shell.
    let have = installed(if matches!(key, "font_ui" | "font_mono") { "" } else { ui_lang() });
    let pick = |xs: &[&str]| xs.iter().filter(|x| have.iter().any(|h| h.eq_ignore_ascii_case(x))).map(|x| x.to_string()).collect::<Vec<_>>();
    let mut v: Vec<String> = vec![String::new()];
    match key {
        "font_ui" => {
            v.push("sans".into());
            v.extend(pick(SANS));
            v.extend(pick(PIXEL));
        }
        "font_mono" => {
            v.extend(pick(PIXEL).into_iter().filter(|x| x != "DotGothic16"));
            v.extend(pick(MONO));
        }
        // Shell, gestor de archivos y visor: Tiny5 o una fuente normal (véase la descripción inicial).
        _ => {
            v.push("sans".into());
            v.extend(pick(SANS));
        }
    }
    if !cur.is_empty() && !v.iter().any(|x| x == cur) {
        v.push(cur.to_string());
    }
    v.dedup();
    v
}

fn installed_mono() -> Vec<String> {
    let mut cache = MONOSPACE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(fonts) = cache.as_ref() {
        return fonts.clone();
    }
    let out = std::process::Command::new("fc-list").args([":spacing=100", "family"]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let mut fonts: Vec<String> = out.lines().flat_map(|l| l.split(',')).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    fonts.sort();
    fonts.dedup();
    *cache = Some(fonts.clone());
    fonts
}

fn font_matches(name: &str, query: &str) -> bool {
    let query = query.trim();
    query.is_empty() || name.to_lowercase().contains(&query.to_lowercase())
}

fn base_family(name: &str) -> &str {
    name.split_once(":style=").map_or(name, |(family, _)| family)
}

fn families(key: &str, cur: &str, query: &str) -> Vec<String> {
    let all = installed(if matches!(key, "font_ui" | "font_mono") { "" } else { ui_lang() });
    let mono = (key == "font_mono").then(installed_mono);
    let allowed = |name: &str| all.iter().any(|family| family.eq_ignore_ascii_case(base_family(name)))
        && mono.as_ref().is_none_or(|fonts| fonts.iter().any(|family| family.eq_ignore_ascii_case(base_family(name))) || PIXEL.iter().any(|family| *family != "DotGothic16" && family.eq_ignore_ascii_case(base_family(name))));
    let preferred: &[&str] = if key == "font_mono" { MONO } else { SANS };
    let mut result = vec![String::new()];
    if key != "font_mono" {
        result.push("sans".into());
    }
    for family in preferred.iter().chain(PIXEL.iter().filter(|family| key != "font_mono" || **family != "DotGothic16")) {
        if allowed(family) && !result.iter().any(|item| item.eq_ignore_ascii_case(family)) {
            result.push((*family).to_string());
        }
    }
    for family in &all {
        if allowed(family) && !result.iter().any(|item| item.eq_ignore_ascii_case(family)) {
            result.push(family.clone());
        }
    }
    for name in installed_styles(if matches!(key, "font_ui" | "font_mono") { "" } else { ui_lang() }) {
        if allowed(&name) && !result.iter().any(|item| item.eq_ignore_ascii_case(&name)) {
            result.push(name);
        }
    }
    if !cur.is_empty() && !result.iter().any(|item| item == cur) {
        result.push(cur.to_string());
    }
    result.retain(|family| font_matches(family, query));
    result
}

fn font_field<'a>(set: &'a crate::config::Settings, key: &str) -> Option<&'a str> {
    Some(match key {
        "font_lock" => &set.font_lock,
        "font_shell" => &set.font_shell,
        "font_files" => &set.font_files,
        "font_view" => &set.font_view,
        "font_ui" => &set.font_ui,
        "font_mono" => &set.font_mono,
        _ => return None,
    })
}

fn picker(ui: &mut Ui, st: &State, b: R, allowed: &[&str]) -> i32 {
    let Some(key) = st.font_target.filter(|key| allowed.contains(key)) else { return 0 };
    let Some(current) = font_field(&st.set, key) else { return 0 };
    let t = ui.t;
    let mut y = title(ui, b.x, b.y, b.w, &crate::tf!("поиск шрифта", "find a font", "buscar fonte"));
    let focused = st.field_focus == Some("font_query");
    ui.field(R::new(b.x, y, b.w - 88, 28), &st.font_query, &crate::tf!("семейство или часть названия", "family name or part of it", "família ou parte do nome"), focused, false, Act::SField("font_query"));
    ui.button(R::new(b.right() - 78, y, 78, 28), &crate::tf!("готово", "done", "pronto"), "check", Tone::Plain, false, true, Act::FontPick(""));
    y += 34;
    let found = families(key, current, &st.font_query.text);
    if found.is_empty() {
        ui.text_in(crate::font::PX, R::new(b.x, y, b.w, 24), &crate::tf!("шрифты не найдены", "no matching fonts", "nenhuma fonte encontrada"), t.text_faint);
        return y - b.y + 24;
    }
    let mut previews = st.font_previews.borrow_mut();
    for name in found.iter().take(6) {
        let row = R::new(b.x, y, b.w, 30);
        let hover = ui.hover(row);
        let selected = current == name;
        ui.cv.pxbox(row, &BoxStyle::new(if hover || selected { t.surface_hi } else { t.surface }, if selected { t.red } else { t.border }));
        ui.text_in(crate::font::PX, R::new(row.x + 8, row.y, row.w - 150, row.h), &shown(key, name), if selected { t.text } else { t.text_dim });
        let preview_name = if name.is_empty() {
            if key == "font_mono" { "Monocraft".to_string() } else { st.set.font_family() }
        } else {
            name.clone()
        };
        if !previews.contains_key(&preview_name) && previews.len() >= 8 {
            previews.clear();
        }
        let preview = previews.entry(preview_name.clone()).or_insert_with(|| crate::font::Fonts::with(&preview_name));
        ui.cv.text_in(preview, crate::font::PX, R::new(row.right() - 138, row.y, 130, row.h), "Aa 0123", t.text);
        ui.zone(row, Act::FontSet(name.clone()), Cur::Pointer);
        y += 34;
    }
    y - b.y
}

/// Etiqueta visible del valor.
fn shown(key: &str, v: &str) -> String {
    if !v.is_empty() {
        return if v == "sans" {
            crate::i18n::tr("системный").to_string()
        } else if let Some((family, style)) = v.split_once(":style=") {
            format!("{family} ({style})")
        } else {
            v.to_string()
        };
    }
    crate::i18n::tr(match key {
        "font_files" | "font_view" => "как у шелла",
        "font_mono" => "Monocraft (пиксельный)",
        _ => "Tiny5 (пиксельный)",
    })
    .to_string()
}

fn field<'a>(set: &'a mut crate::config::Settings, key: &str) -> Option<&'a mut String> {
    Some(match key {
        "font_lock" => &mut set.font_lock,
        "font_shell" => &mut set.font_shell,
        "font_files" => &mut set.font_files,
        "font_view" => &mut set.font_view,
        "font_ui" => &mut set.font_ui,
        "font_mono" => &mut set.font_mono,
        _ => return None,
    })
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "шелл и приложения aspire");
    // No se muestran las filas de módulos que no están instalados.
    let here = st.mods_here;
    let lock_label = crate::tf!("экран блокировки", "lock screen", "tela de bloqueio");
    let rows = [("font_lock", lock_label.as_str(), &s.font_lock, true), ("font_shell", "шелл", &s.font_shell, true), ("font_files", "файлы", &s.font_files, here.files), ("font_view", "просмотр картинок", &s.font_view, here.view)];
    for (key, label, cur, _) in rows.into_iter().filter(|r| r.3) {
        opt_btn(ui, R::new(b.x, y, b.w, 26), label, &shown(key, cur), Act::FontPick(key));
        y += 32;
    }
    ui.button(R::new(b.x, y, b.w, 28), &crate::tf!("добавить файлы шрифтов", "Add font files", "Adicionar fontes"), "plus", Tone::Plain, false, true, Act::SCycle("font_add"));
    y += 30;
    if !st.font_files_note.is_empty() {
        ui.wrap(crate::font::PX, R::new(b.x, y, b.w, 32), &st.font_files_note, t.text_faint, 2);
        y += 36;
    }
    y += 8;
    y = title(ui, b.x, y, b.w, "программы");
    opt_btn(ui, R::new(b.x, y, b.w, 26), "интерфейс (GTK, Qt)", &shown("font_ui", &s.font_ui), Act::FontPick("font_ui"));
    y += 32;
    let pixel_ui = s.font_ui.is_empty() || ["Monocraft", "Terminess", "DotGothic", "Silkscreen", "Cozette"].iter().any(|p| s.font_ui.contains(p));
    let size = if pixel_ui {
        if s.font_size == 0 { crate::i18n::tr("авто").to_string() } else { format!("{} px", s.font_size) }
    } else if s.font_pt == 0 {
        "11 pt".to_string()
    } else {
        format!("{} pt", s.font_pt)
    };
    opt_btn(ui, R::new(b.x, y, b.w, 26), "размер", &size, Act::SCycle(if pixel_ui { "font_size" } else { "font_pt" }));
    y += 40;
    y = title(ui, b.x, y, b.w, "браузер (Firefox, LibreWolf, Floorp, Zen)");
    ui.toggle(R::new(b.x, y, half, 40), "меню ПКМ в палитре", "тема браузера — твоя, не трогаем", s.browser_menus, Act::SBool("browser_menus"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "пиксельный шрифт", "в меню, не на сайтах", s.browser_font, Act::SBool("browser_font"));
    y += 48;
    ui.wrap(crate::font::PX, R::new(b.x, y, b.w, 40), "браузер подхватит при следующем запуске", t.text_faint, 2);
    y += 48;
    let _ = picker(ui, st, R::new(b.x, y, b.w, b.bottom() - y), &["font_lock", "font_shell", "font_files", "font_view", "font_ui"]);
}

pub fn terminal_tab(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let mut y = title(ui, b.x, b.y, b.w, "терминалы");
    opt_btn(ui, R::new(b.x, y, b.w, 26), "терминал по умолчанию", crate::proc::terminal(), Act::SCycle("default_terminal"));
    y += 36;
    let half = (b.w - 12) / 2;
    let mono_size = if s.font_mono_pt == 0 { crate::i18n::tr("авто").to_string() } else { format!("{} pt", s.font_mono_pt) };
    opt_btn(ui, R::new(b.x, y, half, 26), "моноширинный шрифт", &shown("font_mono", &s.font_mono), Act::FontPick("font_mono"));
    opt_btn(ui, R::new(b.x + half + 12, y, half, 26), "размер", &mono_size, Act::SCycle("font_mono_pt"));
    y += 36;
    y += picker(ui, st, R::new(b.x, y, b.w, b.bottom() - y), &["font_mono"]);
    let palette_title = crate::tf!("палитра Aspire", "Aspire palette", "paleta Aspire");
    y = title(ui, b.x, y, b.w, &palette_title);
    let all_terminals = crate::tf!("все терминалы", "all terminals", "todos os terminais");
    let all_hint = crate::tf!("kitty, foot, alacritty, ghostty и темы приглашения", "kitty, foot, alacritty, ghostty and prompt themes", "kitty, foot, alacritty, ghostty e temas do prompt");
    ui.toggle(R::new(b.x, y, b.w, 40), &all_terminals, &all_hint, s.all_terminal_themes_enabled(), Act::SCycle("theme_terminals"));
    y += 46;
    for id in crate::config::THEME_TERMINALS {
        if !crate::settabs::app_installed(id) {
            continue;
        }
        let Some((_, name, hint)) = crate::config::THEME_APPS.iter().find(|app| app.0 == *id) else { continue };
        ui.toggle(R::new(b.x, y, b.w, 40), name, hint, s.theme_enabled(id), Act::SThemeApp(id));
        y += 46;
    }
    y += 4;
    ui.button(R::new(b.x, y, b.w, 28), &crate::tf!("другие программы с палитрой", "other palette apps", "outros apps com paleta"), "drop", crate::ui::Tone::Plain, false, true, Act::SCycle("open_color_apps"));
}

impl App {
    pub(crate) fn font_target(&mut self, target: &str) {
        self.st.font_target = ["font_lock", "font_shell", "font_files", "font_view", "font_ui", "font_mono"].into_iter().find(|key| *key == target);
        self.st.font_query.clear();
        self.st.field_focus = (self.st.font_target.is_some()).then_some("font_query");
        self.dirty(&crate::app::SKind::Modal);
    }

    pub(crate) fn font_set(&mut self, name: &str) -> bool {
        let Some(target) = self.st.font_target else { return false };
        let Some(value) = field(&mut self.st.set, target) else { return false };
        if value == name {
            self.st.field_focus = None;
            self.dirty(&crate::app::SKind::Modal);
            return true;
        }
        *value = name.to_string();
        self.st.field_focus = None;
        self.settings_changed();
        if matches!(target, "font_lock" | "font_ui" | "font_mono") {
            self.apply_fonts();
        }
        self.dirty(&crate::app::SKind::Modal);
        true
    }

    /// Gestiona `SCycle` para los campos de fuentes; devuelve `true` si se procesó.
    pub fn font_cycle(&mut self, key: &str) -> bool {
        if key == "font_add" {
            self.font_files_ask();
            return true;
        }
        let s = &mut self.st.set;
        match key {
            "font_pt" => {
                s.font_pt = match s.font_pt {
                    0 => 12,
                    12 => 13,
                    13 => 14,
                    14 => 10,
                    _ => 0,
                };
            }
            "font_mono_pt" => {
                s.font_mono_pt = match s.font_mono_pt {
                    0 => 10,
                    10 => 11,
                    11 => 12,
                    12 => 13,
                    13 => 14,
                    14 => 16,
                    16 => 18,
                    18 => 20,
                    20 => 24,
                    _ => 0,
                };
            }
            _ => {
                let Some(cur) = field(s, key) else { return false };
                let opts = options(key, cur);
                let i = opts.iter().position(|x| x == cur).unwrap_or(0);
                *cur = opts[(i + 1) % opts.len()].clone();
            }
        }
        self.settings_changed();
        if matches!(key, "font_lock" | "font_ui" | "font_mono" | "font_mono_pt" | "font_pt") {
            self.apply_fonts();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{font_matches, shown};

    #[test]
    fn font_search_is_case_insensitive_and_matches_partial_names() {
        assert!(font_matches("JetBrains Mono Nerd Font", "BRAINS mono"));
        assert!(font_matches("Noto Sans", "  noto  "));
        assert!(font_matches("Inter", ""));
        assert!(!font_matches("Inter", "serif"));
    }

    #[test]
    fn font_weight_variant_keeps_family_and_weight_visible() {
        assert_eq!(shown("font_ui", "Inter:style=SemiBold"), "Inter (SemiBold)");
    }
}
