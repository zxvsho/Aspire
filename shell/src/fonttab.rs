// Pestaña «fuentes»: su fuente para el shell y por separado para archivos y visor, programas (GTK, Qt),
// terminal; para el navegador — solo menú clic derecho en la paleta y, opcionalmente, fuente píxel.
// La lista — de los instalados (fc-list) entre los conocidos y con letras del idioma de la interfaz (Noto sin cirílico
// no se ofrece al ruso); para el shell — solo fuentes normales: píxel, excepto Tiny5, no caben en su maquetación
// (Monocraft es ancho, en Terminess a 16 px faltan trazos, en DotGothic16 el cirílico a todo
// ancho). Cualquier otra familia instalada — campo «fuente propia» (#42) o
// aspire-shell config set fontShell "Nombre".

use crate::app::{App, State};
use crate::gfx::R;
use crate::settings::{opt_btn, title};
use crate::ui::{Act, Tone, Ui};

/// Fuentes de interfaz normales, ordenadas primero por las mejores a 13–14 px (probadas en la shell con el hinting de `aspire-px`, `ft.rs`).
const SANS: &[&str] = &[
    "Inter", "Adwaita Sans", "Noto Sans", "Open Sans", "Roboto", "IBM Plex Sans", "Cantarell", "Fira Sans", "Ubuntu", "PT Sans", "Source Sans 3", "Rubik",
    "Manrope", "Golos Text", "Lato", "Liberation Sans", "DejaVu Sans",
];
const PIXEL: &[&str] = &["Monocraft", "Terminess Nerd Font Mono", "DotGothic16", "Silkscreen", "Cozette"];
const MONO: &[&str] = &["JetBrains Mono", "Fira Code", "DejaVu Sans Mono", "Noto Sans Mono", "Hack", "Iosevka", "Cascadia Code", "Source Code Pro", "Liberation Mono"];

/// Familias instaladas con los caracteres del idioma según Fontconfig (`:lang=ru`); `""` significa todas. Se consulta una vez por idioma durante la sesión.
fn installed(lang: &str) -> Vec<String> {
    static L: std::sync::Mutex<Vec<(String, Vec<String>)>> = std::sync::Mutex::new(Vec::new());
    let mut cache = L.lock().unwrap_or_else(|e| e.into_inner());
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

/// Etiqueta visible del valor.
fn shown(key: &str, v: &str) -> String {
    if !v.is_empty() {
        return if v == "sans" { crate::i18n::tr("системный").to_string() } else { v.to_string() };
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
    let rows = [("font_shell", "шелл", &s.font_shell, true), ("font_files", "файлы", &s.font_files, here.files), ("font_view", "просмотр картинок", &s.font_view, here.view)];
    for (key, label, cur, _) in rows.into_iter().filter(|r| r.3) {
        opt_btn(ui, R::new(b.x, y, b.w, 26), label, &shown(key, cur), Act::SCycle(key));
        y += 32;
    }
    y += 8;
    y = title(ui, b.x, y, b.w, "программы");
    opt_btn(ui, R::new(b.x, y, b.w, 26), "интерфейс (GTK, Qt)", &shown("font_ui", &s.font_ui), Act::SCycle("font_ui"));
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
    y += 32;
    opt_btn(ui, R::new(b.x, y, b.w, 26), "моноширинный шрифт", &shown("font_mono", &s.font_mono), Act::SCycle("font_mono"));
    y += 40;
    y = title(ui, b.x, y, b.w, "браузер (Firefox, LibreWolf, Floorp, Zen)");
    ui.toggle(R::new(b.x, y, half, 40), "меню ПКМ в палитре", "тема браузера — твоя, не трогаем", s.browser_menus, Act::SBool("browser_menus"));
    ui.toggle(R::new(b.x + half + 20, y, half, 40), "пиксельный шрифт", "в меню, не на сайтах", s.browser_font, Act::SBool("browser_font"));
    y += 48;
    // Cualquier familia instalada que no aparezca en las listas anteriores (#42): por ejemplo, Iosevka o un TTF propio en ~/.local/share/fonts.
    y = title(ui, b.x, y, b.w, "свой шрифт");
    let ff = st.field_focus == Some("font_own");
    ui.field(R::new(b.x, y, half, 26), &st.font_field, "семейство, например Iosevka", ff, false, Act::SField("font_own"));
    let has = !st.font_field.text.trim().is_empty();
    let bw = (half - 12) / 3;
    for (i, (label, key)) in [("шелл", "font_own_shell"), ("программы", "font_own_ui"), ("терминал", "font_own_mono")].into_iter().enumerate() {
        ui.button(R::new(b.x + half + 20 + i as i32 * (bw + 6), y, bw, 26), label, "", Tone::Plain, false, has, Act::SCycle(key));
    }
    y += 34;
    ui.wrap(crate::font::PX, R::new(b.x, y, b.w, 40), "браузер подхватит при следующем запуске", t.text_faint, 2);
}

pub fn terminal_tab(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let kitty = s.theme_enabled("kitty");
    let fetch = s.theme_enabled("fastfetch");
    let mut y = title(ui, b.x, b.y, b.w, "kitty");
    let width = (b.w - 16) / 3;
    let modes = |ui: &mut Ui, y, options: [(&str, &'static str, bool); 3]| {
        for (i, (label, key, active)) in options.into_iter().enumerate() {
            ui.button(R::new(b.x + i as i32 * (width + 8), y, width, 28), label, "", Tone::Plain, active, true, Act::SCycle(key));
        }
    };
    modes(ui, y, [("свой конфиг", "kitty_own", !kitty), ("только палитра", "kitty_palette", kitty && !s.kitty_pixel), ("пиксельный aspire", "kitty_pixel", kitty && s.kitty_pixel)]);
    y += 38;
    if kitty && s.kitty_pixel {
        opt_btn(ui, R::new(b.x, y, b.w, 26), "шрифт", &shown("font_mono", &s.font_mono), Act::SCycle("font_mono"));
        y += 36;
    }
    let terminals = crate::proc::TERMINAL_THEME_APPS
        .into_iter()
        .filter(|id| crate::proc::terminal_theme_available(id))
        .filter_map(|id| crate::config::THEME_APPS.iter().find(|app| app.0 == id));
    let mut terminal_y = y;
    for (id, name, hint) in terminals {
        if terminal_y == y {
            terminal_y = title(ui, b.x, y + 8, b.w, "терминал");
        }
        ui.toggle(R::new(b.x, terminal_y, b.w, 40), name, hint, s.theme_enabled(id), Act::SThemeApp(id));
        terminal_y += 46;
    }
    y = terminal_y;
    y = title(ui, b.x, y + 8, b.w, "fastfetch");
    modes(ui, y, [("свой конфиг", "fetch_own", !fetch), ("aspire · короткий", "fetch_mini", fetch && !s.fetch_full), ("aspire · с железом", "fetch_full", fetch && s.fetch_full)]);
    if fetch {
        y += 38;
        if st.restyle.fetch.is_some() {
            ui.wrap(crate::font::PX, R::new(b.x, y, b.w, 40), "свой config.jsonc активен; открыть fastfetch aspire можно кнопкой ниже", ui.t.text_dim, 2);
            y += 42;
        }
        ui.button(R::new(b.x, y, b.w, 28), "открыть fastfetch aspire", "play", Tone::Plain, false, crate::proc::have("fastfetch"), Act::SCycle("fetch_preview"));
    }
}

/// Busca la familia con el nombre que usa Fontconfig (sin distinguir mayúsculas); consulta directamente para incluir fuentes recién instaladas.
fn family(want: &str) -> Option<String> {
    let out = std::process::Command::new("fc-list").args([":", "family"]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).lines().flat_map(|l| l.split(',')).map(str::trim).find(|f| f.eq_ignore_ascii_case(want)).map(str::to_string)
}

impl App {
    /// Gestiona `SCycle` para los campos de fuentes; devuelve `true` si se procesó.
    pub fn font_cycle(&mut self, key: &str) -> bool {
        // «Fuente propia»: aplica el nombre del campo a la shell, las aplicaciones o el terminal.
        if let Some(to) = key.strip_prefix("font_own_") {
            let want = self.st.font_field.text.trim().to_string();
            if want.is_empty() {
                return true;
            }
            let Some(fam) = family(&want) else {
                self.toast_note("шрифт", &crate::tf!("нет такого шрифта: {}", "no such font installed: {}", "fonte não instalada: {}", want));
                return true;
            };
            let k = match to {
                "ui" => "font_ui",
                "mono" => "font_mono",
                _ => "font_shell",
            };
            if let Some(f) = field(&mut self.st.set, k) {
                *f = fam;
            }
            // Igual que al cargar los ajustes, elimina del nombre cualquier carácter que pudiera romper configuraciones de aplicaciones.
            self.st.set.sanitize();
            self.st.font_field.set("");
            self.st.field_focus = None;
            self.settings_changed();
            if k != "font_shell" {
                self.apply_fonts();
            }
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
            _ => {
                let Some(cur) = field(s, key) else { return false };
                let opts = options(key, cur);
                let i = opts.iter().position(|x| x == cur).unwrap_or(0);
                *cur = opts[(i + 1) % opts.len()].clone();
            }
        }
        self.settings_changed();
        if matches!(key, "font_ui" | "font_mono" | "font_pt") {
            self.apply_fonts();
        }
        true
    }
}
