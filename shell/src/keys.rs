// Atajos: catálogo de Aspire Shell para MangoWM y ajustes de distribución del teclado.
// Las combinaciones y acciones se definen en la configuración del compositor (~/.config/mango/bind.toml);
// la plantilla de Aspire está en config/mango/bind.toml. La distribución se guarda en ~/.config/mango/aspire-shell.toml.
//
// i18n: inline pairs; cada atajo incluye su nombre en ruso y en inglés.

use crate::app::{App, State};
use crate::font::PX;
use crate::gfx::R;
use crate::ui::{Act, Tone, Ui};
use serde::{Deserialize, Serialize};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

pub struct Bind {
    pub id: &'static str,
    /// Combinación predeterminada de MangoWM; vacía si no está asignada.
    pub key: &'static str,
    /// Acción de MangoWM, solo como referencia; la plantilla está en config/mango/bind.toml.
    pub act: &'static str,
    pub ru: &'static str,
    pub en: &'static str,
}

const fn b(id: &'static str, key: &'static str, act: &'static str, ru: &'static str, en: &'static str) -> Bind {
    Bind { id, key, act, ru, en }
}

/// Combinaciones para cambiar la distribución del teclado (opciones de XKB).
pub const SWITCHES: &[(&str, &str)] = &[
    ("grp:alt_shift_toggle", "Alt+Shift"),
    ("grp:ctrl_shift_toggle", "Ctrl+Shift"),
    ("grp:caps_toggle", "Caps Lock"),
    ("grp:alt_space_toggle", "Alt+Space"),
    ("", "нет"),
];

/// Distribuciones inferidas de LANG y LC_* (entorno y /etc/locale.conf): inglés usa us
/// (en_GB usa gb) y los demás idiomas añaden la suya.
fn locale_layouts() -> Vec<&'static str> {
    let mut locs: Vec<String> = ["LC_ALL", "LANG", "LC_MESSAGES", "LC_TIME", "LC_ADDRESS", "LC_NAME", "LC_TELEPHONE", "LC_MONETARY", "LC_PAPER", "LC_MEASUREMENT", "LC_NUMERIC"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .collect();
    if let Ok(t) = std::fs::read_to_string("/etc/locale.conf") {
        locs.extend(t.lines().filter_map(|l| l.split_once('=')).map(|(_, v)| v.trim().trim_matches('"').to_string()));
    }
    let mut out: Vec<&str> = vec![];
    for l in &locs {
        let base = l.split(['.', '@']).next().unwrap_or("");
        let (lang, cc) = base.split_once('_').unwrap_or((base, ""));
        let lay = match (lang, cc) {
            ("" | "C" | "POSIX", _) => continue,
            ("en", "GB") => "gb",
            ("en", _) | ("nl", _) | ("zh", _) | ("vi", _) | ("id", _) | ("ms", _) => "us",
            ("de", "CH") | ("fr", "CH") => "ch",
            ("fr", "CA") => "ca",
            ("fr", "BE") => "be",
            ("pt", "BR") => "br",
            ("es", "ES") | ("es", "") => "es",
            ("es", _) => "latam",
            ("uk", _) => "ua",
            ("be", _) => "by",
            ("kk", _) => "kz",
            ("sr", _) => "rs",
            ("el", _) => "gr",
            ("he", _) => "il",
            ("ar", _) => "ara",
            ("fa", _) => "ir",
            ("hi", _) => "in",
            ("ka", _) => "ge",
            ("hy", _) => "am",
            ("cs", _) => "cz",
            ("sl", _) => "si",
            ("sv", _) => "se",
            ("da", _) => "dk",
            ("nb" | "nn" | "no", _) => "no",
            ("et", _) => "ee",
            ("ja", _) => "jp",
            ("ko", _) => "kr",
            // En estos idiomas, el nombre de la distribución coincide con el código de idioma.
            _ => match ["ru", "de", "fr", "it", "pt", "pl", "sk", "hr", "hu", "ro", "fi", "lv", "lt", "tr", "bg", "th"].into_iter().find(|x| *x == lang) {
                Some(x) => x,
                None => continue,
            },
        };
        if !out.contains(&lay) {
            out.push(lay);
        }
    }
    out
}

/// Convierte listas separadas por comas de distribuciones y variantes en pares y limpia sus nombres.
fn pairs(lay: &str, var: &str) -> Vec<(String, String)> {
    let clean = |s: &str| s.trim().chars().filter(|c| c.is_ascii_alphanumeric() || "_-".contains(*c)).collect::<String>();
    let vars: Vec<&str> = var.split(',').collect();
    lay.split(',').enumerate().map(|(i, l)| (clean(l), clean(vars.get(i).copied().unwrap_or("")))).filter(|(l, _)| !l.is_empty()).collect()
}

/// Extrae una opción como `Option "XkbLayout" "de"` de la configuración de localed.
fn xorg_opt(t: &str, name: &str) -> Option<String> {
    t.lines().find_map(|l| {
        let w: Vec<&str> = l.split('"').collect();
        (w.len() >= 4 && w[0].trim() == "Option" && w[1] == name).then(|| w[3].to_string())
    })
}

/// Extrae `XKBLAYOUT="de"` de /etc/default/keyboard (Debian) o /etc/vconsole.conf (systemd ≥ 255).
fn shell_var(t: &str, name: &str) -> Option<String> {
    t.lines().find_map(|l| l.trim().strip_prefix(name)?.strip_prefix('=').map(|v| v.trim().trim_matches(['"', '\'']).to_string()))
}

/// Distribución elegida para el sistema (localectl o instalador), conservando variantes como Dvorak,
/// Colemak y AZERTY (#40). Las variables de entorno XKB_DEFAULT_* tienen prioridad sobre los archivos.
pub fn system_layouts() -> Vec<(String, String)> {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    if let Some(l) = env("XKB_DEFAULT_LAYOUT") {
        return pairs(&l, &env("XKB_DEFAULT_VARIANT").unwrap_or_default());
    }
    if let Ok(t) = std::fs::read_to_string("/etc/X11/xorg.conf.d/00-keyboard.conf") {
        if let Some(l) = xorg_opt(&t, "XkbLayout").filter(|l| !l.trim().is_empty()) {
            return pairs(&l, &xorg_opt(&t, "XkbVariant").unwrap_or_default());
        }
    }
    for f in ["/etc/default/keyboard", "/etc/vconsole.conf"] {
        let Ok(t) = std::fs::read_to_string(f) else { continue };
        if let Some(l) = shell_var(&t, "XKBLAYOUT").filter(|l| !l.trim().is_empty()) {
            return pairs(&l, &shell_var(&t, "XKBVARIANT").unwrap_or_default());
        }
    }
    vec![]
}

const NON_LATIN: &[&str] = &["ru", "ua", "by", "kz", "bg", "rs", "gr", "il", "ara", "ir", "in", "th", "ge", "am", "jp", "kr"];

/// «Auto»: usa la distribución del sistema y, si solo es us (valor habitual del instalador) o está vacía,
/// añade también las de los idiomas del sistema. Las no latinas van después de la latina para que
/// los atajos y las contraseñas sigan escribiéndose con la distribución latina.
fn auto_pairs(system: Vec<(String, String)>, locale: &[&str]) -> Vec<(String, String)> {
    let plain = system.iter().all(|(l, v)| l == "us" && v.is_empty());
    let mut out = system;
    if plain {
        for l in locale {
            if !out.iter().any(|(x, _)| x == l) {
                out.push((l.to_string(), String::new()));
            }
        }
    }
    if !out.is_empty() && out.iter().all(|(l, _)| NON_LATIN.contains(&l.as_str())) {
        out.insert(0, ("us".into(), String::new()));
    }
    // La distribución latina va primero para escribir contraseñas y atajos; las demás conservan su orden.
    out.sort_by_key(|(l, _)| NON_LATIN.contains(&l.as_str()));
    if out.is_empty() {
        out.push(("us".into(), String::new()));
    }
    out
}

fn auto() -> Vec<(String, String)> {
    auto_pairs(system_layouts(), &locale_layouts())
}

/// Distribuciones automáticas para la ayuda de la pestaña, por ejemplo «us, de(nodeadkeys)».
pub fn auto_layout() -> String {
    auto().iter().map(|(l, v)| if v.is_empty() { l.clone() } else { format!("{l}({v})") }).collect::<Vec<_>>().join(",")
}

/// Valor personalizado de distribuciones (letras, números, _, -, paréntesis y comas); vacío significa automático.
fn own_layouts(set: &crate::config::Settings) -> String {
    let own: String = set.kb_layout.chars().filter(|c| c.is_ascii_alphanumeric() || "_-(),".contains(*c)).collect();
    own.split(',').filter(|s| !s.is_empty()).collect::<Vec<_>>().join(",")
}

/// Distribuciones XKB personalizadas o automáticas.
pub fn layouts(set: &crate::config::Settings) -> String {
    let own = own_layouts(set);
    if own.is_empty() {
        auto().into_iter().map(|(l, _)| l).collect::<Vec<_>>().join(",")
    } else {
        own
    }
}

/// Variantes XKB separadas por comas: solo se usan las automáticas del sistema; si no hay, queda vacío.
pub fn variants(set: &crate::config::Settings) -> String {
    if !own_layouts(set).is_empty() {
        return String::new();
    }
    let a = auto();
    if a.iter().all(|(_, v)| v.is_empty()) {
        return String::new();
    }
    a.into_iter().map(|(_, v)| v).collect::<Vec<_>>().join(",")
}

/// Catálogo de atajos de Aspire Shell para MangoWM (véase config/mango/bind.toml).
#[rustfmt::skip]
pub const BINDS: &[Bind] = &[
    b("terminal", "SUPER+Return", "spawn,kitty --single-instance", "терминал kitty", "Kitty terminal"),
    b("terminal-foot", "ALT+Return", "spawn,foot", "терминал foot", "Foot terminal"),
    b("launcher", "ALT+space", "spawn_shell,~/.local/bin/aspire-shell open launcher", "меню программ", "App launcher"),
    b("files", "SUPER+e", "spawn,aspire-files", "файлы", "Files"),
    b("clipboard", "SUPER+v", "spawn_shell,~/.local/bin/aspire-shell open clipboard", "буфер обмена", "Clipboard"),
    b("control", "SUPER+space", "spawn_shell,~/.local/bin/aspire-shell msg control", "панель управления", "Control center"),
    b("settings-bar", "SUPER+ALT+b", "spawn_shell,~/.local/bin/aspire-shell open settings:bar", "настройки бара", "Bar settings"),
    b("settings-color", "SUPER+t", "spawn_shell,~/.local/bin/aspire-shell open settings:color", "цвета и тема", "Colours and theme"),
    b("settings-system", "SUPER+p", "spawn_shell,~/.local/bin/aspire-shell open settings:system", "настройки системы", "System settings"),
    b("walls", "SUPER+w", "spawn_shell,~/.local/bin/aspire-shell open walls", "выбор обоев", "Wallpaper picker"),
    b("lock", "SUPER+Escape", "spawn_shell,~/.local/bin/aspire-shell open lock", "заблокировать", "Lock screen"),
    b("power", "SUPER+x", "spawn_shell,~/.local/bin/aspire-shell open power", "меню питания", "Power menu"),
    b("bar", "SUPER+q", "spawn_shell,~/.local/bin/aspire-shell msg bar", "спрятать бар", "Toggle bar"),
    b("browser", "SUPER+B", "spawn_shell,~/.local/bin/aspire-shell open browser", "браузер по умолчанию", "Default browser"),
    b("layout", "SUPER+n", "switch_layout", "следующая раскладка окон", "Next window layout"),
    b("minimize", "SUPER+i", "minimized,", "свернуть окно", "Minimize window"),
    b("restore", "SUPER+SHIFT+I", "restore_minimized", "вернуть свёрнутое", "Restore minimized"),

    b("close", "ALT+q", "killclient,", "закрыть окно", "Close window"),
    b("fullscreen", "ALT+p", "togglefullscreen,", "на весь экран", "Fullscreen"),
    b("fake-fullscreen", "ALT+SHIFT+f", "togglefakefullscreen,", "на весь экран без рамок", "Fake fullscreen"),
    b("maximize", "ALT+f", "togglemaximizescreen,", "развернуть окно", "Maximize window"),
    b("float", "ALT+w", "togglefloating,", "плавающее окно", "Toggle floating"),
    b("scratchpad", "ALT+z", "toggle_scratchpad", "скрытая заметка (scratchpad)", "Scratchpad"),

    b("focus-left", "ALT+Left", "focusdir,left", "фокус влево", "Focus left"),
    b("focus-right", "ALT+Right", "focusdir,right", "фокус вправо", "Focus right"),
    b("focus-up", "ALT+Up", "focusdir,up", "фокус вверх", "Focus up"),
    b("focus-down", "ALT+Down", "focusdir,down", "фокус вниз", "Focus down"),
    b("swap-left", "SUPER+SHIFT+Left", "exchange_client,left", "окно влево", "Swap window left"),
    b("swap-right", "SUPER+SHIFT+Right", "exchange_client,right", "окно вправо", "Swap window right"),
    b("swap-up", "SUPER+SHIFT+Up", "exchange_client,up", "окно вверх", "Swap window up"),
    b("swap-down", "SUPER+SHIFT+Down", "exchange_client,down", "окно вниз", "Swap window down"),

    b("tag-left", "SUPER+Left", "viewtoleft,0", "тег слева", "Tag on the left"),
    b("tag-right", "SUPER+Right", "viewtoright,0", "тег справа", "Tag on the right"),
    b("tag-move-left", "SUPER+CTRL+Left", "tagtoleft,0", "окно на тег слева", "Window to left tag"),
    b("tag-move-right", "SUPER+CTRL+Right", "tagtoright,0", "окно на тег справа", "Window to right tag"),
    b("tag-toggle", "ALT+o", "toggleoverview,0", "обзор тегов", "Overview"),

    b("shot", "SUPER+SHIFT+s", "spawn_shell,~/.local/bin/aspire-shell open screenshot:area", "скриншот области", "Screenshot: area"),
    b("shot-screen", "Print", "spawn_shell,~/.local/bin/aspire-shell open screenshot:screen", "скриншот монитора", "Screenshot: monitor"),
    b("shot-window", "SUPER+CTRL+s", "spawn_shell,~/.local/bin/aspire-shell open screenshot:window", "скриншот окна", "Screenshot: window"),

    b("vol-up", "XF86AudioRaiseVolume", "spawn_shell,wpctl set-volume -l 3.0 @DEFAULT_AUDIO_SINK@ 5%+", "громче", "Volume up"),
    b("vol-down", "XF86AudioLowerVolume", "spawn_shell,wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-", "тише", "Volume down"),
    b("mute", "XF86AudioMute", "spawn_shell,wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle", "без звука", "Mute"),
    b("mic-mute", "XF86AudioMicMute", "spawn_shell,wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle", "микрофон выкл / вкл", "Mute microphone"),
    b("play", "XF86AudioPlay", "spawn_shell,~/.local/bin/aspire-shell msg media play-pause || playerctl play-pause", "пауза / играть", "Play / pause"),
    b("next", "XF86AudioNext", "spawn_shell,~/.local/bin/aspire-shell msg media next || playerctl next", "следующий трек", "Next track"),
    b("prev", "XF86AudioPrev", "spawn_shell,~/.local/bin/aspire-shell msg media previous || playerctl previous", "предыдущий трек", "Previous track"),
    b("bright-up", "XF86MonBrightnessUp", "spawn_shell,~/.local/bin/aspire-shell msg bright up || brightnessctl set 5%+", "ярче", "Brightness up"),
    b("bright-down", "XF86MonBrightnessDown", "spawn_shell,~/.local/bin/aspire-shell msg bright down || brightnessctl set 5%-", "темнее", "Brightness down"),
    b("quit", "SUPER+SHIFT+m", "quit", "выйти из MangoWM", "Quit MangoWM"),
];

pub const CATEGORIES: &[(&str, &str, &str)] = &[
    ("shell", "Оболочка", "Shell"),
    ("apps", "Приложения", "Applications"),
    ("windows", "Окна", "Windows"),
    ("focus", "Фокус", "Focus"),
    ("moving", "Перемещение", "Moving"),
    ("tags", "Теги", "Tags"),
    ("layout", "Раскладка", "Layout"),
    ("screenshots", "Снимки", "Screenshots"),
    ("media", "Медиа", "Media"),
    ("system", "Система", "System"),
];

pub fn category_of(bind: &Bind) -> &'static str {
    match bind.id {
        "terminal" | "terminal-foot" | "launcher" | "files" | "browser" => "apps",
        "minimize" | "restore" | "close" | "fullscreen" | "fake-fullscreen" | "maximize" | "float" | "scratchpad" => "windows",
        id if id.starts_with("focus-") => "focus",
        "tag-move-left" | "tag-move-right" => "moving",
        id if id.starts_with("swap-") || id.starts_with("move-") => "moving",
        id if id.starts_with("tag-") => "tags",
        "layout" => "layout",
        id if id.starts_with("shot") => "screenshots",
        "vol-up" | "vol-down" | "mute" | "mic-mute" | "play" | "next" | "prev" => "media",
        "bright-up" | "bright-down" | "quit" => "system",
        _ => "shell",
    }
}

fn category_title(id: &str) -> &'static str {
    let (_, ru, en) = CATEGORIES.iter().find(|(key, _, _)| *key == id).unwrap_or(&CATEGORIES[0]);
    crate::i18n::select(ru, en)
}

/// Comando personalizado para un atajo, conservado por compatibilidad con ajustes antiguos.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Custom {
    pub key: String,
    pub cmd: String,
}

/// Estado de la pestaña de atajos y distribuciones.
#[derive(Default)]
pub struct KeysUi {
    /// Campo de distribución del teclado.
    pub lay: crate::ui::Field,
    /// Atajo que espera que se pulse una combinación.
    pub capture: Option<&'static str>,
    /// Comando del atajo propio que se está escribiendo.
    pub cmd: crate::ui::Field,
    /// Tecla elegida para el atajo propio nuevo (vacía: aún sin capturar).
    pub new_key: String,
    /// Atajo propio cuya tecla se captura: índice existente o `usize::MAX` para uno nuevo.
    pub custom_capture: Option<usize>,
    pub note: String,
    pub category: String,
}

pub fn title_of(b: &Bind) -> &'static str {
    crate::i18n::select(b.ru, b.en)
}

/// Combinación vigente del atajo: personalizada o predeterminada.
pub fn key_of(set: &crate::config::Settings, b: &Bind) -> String {
    set.binds.get(b.id).cloned().unwrap_or_else(|| b.key.to_string())
}

/// Comprueba que la combinación pueda escribirse en la configuración: letras, números, «+» y «_».
pub fn key_ok(k: &str) -> bool {
    let tail_ok = if let Some(p) = k.strip_suffix("++") { !p.is_empty() && !p.ends_with('+') } else { !k.ends_with('+') };
    !k.is_empty() && k.len() <= 64 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '_') && !k.starts_with('+') && tail_ok
}

/// Escapa una cadena para escribirla entre comillas en TOML.
fn toml_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            c if c.is_control() => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Convierte una combinación al formato de MangoWM: Mod/Super pasa a SUPER y los demás modificadores se conservan.
fn mango_key(k: &str) -> String {
    let k = k.trim();
    if k.is_empty() {
        return String::new();
    }
    if let Some(rest) = k.strip_suffix("++") {
        let mods: Vec<&str> = if rest.is_empty() { vec![] } else { rest.split('+').filter(|s| !s.is_empty()).collect() };
        return if mods.is_empty() { "plus".into() } else { format!("{}+plus", mango_mods(&mods)) };
    }
    let parts: Vec<&str> = k.split('+').collect();
    if let Some((key, mods)) = parts.split_last() {
        if mods.is_empty() {
            key.to_string()
        } else {
            format!("{}+{}", mango_mods(mods), key)
        }
    } else {
        k.to_string()
    }
}

fn mango_mods(mods: &[&str]) -> String {
    mods.iter()
        .map(|m| match m.to_ascii_lowercase().as_str() {
            "mod" | "super" | "win" | "mod4" => "SUPER",
            "ctrl" | "control" => "CTRL",
            "alt" | "mod1" => "ALT",
            "shift" => "SHIFT",
            _ => *m,
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Genera una referencia TOML de atajos para MangoWM (`[bind.default]`).
pub fn toml(set: &crate::config::Settings) -> String {
    let mut o = String::from("# Aspire Shell bindings for MangoWM (~/.config/mango/bind.toml).\n# The live configuration is bind.toml; this is a reference built from the current settings.\n[bind.default]\n");
    for b in BINDS {
        let key = mango_key(&key_of(set, b));
        if key.is_empty() || !key_ok(&key) {
            continue;
        }
        o += &format!("{} = {}\n", toml_str(&key), toml_str(b.act));
    }
    for c in &set.custom_binds {
        let key = mango_key(&c.key);
        let cmd = c.cmd.trim();
        if key.is_empty() || cmd.is_empty() || !key_ok(&key) {
            continue;
        }
        o += &format!("{} = {}\n", toml_str(&key), toml_str(&format!("spawn_shell,{cmd}")));
    }
    o
}

fn bind_entry(line: &str) -> Option<(bool, String, String)> {
    let trimmed = line.trim_start();
    let (disabled, body) = if let Some(body) = trimmed.strip_prefix("# ASPIRE-SHELL disabled: ") { (true, body) } else { (false, trimmed) };
    let (key, action) = body.split_once('=')?;
    let unquote = |value: &str| {
        let value = value.trim();
        let value = value.strip_prefix('"')?.strip_suffix('"')?;
        Some(value.replace("\\\"", "\"").replace("\\\\", "\\"))
    };
    Some((disabled, unquote(key)?, unquote(action)?))
}

fn rewrite_bind(text: &str, bind: &Bind, key: &str) -> Option<String> {
    let mut in_default = false;
    let mut changed = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_default = trimmed == "[bind.default]";
        }
        // Solo la primera línea de esta acción: la plantilla tiene alias de la misma orden en otras
        // teclas y reescribirlos todos los convertía en duplicados (avisos de conflicto de MangoWM).
        if in_default && !changed {
            if let Some((_, old_key, action)) = bind_entry(line) {
                if action == bind.act {
                    let indent = &line[..line.len() - line.trim_start().len()];
                    let replacement = if key.is_empty() {
                        format!("{indent}# ASPIRE-SHELL disabled: {} = {}", toml_str(&old_key), toml_str(&action))
                    } else {
                        format!("{indent}{} = {}", toml_str(key), toml_str(&action))
                    };
                    lines.push(replacement);
                    changed = true;
                    continue;
                }
            }
        }
        lines.push(line.to_string());
    }
    changed.then(|| lines.join("\n") + "\n")
}

fn active_binding(text: &str, key: &str) -> Option<(String, String)> {
    let mut in_default = false;
    for line in text.lines() {
        if line.trim().starts_with('[') {
            in_default = line.trim() == "[bind.default]";
        }
        if !in_default {
            continue;
        }
        if let Some((false, bound_key, action)) = bind_entry(line) {
            if bound_key.eq_ignore_ascii_case(key) {
                return Some((bound_key, action));
            }
        }
    }
    None
}

fn migrate_legacy_browser_bind(text: &str, key: &str) -> String {
    const OLD_ACTION: &str = "spawn,xdg-open about:blank";
    let Some(browser) = BINDS.iter().find(|bind| bind.id == "browser") else { return text.to_string() };
    let mut in_default = false;
    let mut changed = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim().starts_with('[') {
            in_default = line.trim() == "[bind.default]";
        }
        if in_default && !changed {
            if let Some((_, old_key, action)) = bind_entry(line) {
                if action == OLD_ACTION {
                    let indent = &line[..line.len() - line.trim_start().len()];
                    let replacement = if key.is_empty() {
                        format!("{indent}# ASPIRE-SHELL disabled: {} = {}", toml_str(&old_key), toml_str(browser.act))
                    } else {
                        format!("{indent}{} = {}", toml_str(key), toml_str(browser.act))
                    };
                    out.push(replacement);
                    changed = true;
                    continue;
                }
            }
        }
        out.push(line.to_string());
    }
    if changed { out.join("\n") + "\n" } else { text.to_string() }
}

fn ensure_browser_bind(text: &str, set: &crate::config::Settings) -> String {
    let Some(browser) = BINDS.iter().find(|bind| bind.id == "browser") else { return text.to_string() };
    let key = mango_key(&key_of(set, browser));
    if key.is_empty() || !key_ok(&key) {
        return text.to_string();
    }

    let mut out = text.to_string();
    if !set.binds.contains_key("bar") {
        if let Some(bar) = BINDS.iter().find(|bind| bind.id == "bar") {
            let mut in_default = false;
            let mut lines = Vec::new();
            for line in out.lines() {
                if line.trim().starts_with('[') {
                    in_default = line.trim() == "[bind.default]";
                }
                if in_default {
                    if let Some((false, old_key, action)) = bind_entry(line) {
                        if old_key.eq_ignore_ascii_case(&key) && action == bar.act {
                            lines.push(format!("# ASPIRE-SHELL disabled: {} = {}", toml_str(&old_key), toml_str(&action)));
                            continue;
                        }
                    }
                }
                lines.push(line.to_string());
            }
            out = lines.join("\n") + "\n";
        }
    }

    if out.lines().any(|line| bind_entry(line).is_some_and(|(_, _, action)| action == browser.act)) {
        return out;
    }
    if shortcut_conflict(set, "browser", &key) {
        eprintln!("aspire-shell: browser shortcut {key} conflicts with another Aspire shortcut");
        return out;
    }
    if let Some((_, action)) = active_binding(&out, &key) {
        eprintln!("aspire-shell: browser shortcut {key} is already used by {action}");
        return out;
    }
    append_bind(&out, &key, browser.act)
}

/// Quita líneas activas repetidas dentro de `[bind.default]` (misma tecla y misma orden):
/// una tecla con dos órdenes distintas se conserva para que MangoWM avise del conflicto real.
fn dedupe_binds(text: &str) -> String {
    let mut in_default = false;
    let mut seen: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_default = trimmed == "[bind.default]";
            seen.clear();
        }
        if in_default {
            if let Some((false, key, action)) = bind_entry(line) {
                if !seen.insert((key, action)) {
                    continue;
                }
            }
        }
        out.push(line.to_string());
    }
    out.join("\n") + "\n"
}

pub fn write(set: &crate::config::Settings) {
    let path = crate::config::config_dir().join("mango/bind.toml");
    let Ok(original) = std::fs::read_to_string(&path) else { return };
    let mut text = original.clone();
    let has_bind_settings = !set.binds.is_empty() || !set.custom_binds.is_empty();
    if has_bind_settings {
        for bind in BINDS {
            let Some(key) = set.binds.get(bind.id) else { continue };
            let key = mango_key(key);
            if !key.is_empty() && !key_ok(&key) {
                continue;
            }
            if let Some(updated) = rewrite_bind(&text, bind, &key) {
                text = updated;
            }
        }
    }
    let browser_key = set.binds.get("browser").map(|key| mango_key(key)).unwrap_or_else(|| mango_key("SUPER+B"));
    text = migrate_legacy_browser_bind(&text, &browser_key);
    text = ensure_browser_bind(&text, set);
    // atajos propios: se añaden al final de [bind.default] si aún no están
    for c in &set.custom_binds {
        let key = mango_key(&c.key);
        let cmd = c.cmd.trim();
        if key.is_empty() || cmd.is_empty() || !key_ok(&key) {
            continue;
        }
        let action = format!("spawn_shell,{cmd}");
        if !text.lines().any(|l| bind_entry(l).is_some_and(|(_, k, a)| k.eq_ignore_ascii_case(&key) && a == action)) {
            text = append_bind(&text, &key, &action);
        }
    }
    if has_bind_settings {
        text = dedupe_binds(&text);
    }
    if text == original {
        return;
    }
    let backup = path.with_file_name("bind.toml.bak-aspire-shell");
    if !backup.exists() && std::fs::copy(&path, &backup).is_err() {
        eprintln!("aspire-shell: could not back up {}", path.display());
        return;
    }
    match crate::config::write_atomic(&path, &text) {
        Ok(()) => crate::mango::run("reload_config"),
        Err(e) => eprintln!("aspire-shell: could not update {}: {e}", path.display()),
    }
}

/// Añade una línea al final de `[bind.default]` (crea la sección si el archivo no la tiene).
fn append_bind(text: &str, key: &str, action: &str) -> String {
    let line = format!("{} = {}", toml_str(key), toml_str(action));
    let mut out: Vec<String> = vec![];
    let (mut in_default, mut inserted, mut seen) = (false, false, false);
    for l in text.lines() {
        let trimmed = l.trim();
        if trimmed.starts_with('[') {
            if in_default && !inserted {
                // antes de las líneas en blanco que cierran la sección, no después
                let mut tail = vec![];
                while out.last().is_some_and(|l| l.trim().is_empty()) {
                    tail.push(out.pop().unwrap_or_default());
                }
                out.push(line.clone());
                out.extend(tail);
                inserted = true;
            }
            in_default = trimmed == "[bind.default]";
            seen |= in_default;
        }
        out.push(l.to_string());
    }
    if in_default && !inserted {
        out.push(line.clone());
    }
    if !seen {
        out.extend([String::new(), "[bind.default]".to_string(), line]);
    }
    out.join("\n") + "\n"
}

/// Quita del bind.toml la línea de un atajo propio (misma tecla y mismo comando) y recarga Mango.
pub fn remove_custom(c: &Custom) {
    let path = crate::config::config_dir().join("mango/bind.toml");
    let Ok(original) = std::fs::read_to_string(&path) else { return };
    let key = mango_key(&c.key);
    let action = format!("spawn_shell,{}", c.cmd.trim());
    let kept: Vec<&str> = original.lines().filter(|l| !bind_entry(l).is_some_and(|(_, k, a)| k.eq_ignore_ascii_case(&key) && a == action)).collect();
    let text = kept.join("\n") + "\n";
    if text == original {
        return;
    }
    let backup = path.with_file_name("bind.toml.bak-aspire-shell");
    if !backup.exists() && std::fs::copy(&path, &backup).is_err() {
        return;
    }
    if crate::config::write_atomic(&path, &text).is_ok() {
        crate::mango::run("reload_config");
    }
}

// ── Captura de combinaciones ────────────────────────────────────────────────

/// Devuelve la tecla por su posición evdev para letras, números y signos, de modo que coincida
/// entre las distribuciones rusa e inglesa; para las demás usa el keysym.
/// `raw_code` de SCTK ya es un código evdev (el código XKB equivale a ese valor más 8).
pub fn key_name(e: &KeyEvent) -> Option<String> {
    let code = e.raw_code;
    const ROW: [(u32, &str); 47] = [
        (2, "1"), (3, "2"), (4, "3"), (5, "4"), (6, "5"), (7, "6"), (8, "7"), (9, "8"), (10, "9"), (11, "0"),
        (12, "Minus"), (13, "Equal"), (16, "Q"), (17, "W"), (18, "E"), (19, "R"), (20, "T"), (21, "Y"), (22, "U"),
        (23, "I"), (24, "O"), (25, "P"), (26, "BracketLeft"), (27, "BracketRight"), (30, "A"), (31, "S"), (32, "D"),
        (33, "F"), (34, "G"), (35, "H"), (36, "J"), (37, "K"), (38, "L"), (39, "Semicolon"), (40, "Apostrophe"),
        (41, "Grave"), (43, "Backslash"), (44, "Z"), (45, "X"), (46, "C"), (47, "V"), (48, "B"), (49, "N"), (50, "M"),
        (51, "Comma"), (52, "Period"), (53, "Slash"),
    ];
    if let Some((_, n)) = ROW.iter().find(|(c, _)| *c == code) {
        return Some(n.to_string());
    }
    if e.keysym == Keysym::ISO_Left_Tab {
        return Some("Tab".into());
    }
    let n = e.keysym.name()?;
    let n = n.strip_prefix("XK_").map(String::from).or_else(|| n.strip_prefix("XF86XK_").map(|x| format!("XF86{x}")))?;
    Some(n)
}

/// Devuelve la letra usada por los atajos de la shell (Ctrl+A/C/V/U/P en campos y letras del menú
/// de energía): en distribuciones latinas usa la letra impresa en la tecla (AZERTY, Dvorak, Colemak);
/// en las demás, como la rusa, usa la posición QWERTY.
pub fn latin_letter(e: &KeyEvent) -> Option<char> {
    let k = e.keysym.raw();
    if (0x41..=0x5a).contains(&k) || (0x61..=0x7a).contains(&k) {
        return Some((k as u8 as char).to_ascii_uppercase());
    }
    key_name(e).filter(|n| n.len() == 1).and_then(|n| n.chars().next()).filter(char::is_ascii_uppercase)
}

// ── Pestaña de atajos ───────────────────────────────────────────────────────

/// Sección «Distribución»: códigos XKB y combinación para alternar (asistente de primer arranque).
pub(crate) fn layout_rows(ui: &mut Ui, st: &State, list: R, mut ry: i32) -> i32 {
    let t = ui.t;
    let s = &st.set;
    let focused = st.field_focus == Some("kb_layout");
    let ph = if s.kb_layout.trim().is_empty() {
        crate::tf!("авто по языкам системы: {}", "automatic from the system languages: {}", "automático pelos idiomas do sistema: {}", auto_layout())
    } else {
        crate::tf!("свои: {}", "your own: {}", "personalizado: {}", layouts(s))
    };
    ui.text_in(PX, R::new(list.x, ry, list.w, 20), "раскладки — коды xkb через запятую, первая по умолчанию", t.text_dim);
    ry += 24;
    ui.field(R::new(list.x, ry, list.w - 130, 26), &st.keys.lay, &ph, focused, false, Act::SField("kb_layout"));
    ui.button(R::new(list.right() - 120, ry, 120, 26), "применить", "check", Tone::Plain, false, true, Act::SCycle("kb_apply"));
    ry += 36;
    let sw = SWITCHES.iter().find(|x| x.0 == s.kb_switch).map(|x| x.1).unwrap_or("свои");
    crate::settings::opt_btn(ui, R::new(list.x, ry, list.w, 26), "переключать раскладку", sw, Act::SCycle("kb_switch"));
    ry += 36;
    let note = "us, gb, de, fr, es, it, pl, ru, ua… Пустое поле — авто. MangoWM: ~/.config/mango/config.toml и aspire-shell.toml.";
    ui.wrap(PX, R::new(list.x, ry, list.w, 60), note, t.text_faint, 3);
    ry + 60
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let mut y = crate::settings::title(ui, b.x, b.y, b.w, "клавиши");
    y = crate::settings::title(ui, b.x, y, b.w, "сочетания Aspire Shell");
    let hint = if !st.keys.note.is_empty() {
        st.keys.note.clone()
    } else if st.keys.capture.is_some() {
        crate::tf!("нажми сочетание; Esc отмена, Backspace снять", "press a shortcut; Esc cancels, Backspace unbinds", "pressione o atalho; Esc cancela, Backspace remove")
    } else {
        crate::tf!("нажми строку и затем комбинацию; изменения сразу запишутся в MangoWM", "click a row, then press a shortcut; MangoWM is updated immediately", "clique numa linha e pressione o atalho; o MangoWM será atualizado")
    };
    ui.wrap(PX, R::new(b.x, y, b.w, 32), &hint, t.text_faint, 2);
    y += 34;
    let selected = if CATEGORIES.iter().any(|(id, _, _)| *id == st.keys.category) {
        st.keys.category.as_str()
    } else {
        "shell"
    };
    let columns = 4;
    let gap = 6;
    let width = (b.w - gap * (columns - 1)) / columns;
    for (i, (id, _, _)) in CATEGORIES.iter().enumerate() {
        let col = i as i32 % columns;
        let row = i as i32 / columns;
        let rect = R::new(b.x + col * (width + gap), y + row * 30, width, 26);
        ui.button(rect, category_title(id), "keys", Tone::Ghost, selected == *id, true, Act::KeyCategory(id));
    }
    y += CATEGORIES.len().div_ceil(columns as usize) as i32 * 30 + 4;
    let reset = crate::tf!("сброс", "reset", "redefinir");
    let reset_w = 108;
    let key_w = 210;
    for bind in BINDS.iter().filter(|bind| category_of(bind) == selected) {
        let row = R::new(b.x, y, b.w, 30);
        let key = key_of(&st.set, bind);
        let capturing = st.keys.capture == Some(bind.id);
        ui.cv.pxbox(row, &crate::gfx::BoxStyle::new(if capturing { t.surface_hi } else { t.surface }, if capturing { t.red } else { t.border }));
        ui.text_in(PX, R::new(row.x + 7, row.y, row.w - key_w - reset_w - 24, row.h), title_of(bind), t.text);
        let value = if capturing {
            crate::tf!("нажми…", "press…", "pressione…")
        } else if key.is_empty() {
            crate::tf!("не назначено", "unassigned", "sem atalho")
        } else {
            key.clone()
        };
        ui.button(R::new(row.right() - key_w - reset_w - 8, row.y + 2, key_w, 26), &value, "keys", Tone::Plain, capturing, true, Act::KeyCapture(bind.id));
        ui.button(R::new(row.right() - reset_w - 2, row.y + 2, reset_w, 26), &reset, "check", Tone::Ghost, key == bind.key, key != bind.key, Act::KeyReset(bind.id));
        y += 34;
    }
    // ── atajos propios: comando + tecla; se añaden al bind.toml como spawn_shell ──
    y += 10;
    y = crate::settings::title(ui, b.x, y, b.w, "свои сочетания");
    let row = R::new(b.x, y, b.w, 30);
    let (add_w, key_w) = (92, 150);
    let cmd_w = row.w - add_w - key_w - 16;
    let focused = st.field_focus == Some("custom_bind");
    ui.field(R::new(row.x, row.y, cmd_w, 30), &st.keys.cmd, "команда: aspire-shell open walls", focused, false, Act::SField("custom_bind"));
    let capturing = st.keys.custom_capture == Some(usize::MAX);
    let key_txt = if capturing {
        crate::tf!("нажми…", "press…", "pressione…").to_string()
    } else if st.keys.new_key.is_empty() {
        crate::tf!("клавиша", "key", "tecla").to_string()
    } else {
        st.keys.new_key.clone()
    };
    ui.button(R::new(row.x + cmd_w + 8, row.y, key_w, 30), &key_txt, "keys", Tone::Plain, capturing, true, Act::KeyCaptureCustom(usize::MAX));
    ui.button(R::new(row.right() - add_w, row.y, add_w, 30), "добавить", "plus", Tone::Primary, false, true, Act::CustomAdd);
    y += 38;
    for (i, c) in st.set.custom_binds.iter().enumerate() {
        let row = R::new(b.x, y, b.w, 30);
        ui.cv.pxbox(row, &crate::gfx::BoxStyle::new(t.surface, t.border));
        let capturing = st.keys.custom_capture == Some(i);
        let k = if capturing {
            crate::tf!("нажми…", "press…", "pressione…").to_string()
        } else if c.key.is_empty() {
            crate::tf!("не назначено", "unassigned", "sem atalho").to_string()
        } else {
            c.key.clone()
        };
        ui.button(R::new(row.x + 4, row.y + 2, key_w, 26), &k, "keys", Tone::Plain, capturing, true, Act::KeyCaptureCustom(i));
        ui.text_in(PX, R::new(row.x + key_w + 12, row.y, row.w - key_w - 44, row.h), &c.cmd, t.text);
        ui.ghost(R::new(row.right() - 26, row.y + 2, 24, 26), "close", Act::CustomDel(i));
        y += 34;
    }
}

impl App {
    pub fn keys_capture(&mut self, id: Option<String>) {
        self.st.keys.capture = id.and_then(|id| BINDS.iter().find(|bind| bind.id == id).map(|bind| bind.id));
        // una captura empieza de cero: la de los atajos propios también
        self.st.keys.custom_capture = None;
        self.st.keys.note.clear();
        self.dirty(&crate::app::SKind::Modal);
    }

    pub fn keys_reset(&mut self, id: &'static str) {
        let Some(bind) = BINDS.iter().find(|bind| bind.id == id) else { return };
        if shortcut_conflict(&self.st.set, id, bind.key) {
            self.st.keys.note = crate::tf!("такое сочетание уже занято", "that shortcut is already assigned", "esse atalho já está em uso");
            self.dirty(&crate::app::SKind::Modal);
            return;
        }
        self.st.set.binds.insert(id.to_string(), bind.key.to_string());
        self.st.keys.capture = None;
        self.st.keys.note = crate::tf!("сочетание сброшено", "shortcut restored", "atalho restaurado");
        self.settings_changed();
    }

    pub fn keys_key(&mut self, e: &KeyEvent) -> bool {
        if let Some(idx) = self.st.keys.custom_capture {
            return self.custom_key(e, idx);
        }
        let Some(id) = self.st.keys.capture else { return false };
        let no_mods = !(self.mods.ctrl || self.mods.alt || self.mods.logo || self.mods.shift);
        if e.keysym == Keysym::Escape && no_mods {
            self.st.keys.capture = None;
            self.st.keys.note = crate::tf!("запись отменена", "recording cancelled", "gravação cancelada");
            self.dirty(&crate::app::SKind::Modal);
            return true;
        }
        if e.keysym == Keysym::BackSpace && no_mods {
            self.st.set.binds.insert(id.to_string(), String::new());
            self.st.keys.capture = None;
            self.st.keys.note = crate::tf!("сочетание снято", "shortcut unassigned", "atalho removido");
            self.settings_changed();
            return true;
        }
        let Some(key) = key_name(e) else { return true };
        if is_modifier_key(&key) {
            return true;
        }
        let Some(combo) = combo_name(&key, self.mods.logo, self.mods.ctrl, self.mods.alt, self.mods.shift) else {
            self.st.keys.note = crate::tf!("эта клавиша не поддерживается MangoWM", "MangoWM cannot use that key name", "o MangoWM não aceita esse nome de tecla");
            self.dirty(&crate::app::SKind::Modal);
            return true;
        };
        if shortcut_conflict(&self.st.set, id, &combo) {
            self.st.keys.note = crate::tf!("такое сочетание уже назначено другой команде", "that shortcut is already assigned to another action", "esse atalho já está atribuído a outra ação");
            self.dirty(&crate::app::SKind::Modal);
            return true;
        }
        self.st.set.binds.insert(id.to_string(), combo);
        self.st.keys.capture = None;
        self.st.keys.note = crate::tf!("сочетание сохранено; MangoWM перечитал bind.toml", "shortcut saved; MangoWM reloaded bind.toml", "atalho salvo; MangoWM releu bind.toml");
        self.settings_changed();
        true
    }

    /// Captura la tecla de un atajo propio: índice existente o `usize::MAX` para el nuevo.
    fn custom_key(&mut self, e: &KeyEvent, idx: usize) -> bool {
        let no_mods = !(self.mods.ctrl || self.mods.alt || self.mods.logo || self.mods.shift);
        if e.keysym == Keysym::Escape && no_mods {
            self.st.keys.custom_capture = None;
            self.st.keys.note = crate::tf!("запись отменена", "recording cancelled", "captura cancelada").to_string();
            self.dirty(&crate::app::SKind::Modal);
            return true;
        }
        let Some(key) = key_name(e) else { return true };
        if is_modifier_key(&key) {
            return true;
        }
        let Some(combo) = combo_name(&key, self.mods.logo, self.mods.ctrl, self.mods.alt, self.mods.shift) else {
            self.st.keys.note = crate::tf!("эта клавиша не поддерживается MangoWM", "MangoWM cannot use that key name", "MangoWM no admite ese nombre de tecla").to_string();
            self.dirty(&crate::app::SKind::Modal);
            return true;
        };
        let cur = self.st.set.custom_binds.get(idx).map(|c| c.key.clone()).unwrap_or_default();
        if mango_key(&combo) != mango_key(&cur) && shortcut_conflict(&self.st.set, "", &combo) {
            self.st.keys.note = crate::tf!("такое сочетание уже занято", "that shortcut is already assigned", "ese atajo ya está en uso").to_string();
            self.dirty(&crate::app::SKind::Modal);
            return true;
        }
        if idx == usize::MAX {
            self.st.keys.new_key = combo;
        } else if let Some(c) = self.st.set.custom_binds.get_mut(idx) {
            c.key = combo;
            self.settings_changed();
        }
        self.st.keys.custom_capture = None;
        true
    }

    /// Añade el atajo propio escrito (comando + tecla capturada).
    pub fn custom_add(&mut self) {
        let key = self.st.keys.new_key.trim().to_string();
        let cmd = self.st.keys.cmd.text.trim().to_string();
        if key.is_empty() || cmd.is_empty() {
            self.st.keys.note = crate::tf!("нужны команда и клавиша", "a command and a key are needed", "precisa de comando e tecla").to_string();
        } else if shortcut_conflict(&self.st.set, "", &key) {
            self.st.keys.note = crate::tf!("такое сочетание уже занято", "that shortcut is already assigned", "ese atajo ya está em uso").to_string();
        } else {
            self.st.set.custom_binds.push(Custom { key, cmd });
            self.st.keys.new_key.clear();
            self.st.keys.cmd.clear();
            self.settings_changed();
        }
        self.dirty(&crate::app::SKind::Modal);
    }

    /// Borra el atajo propio de índice `i` y su línea del bind.toml.
    pub fn custom_del(&mut self, i: usize) {
        if i >= self.st.set.custom_binds.len() {
            return;
        }
        let c = self.st.set.custom_binds.remove(i);
        remove_custom(&c);
        self.settings_changed();
    }
}

fn is_modifier_key(key: &str) -> bool {
    matches!(key, "Shift_L" | "Shift_R" | "Control_L" | "Control_R" | "Alt_L" | "Alt_R" | "Super_L" | "Super_R" | "Meta_L" | "Meta_R")
}

fn combo_name(key: &str, logo: bool, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    if is_modifier_key(key) {
        return None;
    }
    let mut parts = Vec::new();
    if logo {
        parts.push("SUPER");
    }
    if ctrl {
        parts.push("CTRL");
    }
    if alt {
        parts.push("ALT");
    }
    if shift {
        parts.push("SHIFT");
    }
    parts.push(key);
    let combo = parts.join("+");
    key_ok(&combo).then_some(combo)
}

fn shortcut_conflict(set: &crate::config::Settings, id: &str, key: &str) -> bool {
    if key.is_empty() {
        return false;
    }
    let candidate = mango_key(key);
    BINDS.iter().any(|bind| bind.id != id && !key_of(set, bind).is_empty() && mango_key(&key_of(set, bind)).eq_ignore_ascii_case(&candidate))
        || set.custom_binds.iter().any(|bind| mango_key(&bind.key).eq_ignore_ascii_case(&candidate))
}

#[cfg(test)]
mod tests {
    #[test]
    fn shortcuts_are_grouped_by_their_action() {
        let category = |id| super::category_of(super::BINDS.iter().find(|bind| bind.id == id).unwrap());
        assert_eq!(category("terminal"), "apps");
        assert_eq!(category("fullscreen"), "windows");
        assert_eq!(category("focus-left"), "focus");
        assert_eq!(category("swap-left"), "moving");
        assert_eq!(category("tag-move-left"), "moving");
        assert_eq!(category("tag-left"), "tags");
        assert_eq!(category("layout"), "layout");
        assert_eq!(category("shot"), "screenshots");
    }

    #[test]
    fn every_shortcut_has_a_known_category() {
        for bind in super::BINDS {
            let category = super::category_of(bind);
            assert!(super::CATEGORIES.iter().any(|(id, _, _)| *id == category));
        }
    }
    /// Ctrl+letra: QWERTY y ruso se determinan por posición; AZERTY y Dvorak, por la etiqueta de la tecla.
    #[test]
    fn latin_letters_in_any_layout() {
        use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
        let ev = |code: u32, sym: Keysym| KeyEvent { time: 0, raw_code: code, keysym: sym, utf8: None };
        // evdev 30 es la posición de «A» en QWERTY; 16, la de «Q»; 47, «V»; 52, «.».
        assert_eq!(super::latin_letter(&ev(30, Keysym::a)), Some('A'));
        assert_eq!(super::latin_letter(&ev(30, Keysym::Cyrillic_ef)), Some('A'));
        assert_eq!(super::latin_letter(&ev(47, Keysym::Cyrillic_em)), Some('V'));
        assert_eq!(super::latin_letter(&ev(16, Keysym::a)), Some('A'), "AZERTY: A where QWERTY has Q");
        assert_eq!(super::latin_letter(&ev(30, Keysym::q)), Some('Q'), "AZERTY: Q where QWERTY has A");
        assert_eq!(super::latin_letter(&ev(52, Keysym::v)), Some('V'), "Dvorak: V where QWERTY has the period");
        assert_eq!(super::latin_letter(&ev(30, Keysym::A)), Some('A'), "Caps Lock");
        assert_eq!(super::latin_letter(&ev(2, Keysym::_1)), None);
    }

    /// La distribución del sistema tiene prioridad sobre los idiomas, conservando Dvorak o AZERTY (#40).
    #[test]
    fn layouts_from_the_system() {
        let p = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        let xorg = "Section \"InputClass\"\n        Option \"XkbLayout\" \"us,ru\"\n        Option \"XkbVariant\" \"dvorak,\"\nEndSection\n";
        assert_eq!(super::pairs(&super::xorg_opt(xorg, "XkbLayout").unwrap(), &super::xorg_opt(xorg, "XkbVariant").unwrap()), p(&[("us", "dvorak"), ("ru", "")]));
        assert_eq!(super::shell_var("XKBMODEL=\"pc105\"\nXKBLAYOUT=\"de\"\nXKBVARIANT=\"nodeadkeys\"\n", "XKBLAYOUT").as_deref(), Some("de"));
        assert_eq!(super::pairs("de;rm -rf", ""), p(&[("derm-rf", "")]), "only xkb name characters are allowed");
        // Si el sistema solo tiene us, como ocurre con muchos instaladores, se añaden las distribuciones de los idiomas.
        assert_eq!(super::auto_pairs(p(&[("us", "")]), &["us", "ru"]), p(&[("us", ""), ("ru", "")]));
        assert_eq!(super::auto_pairs(vec![], &["ru"]), p(&[("us", ""), ("ru", "")]));
        assert_eq!(super::auto_pairs(vec![], &[]), p(&[("us", "")]));
        // Una distribución personalizada del sistema se conserva; los idiomas no la modifican.
        assert_eq!(super::auto_pairs(p(&[("us", "dvorak")]), &["us", "ru"]), p(&[("us", "dvorak")]));
        assert_eq!(super::auto_pairs(p(&[("fr", "")]), &["us"]), p(&[("fr", "")]));
        assert_eq!(super::auto_pairs(p(&[("ru", ""), ("de", "")]), &["ru"]), p(&[("de", ""), ("ru", "")]));
        assert_eq!(super::auto_pairs(p(&[("ru", "")]), &["ru"]), p(&[("us", ""), ("ru", "")]));
    }

    #[test]
    fn keys_cannot_inject() {
        assert!(super::key_ok("SUPER+SHIFT+Return") && super::key_ok("XF86AudioRaiseVolume"));
        assert!(!super::key_ok("Mod+T { spawn \"sh\"; }\nMod+Y") && !super::key_ok("") && !super::key_ok("Mod+"));
        let mut s = crate::config::Settings::default();
        s.binds.insert(super::BINDS[0].id.into(), "SUPER+X { spawn \"evil\"; }".into());
        s.custom_binds.push(super::Custom { key: "Mod+Q\"".into(), cmd: "evil\n[bind.default]\n\"SUPER+Q\" = \"x".into() });
        let k = super::toml(&s);
        assert!(!k.contains("evil"));
        assert!(k.contains("ALT+space"));
    }

    #[test]
    fn reference_binds_are_sane() {
        assert!(super::BINDS.iter().any(|b| b.id == "launcher" && !b.key.is_empty()));
        assert!(super::BINDS.iter().all(|b| b.key.is_empty() || super::key_ok(b.key)));
        let s = crate::config::Settings::default();
        let t = super::toml(&s);
        assert!(t.contains("[bind.default]"));
    }

    #[test]
    fn key_capture_builds_modifier_combinations() {
        assert_eq!(super::combo_name("Escape", true, false, false, false).as_deref(), Some("SUPER+Escape"));
        assert_eq!(super::combo_name("Return", false, true, true, false).as_deref(), Some("CTRL+ALT+Return"));
        assert_eq!(super::combo_name("Super_L", true, false, false, false), None);
    }

    #[test]
    fn bind_rewrite_only_changes_the_matching_mango_action() {
        let bind = super::BINDS.iter().find(|bind| bind.id == "lock").unwrap();
        let old = format!(
            "[bind.default]\n# keep this note\n\"SUPER+l\" = {}\n\"SUPER+SHIFT+space\" = \"spawn_shell,aspire-shell msg unrelated-action\"\n\n[bind.tui]\n\"q\" = \"killclient\"\n",
            super::toml_str(bind.act)
        );
        let changed = super::rewrite_bind(&old, bind, "SUPER+Escape").unwrap();
        assert!(changed.contains("\"SUPER+Escape\" = \"spawn_shell,~/.local/bin/aspire-shell open lock\""));
        assert!(changed.contains("# keep this note"));
        assert!(changed.contains("\"SUPER+SHIFT+space\" = \"spawn_shell,aspire-shell msg unrelated-action\""));
        assert!(changed.contains("[bind.tui]\n\"q\" = \"killclient\""));

        let disabled = super::rewrite_bind(&changed, bind, "").unwrap();
        assert!(disabled.contains("# ASPIRE-SHELL disabled: \"SUPER+Escape\" = \"spawn_shell,~/.local/bin/aspire-shell open lock\""));
        let restored = super::rewrite_bind(&disabled, bind, "SUPER+Escape").unwrap();
        assert!(restored.contains("\"SUPER+Escape\" = \"spawn_shell,~/.local/bin/aspire-shell open lock\""));
    }

    #[test]
    fn bind_rewrite_keeps_the_other_aliases_of_the_same_action() {
        let bind = super::BINDS.iter().find(|bind| bind.id == "bar").unwrap();
        let act = super::toml_str(bind.act);
        let old = format!("[bind.default]\n\"SUPER+b\" = {act}\n\"SUPER+ALT+SHIFT+b\" = {act}\n\"SUPER+q\" = {act}\n");
        let changed = super::rewrite_bind(&old, bind, "SUPER+m").unwrap();
        assert!(changed.contains("\"SUPER+m\" = "));
        // los alias quedan donde estaban: antes se reescribían todos y chocaban entre sí
        assert!(changed.contains(&format!("\"SUPER+ALT+SHIFT+b\" = {act}")));
        assert!(changed.contains(&format!("\"SUPER+q\" = {act}")));
    }

    #[test]
    fn custom_binds_are_appended_to_the_default_section() {
        let t = "[bind.default]\n\"SUPER+b\" = \"spawn_shell,x msg bar\"\n\n[bind.tui]\n\"q\" = \"killclient\"\n";
        let out = super::append_bind(t, "SUPER+k", "spawn_shell,aspire-shell open walls");
        assert_eq!(out, "[bind.default]\n\"SUPER+b\" = \"spawn_shell,x msg bar\"\n\"SUPER+k\" = \"spawn_shell,aspire-shell open walls\"\n\n[bind.tui]\n\"q\" = \"killclient\"\n");
        // sin la sección: se crea al final
        let out2 = super::append_bind("[general]\n", "SUPER+k", "spawn_shell,x");
        assert!(out2.ends_with("[bind.default]\n\"SUPER+k\" = \"spawn_shell,x\"\n"), "{out2}");
    }

    #[test]
    fn exact_duplicate_binds_are_removed_but_real_conflicts_stay() {
        let text = "[bind.default]\n\"SUPER+b\" = \"spawn_shell,x msg bar\"\n\"SUPER+b\" = \"spawn_shell,x msg bar\"\n\"SUPER+b\" = \"killclient\"\n\n[bind.tui]\n\"q\" = \"killclient\"\n\"q\" = \"killclient\"\n";
        let out = super::dedupe_binds(text);
        assert_eq!(out.matches("\"SUPER+b\" = \"spawn_shell,x msg bar\"").count(), 1);
        // misma tecla, orden distinta: se conserva para que el conflicto se vea
        assert!(out.contains("\"SUPER+b\" = \"killclient\""));
        // otras secciones no se tocan
        assert_eq!(out.matches("\"q\" = \"killclient\"").count(), 2);
    }

    #[test]
    fn browser_shortcut_is_added_and_frees_its_legacy_bar_key() {
        let set = crate::config::Settings::default();
        let bar = super::BINDS.iter().find(|bind| bind.id == "bar").unwrap().act;
        let old = format!("[bind.default]\n\"SUPER+b\" = {}\n", super::toml_str(bar));
        let migrated = super::ensure_browser_bind(&old, &set);
        assert!(migrated.contains("# ASPIRE-SHELL disabled: \"SUPER+b\" = "));
        assert!(migrated.contains("\"SUPER+B\" = \"spawn_shell,~/.local/bin/aspire-shell open browser\""));
    }

    #[test]
    fn legacy_browser_shortcut_is_migrated_to_the_shell_default() {
        let bind = super::BINDS.iter().find(|bind| bind.id == "browser").unwrap();
        let old = "[bind.default]\n\"SUPER+B\" = \"spawn,xdg-open about:blank\"\n";
        let migrated = super::migrate_legacy_browser_bind(old, bind.key);
        assert!(migrated.contains(&format!("\"{}\" = {}", bind.key, super::toml_str(bind.act))));
        assert!(!migrated.contains("xdg-open about:blank"));
    }

    #[test]
    fn key_conflicts_ignore_modifiers_case() {
        let mut set = crate::config::Settings::default();
        set.binds.insert("files".into(), "SUPER+e".into());
        assert!(super::shortcut_conflict(&set, "launcher", "Super+E"));
        assert!(!super::shortcut_conflict(&set, "files", "Super+E"));
    }
}
