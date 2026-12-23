// Перекраска чужих программ по палитре (recolor.rs): Qt и KDE, GTK, шрифты, kitty, foot, cava, starship,
// btop, Firefox и его родня, fastfetch, MangoHud, редакторы VS Code. Каждая — только если отмечена в themeApps; свои
// файлы человека не перезаписываем: чужое в конфиге остаётся, прежнее лежит рядом как *.bak-aspire.

use crate::recolor::*;
use crate::recolor_data::{FF_FONT, FF_MENUS, QSS, ZEN_GLASS};
use std::path::{Path, PathBuf};

const UI_FONT: &str = "Tiny5";

fn gtk_dirs() -> [&'static str; 2] {
    ["3.0", "4.0"]
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// значение ключа key= в строке, как ^key= с заменой всей строки
fn set_lines(t: &str, starts: impl Fn(&str) -> bool, new: &str) -> String {
    t.split('\n').map(|l| if starts(l) { new } else { l }).collect::<Vec<_>>().join("\n")
}

/// key=val в секции: есть ключ — заменить, нет — дописать в конец своей секции (не в конец файла:
/// там чужая секция, и программа его не увидит)
pub fn ini_set(path: &Path, key: &str, val: &str, section: &str) -> Res {
    let t = if path.exists() { std::fs::read_to_string(path)? } else { format!("{section}\n") };
    let prefix = format!("{key}=");
    let line = format!("{key}={val}");
    let text = if t.split('\n').any(|l| l.starts_with(&prefix)) {
        set_lines(&t, |l| l.starts_with(&prefix), &line)
    } else if lines_of(&t).contains(&section) {
        let mut lines: Vec<String> = lines_of(&t).into_iter().map(String::from).collect();
        let mut i = lines.iter().position(|l| l == section).map_or(0, |i| i + 1);
        while i < lines.len() && !lines[i].starts_with('[') {
            i += 1;
        }
        // перед пустыми строками, что отделяют следующую секцию
        while i > 0 && lines[i - 1].trim().is_empty() {
            i -= 1;
        }
        lines.insert(i, line);
        lines.join("\n") + "\n"
    } else {
        format!("{}\n\n{section}\n{line}\n", t.trim_end_matches('\n'))
    };
    write(path, &text)
}

/// key=val только внутри section (в kdeglobals «Theme=» бывает и в других секциях)
fn ini_section_set(path: &Path, section: &str, key: &str, val: &str) -> Res {
    let text = if path.exists() { std::fs::read_to_string(path)? } else { String::new() };
    let mut lines: Vec<String> = lines_of(&text).into_iter().map(String::from).collect();
    if !lines.iter().any(|l| l == section) {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(section.to_string());
    }
    let i = lines.iter().position(|l| l == section).map_or(0, |i| i + 1);
    let mut j = i;
    let line = format!("{key}={val}");
    while j < lines.len() && !lines[j].starts_with('[') {
        if lines[j].split('=').next().unwrap_or("").trim() == key {
            lines[j] = line;
            return write(path, &(lines.join("\n") + "\n"));
        }
        j += 1;
    }
    while j > i && lines[j - 1].trim().is_empty() {
        j -= 1;
    }
    lines.insert(j, line);
    write(path, &(lines.join("\n") + "\n"))
}

// ── Qt: qt6ct ───────────────────────────────────────────────────────────────
pub fn qt6ct(cx: &Cx, p: &P) -> Res {
    if !cx.on("qt") {
        return Ok(());
    }
    let hi = p.hi();
    // порядок ролей QPalette: WindowText, Button, Light, Midlight, Dark, Mid, Text, BrightText,
    // ButtonText, Base, Window, Shadow, Highlight, HighlightedText, Link, LinkVisited,
    // AlternateBase, NoRole, ToolTipBase, ToolTipText, PlaceholderText
    let alt = mix(p.g("bg"), p.g("panel"), 0.6);
    let act: Vec<&str> = vec![p.g("text"), p.g("surface"), p.g("border"), p.g("surfaceHi"), p.g("codeBg"), p.g("panel"), p.g("text"), &hi, p.g("text"), p.g("bg"), p.g("panel"), "#000000", p.g("selection"), &hi, p.g("bright"), p.g("accent"), &alt, "#000000", p.g("panel"), p.g("text"), p.g("textFaint")];
    let mut dis = act.clone();
    for i in [0, 6, 8, 13, 19] {
        dis[i] = p.g("textFaint");
    }
    dis[12] = p.g("surfaceHi");
    let mut ina = act.clone();
    ina[12] = p.g("dim");
    let j = |xs: &[&str]| xs.iter().map(|h| format!("#ff{}", h.trim_start_matches('#'))).collect::<Vec<_>>().join(", ");
    write(&cx.cfg.join("qt6ct/colors/aspire.conf"), &format!("[ColorScheme]\nactive_colors={}\ndisabled_colors={}\ninactive_colors={}\n", j(&act), j(&dis), j(&ina)))?;
    let d = cx.cfg.join("qt6ct/qss/aspire");
    crate::recolor_art::qt_pixels(p, &d)?;
    // диалоги файлов Qt — через портал, то есть aspire-files (как у GTK и браузеров)
    ini_set(&cx.cfg.join("qt6ct/qt6ct.conf"), "standard_dialogs", "xdgdesktopportal", "[Appearance]")?;
    let u = |n: &str| format!("url({}.png)", d.join(n).display());
    let sl = |n: &str| format!("border-image: {} 4 4 4 4 stretch stretch; border-width: 4px;", u(n));
    let arg = |e: &str| e.split('\'').nth(1).unwrap_or("").to_string();
    let css = pyf(QSS, p, &|e| if e.starts_with("sl(") { sl(&arg(e)) } else { u(&arg(e)) });
    write(&cx.cfg.join("qt6ct/qss/aspire.qss"), &css)?;
    let qt = cx.cfg.join("qt6ct/qt6ct.conf");
    if let Ok(t) = read_lossy(&qt) {
        if t.contains("qt6ct/colors/yami.conf") || t.contains("qt6ct/qss/yami.qss") {
            let rev = t.replace("qt6ct/colors/yami.conf", "qt6ct/colors/aspire.conf").replace("qt6ct/qss/yami.qss", "qt6ct/qss/aspire.qss");
            write_keep_link(&qt, &rev)?;
        }
    }
    let _ = std::fs::remove_file(cx.cfg.join("qt6ct/colors/yami.conf"));
    let _ = std::fs::remove_file(cx.cfg.join("qt6ct/qss/yami.qss"));
    let _ = std::fs::remove_dir_all(cx.cfg.join("qt6ct/qss/yami"));
    Ok(())
}

// ── KDE: схема цветов и kdeglobals ──────────────────────────────────────────
type Sections = Vec<(String, Vec<(String, String)>)>;

fn ini_parse(text: &str) -> Sections {
    let mut res: Sections = vec![];
    let mut cur: Option<usize> = None;
    for line in lines_of(text) {
        let t = line.trim_end();
        if t.starts_with('[') && t.ends_with(']') {
            let at = res.iter().position(|(s, _)| s == t).unwrap_or_else(|| {
                res.push((t.to_string(), vec![]));
                res.len() - 1
            });
            cur = Some(at);
        } else if let (Some(at), Some((k, v))) = (cur, line.split_once('=')) {
            if !line.trim_start().starts_with('#') {
                kv_set(&mut res[at].1, k, v);
            }
        }
    }
    res
}

fn kv_set(kv: &mut Vec<(String, String)>, k: &str, v: &str) {
    match kv.iter_mut().find(|(x, _)| x == k) {
        Some(e) => e.1 = v.to_string(),
        None => kv.push((k.to_string(), v.to_string())),
    }
}

fn section<'a>(cfg: &'a mut Sections, name: &str) -> &'a mut Vec<(String, String)> {
    let at = cfg.iter().position(|(s, _)| s == name).unwrap_or_else(|| {
        cfg.push((name.to_string(), vec![]));
        cfg.len() - 1
    });
    &mut cfg[at].1
}

pub fn kde(cx: &Cx, p: &P) -> Res {
    if !cx.on("qt") {
        return Ok(());
    }
    let c = |h: &str| {
        let (r, g, b) = rgb(h);
        format!("{r},{g},{b}")
    };
    let groups = [("Window", p.g("panel").to_string(), p.g("surface").to_string()), ("View", p.g("bg").to_string(), mix(p.g("bg"), p.g("panel"), 0.6)), ("Button", p.g("surface").to_string(), p.g("surfaceHi").to_string()), ("Selection", p.g("selection").to_string(), p.g("dim").to_string()), ("Tooltip", p.g("panel").to_string(), p.g("surface").to_string()), ("Complementary", p.g("codeBg").to_string(), p.g("panel").to_string()), ("Header", p.g("panel").to_string(), p.g("surface").to_string())];
    let mut out: Vec<String> = ["[General]", "ColorScheme=Aspire", "Name=ASPIRE", "shadeSortColumn=true", "", "[KDE]", "contrast=4", ""].iter().map(|s| s.to_string()).collect();
    for (g, bg, alt) in &groups {
        let fg = if *g == "Selection" { p.hi() } else { p.g("text").to_string() };
        out.extend([format!("[Colors:{g}]"), format!("BackgroundNormal={}", c(bg)), format!("BackgroundAlternate={}", c(alt)), format!("ForegroundNormal={}", c(&fg)), format!("ForegroundInactive={}", c(p.g("textDim"))), format!("ForegroundActive={}", c(p.g("bright"))), format!("ForegroundLink={}", c(p.g("bright"))), format!("ForegroundVisited={}", c(p.g("accent"))), format!("ForegroundNegative={}", c("#ff4a3d")), format!("ForegroundNeutral={}", c(p.g("warn"))), format!("ForegroundPositive={}", c(p.g("ok"))), format!("DecorationFocus={}", c(p.g("accent"))), format!("DecorationHover={}", c(p.g("bright"))), String::new()]);
    }
    out.extend(["[Colors:Header][Inactive]".to_string(), format!("BackgroundNormal={}", c(p.g("bg"))), format!("BackgroundAlternate={}", c(p.g("panel"))), format!("ForegroundNormal={}", c(p.g("textDim"))), String::new(), "[WM]".to_string(), format!("activeBackground={}", c(p.g("panel"))), format!("activeForeground={}", c(p.g("text"))), format!("activeBlend={}", c(p.g("accent"))), format!("inactiveBackground={}", c(p.g("bg"))), format!("inactiveForeground={}", c(p.g("textFaint"))), format!("inactiveBlend={}", c(p.g("border"))), String::new()]);
    let scheme = out.join("\n");
    write(&cx.data.join("color-schemes/Aspire.colors"), &scheme)?;
    let _ = std::fs::remove_file(cx.data.join("color-schemes/Yami.colors"));
    let target = cx.cfg.join("kdeglobals");
    let mut cfg = if target.exists() { ini_parse(&std::fs::read_to_string(&target)?) } else { vec![] };
    for (sec, kv) in ini_parse(&scheme) {
        if sec.starts_with("[Colors:") || sec == "[WM]" {
            *section(&mut cfg, &sec) = kv;
        } else if sec == "[General]" {
            kv_set(section(&mut cfg, &sec), "ColorScheme", "Aspire");
        }
    }
    // программы KDE сами включают Breeze, если он стоит; Fusion — чтобы работал наш QSS
    kv_set(section(&mut cfg, "[KDE]"), "widgetStyle", "Fusion");
    let text = cfg.iter().map(|(s, kv)| format!("{s}\n{}", kv.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n"))).collect::<Vec<_>>().join("\n\n") + "\n";
    write(&target, &text)
}

// ── GTK 3/4 ─────────────────────────────────────────────────────────────────
/// наш стиль GTK — в своём файле aspire.css; в gtk.css только строка @import (твой gtk.css остаётся
/// твоим). gtk.css, целиком написанный aspire до 3.0, заменяется одной этой строкой
const GTK_IMPORT: &str = "@import url(\"aspire.css\");";

fn gtk_attach(dir: &Path, css: &str) -> Res {
    write(&dir.join("aspire.css"), css)?;
    let f = dir.join("gtk.css");
    let cur = std::fs::read_to_string(&f).unwrap_or_default();
    let text = gtk_import_text(&cur);
    if cur == text {
        return Ok(());
    }
    if std::fs::symlink_metadata(&f).is_ok_and(|m| m.file_type().is_symlink()) {
        std::fs::write(&f, text)?;
    } else {
        write(&f, &text)?;
    }
    Ok(())
}

fn gtk_import_text(cur: &str) -> String {
    if cur.trim().is_empty() || cur.starts_with("/* ASPIRE") || cur.starts_with("/* YAMI") {
        return format!("/* aspire: its colours live in aspire.css; write your own rules below. */\n{GTK_IMPORT}\n");
    }
    let mut legacy_palette = false;
    let mut lines = Vec::new();
    for line in lines_of(cur) {
        let trimmed = line.trim();
        if trimmed == GTK_IMPORT {
            continue;
        }
        if trimmed.starts_with("/* Generado por aspire-core (theme-engine)") || trimmed.starts_with("/* Generated by aspire-core (theme-engine)") {
            legacy_palette = true;
            continue;
        }
        if legacy_palette
            && (trimmed.is_empty()
                || trimmed.starts_with("@define-color ")
                || trimmed.starts_with("/* Nombres clásicos")
                || trimmed == "/* Nombres libadwaita */")
        {
            continue;
        }
        legacy_palette = false;
        lines.push(line.to_string());
    }
    while lines.last().is_some_and(|line: &String| line.trim().is_empty()) {
        lines.pop();
    }
    if lines.is_empty() { format!("{GTK_IMPORT}\n") } else { format!("{GTK_IMPORT}\n{}\n", lines.join("\n")) }
}

/// GTK выключили (или только GTK 4): наша строка и aspire.css уходят, твои правила остаются
fn gtk_detach(dir: &Path) -> Res {
    let _ = std::fs::remove_file(dir.join("aspire.css"));
    let f = dir.join("gtk.css");
    let Ok(cur) = std::fs::read_to_string(&f) else { return Ok(()) };
    if cur.starts_with("/* ASPIRE") || cur.starts_with("/* YAMI") {
        let _ = std::fs::remove_file(&f);
        return Ok(());
    }
    let keep: Vec<&str> = cur.lines().filter(|l| l.trim() != GTK_IMPORT && !l.starts_with("/* aspire: its colours live in aspire.css")).collect();
    if keep.len() == cur.lines().count() {
        return Ok(());
    }
    if keep.iter().all(|l| l.trim().is_empty()) {
        let _ = std::fs::remove_file(&f);
    } else {
        std::fs::write(&f, keep.join("\n") + "\n")?;
    }
    Ok(())
}

fn gtk_css(p: &P) -> String {
    let side = mix(p.g("bg"), p.g("panel"), 0.5);
    let d: Vec<(&str, &str)> = vec![
        ("accent_color", p.g("accent")),
        ("accent_bg_color", p.g("accent")),
        ("accent_fg_color", p.g("onAccent")),
        ("theme_bg_color", p.g("panel")),
        ("theme_fg_color", p.g("text")),
        ("theme_base_color", p.g("bg")),
        ("theme_text_color", p.g("text")),
        ("theme_selected_bg_color", p.g("accent")),
        ("theme_selected_fg_color", p.g("onAccent")),
        ("theme_unfocused_bg_color", p.g("panel")),
        ("theme_unfocused_fg_color", p.g("textDim")),
        ("insensitive_bg_color", p.g("surface")),
        ("insensitive_fg_color", p.g("textFaint")),
        ("destructive_color", "#ff4a3d"),
        ("destructive_bg_color", "#8a1a14"),
        ("destructive_fg_color", "#ffffff"),
        ("success_color", p.g("ok")),
        ("warning_color", p.g("warn")),
        ("error_color", "#ff4a3d"),
        ("window_bg_color", p.g("panel")),
        ("window_fg_color", p.g("text")),
        ("view_bg_color", p.g("bg")),
        ("view_fg_color", p.g("text")),
        ("headerbar_bg_color", p.g("panel")),
        ("headerbar_fg_color", p.g("text")),
        ("headerbar_border_color", p.g("border")),
        ("headerbar_backdrop_color", p.g("bg")),
        ("sidebar_bg_color", &side),
        ("sidebar_fg_color", p.g("text")),
        ("sidebar_backdrop_color", p.g("bg")),
        ("card_bg_color", p.g("surface")),
        ("card_fg_color", p.g("text")),
        ("dialog_bg_color", p.g("panel")),
        ("dialog_fg_color", p.g("text")),
        ("popover_bg_color", p.g("panel")),
        ("popover_fg_color", p.g("text")),
        ("thumbnail_bg_color", p.g("surface")),
        ("thumbnail_fg_color", p.g("text")),
        ("borders", p.g("border")),
    ];
    let mut css = format!("/* ASPIRE: пишет {WHO} по палитре шелла. */\n"); // i18n-ok
    for (k, v) in &d {
        css += &format!("@define-color {k} {v};\n");
    }
    // жёсткие тени: в светлой теме — слабее, иначе панели обведены сажей
    let light = p.light();
    let sh = if light { "0.22" } else { "0.6" };
    css += &format!("@define-color headerbar_shade_color rgba(0, 0, 0, {sh});\n@define-color card_shade_color rgba(0, 0, 0, {sh});\n@define-color shade_color rgba(0, 0, 0, {sh});\n@define-color scrollbar_outline_color {};\n\n* {{ border-radius: 0; }}\n", if light { "#ffffff" } else { "#000000" });
    css += &format!("selection, *:selected {{ background-color: {}; color: {}; }}\n", p.g("selection"), p.hi());
    css += &format!("popover > contents, menu, .menu, tooltip {{ border: 1px solid {}; }}\n", p.g("border"));
    // пиксельный вид: без плавных переходов, кнопки с фаской и жёсткой тенью, как в шелле
    css += "* { transition: none; -gtk-icon-shadow: none; }\n";
    let k: f64 = if light { 0.4 } else { 1.0 };
    let edge = mix(p.g("border"), p.g("accent"), 0.5);
    css += &format!("button {{ border: 1px solid {}; box-shadow: inset 1px 1px 0 alpha(white, {}), 2px 2px 0 alpha(black, {:.2}); }}\n", p.g("border"), if light { "0.5" } else { "0.06" }, 0.55 * k);
    css += &format!("button:hover {{ border-color: {}; }}\n", p.g("accent"));
    css += &format!("button:active, button:checked {{ box-shadow: inset 2px 2px 0 alpha(black, {:.2}); }}\n", 0.45 * k);
    css += &format!("button.suggested-action {{ background: {}; color: {}; }}\n", p.g("accent"), p.g("onAccent"));
    css += &format!("entry, spinbutton, dropdown > button, combobox > box > button {{ background: {}; border: 1px solid {}; }}\n", p.g("codeBg"), p.g("border"));
    css += &format!("entry:focus-within {{ border-color: {}; outline: none; }}\n", p.g("accent"));
    css += &format!("window.csd, window.dialog, messagedialog, dialog-host > dialog {{ border: 1px solid {edge}; box-shadow: 4px 4px 0 alpha(black, {:.2}); }}\n", 0.6 * k);
    css
}

pub fn gtk(cx: &Cx, p: &P) -> Res {
    if !cx.on("gtk") {
        for v in gtk_dirs() {
            gtk_detach(&cx.cfg.join(format!("gtk-{v}")))?;
        }
        return Ok(());
    }
    let css = gtk_css(p);
    let light = p.light();
    // GTK 4 (libadwaita: Nautilus, приложения GNOME) можно оставить в их собственном виде (#31)
    let gtk4 = cx.st.get("themeGtk4").and_then(|v| v.as_bool()).unwrap_or(true);
    for v in gtk_dirs() {
        let dir = cx.cfg.join(format!("gtk-{v}"));
        if v == "4.0" && !gtk4 {
            gtk_detach(&dir)?;
        } else {
            gtk_attach(&dir, &css)?;
        }
    }
    gtk_mode(cx, light)?;
    // акцент libadwaita/GNOME — ближайший из их набора по оттенку
    let (r, g, b) = unit(p.g("accent"));
    let (h, _, sat) = rgb_to_hls(r, g, b);
    let name = if sat < 0.18 {
        "slate"
    } else {
        let hues = [(0.0, "red"), (30.0, "orange"), (52.0, "yellow"), (120.0, "green"), (175.0, "teal"), (215.0, "blue"), (275.0, "purple"), (330.0, "pink"), (360.0, "red")];
        let mut best = hues[0];
        for x in hues {
            if (x.0 - h * 360.0_f64).abs() < (best.0 - h * 360.0_f64).abs() {
                best = x;
            }
        }
        best.1
    };
    if which("gsettings") {
        gs_set("accent-color", name);
    }
    Ok(())
}

/// светлая или тёмная основа GTK: тема adw-gtk3(-dark) и prefer-dark в settings.ini, color-scheme в
/// gsettings (его читают GTK4/libadwaita и портал). Остальные ключи не трогаем
fn gtk_mode(cx: &Cx, light: bool) -> Res {
    if !cx.on("gtk") {
        return Ok(());
    }
    let theme = if light { "adw-gtk3" } else { "adw-gtk3-dark" };
    for v in gtk_dirs() {
        let ini = cx.cfg.join(format!("gtk-{v}/settings.ini"));
        if !ini.exists() {
            continue;
        }
        let text = std::fs::read_to_string(&ini)?;
        let lines = lines_of(&text);
        let mut want: Vec<(&str, String)> = vec![("gtk-theme-name", theme.to_string()), ("gtk-application-prefer-dark-theme", if light { "false" } else { "true" }.to_string())];
        let icons = lines.iter().find_map(|l| l.strip_prefix("gtk-icon-theme-name=")).map_or("", |s| s.trim());
        if let Some(other) = icon_pair(cx, icons, light) {
            want.push(("gtk-icon-theme-name", other));
        }
        let mut out: Vec<String> = vec![];
        for ln in &lines {
            let k = ln.split('=').next().unwrap_or("").trim();
            match want.iter().position(|(x, _)| *x == k) {
                Some(i) => {
                    let (x, v2) = want.remove(i);
                    out.push(format!("{x}={v2}"));
                }
                None => out.push(ln.to_string()),
            }
        }
        out.extend(want.iter().map(|(k, v2)| format!("{k}={v2}")));
        write(&ini, &(out.join("\n") + "\n"))?;
    }
    if which("gsettings") {
        gs_set("gtk-theme", theme);
        gs_set("color-scheme", if light { "prefer-light" } else { "prefer-dark" });
        let cur = output_of(&["gsettings", "get", "org.gnome.desktop.interface", "icon-theme"]).unwrap_or_default();
        if let Some(other) = icon_pair(cx, cur.trim().trim_matches('\''), light) {
            gs_set("icon-theme", &other);
        }
    }
    Ok(())
}

/// тёмный или светлый вариант набора значков под тему (Foo-Dark ↔ Foo / Foo-Light), если он
/// установлен. Только для набора «как в системе»: выбранный в шелле руками ставится как есть
fn icon_pair(cx: &Cx, name: &str, light: bool) -> Option<String> {
    if !cx.s("iconTheme").is_empty() {
        return None;
    }
    let base = ["-Dark", "-dark", "-Light", "-light"].iter().find_map(|s| name.strip_suffix(s)).unwrap_or(name);
    let want = if light { vec![format!("{base}-Light"), format!("{base}-light"), base.to_string()] } else { vec![format!("{base}-Dark"), format!("{base}-dark")] };
    want.into_iter().find(|w| w != name && cx.icon_dir(w, false).is_some())
}

// ── fuentes ──────────────────────────────────────────────────────────────────
/// есть ли внутри файл с таким началом имени
fn has_file(d: &Path, prefix: &str) -> bool {
    let Ok(rd) = std::fs::read_dir(d) else { return false };
    rd.flatten().any(|e| e.file_name().to_string_lossy().starts_with(prefix) || (e.file_type().is_ok_and(|t| t.is_dir()) && has_file(&e.path(), prefix)))
}

/// Monocraft, если он есть (кэш fontconfig сразу после установки бывает ещё старым — смотрим и сами
/// файлы), иначе Terminess из комплекта
fn mono_font(cx: &Cx) -> String {
    let listed = std::process::Command::new("fc-list").args(["-q", "Monocraft"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
    let dirs = [cx.data.join("fonts"), cx.home.join(".fonts"), PathBuf::from("/usr/share/fonts"), PathBuf::from("/usr/local/share/fonts")];
    if listed || dirs.iter().any(|d| has_file(d, "Monocraft")) { "Monocraft".into() } else { "Terminess Nerd Font Mono".into() }
}

/// (семейство, pt): fontUi из настроек — "" Tiny5 по сетке, "sans" системный, иначе своё
fn ui_font(cx: &Cx) -> (String, i64) {
    let fam = cx.s("fontUi").trim().to_string();
    if fam.is_empty() {
        return (UI_FONT.to_string(), cx.font_px() * 3 / 4);
    }
    let pt = match cx.n("fontPt") {
        0 => 11,
        v => v,
    };
    (if fam == "sans" { "Sans".to_string() } else { fam }, pt)
}

fn terminal_font(cx: &Cx, pt: i64) -> (String, i64) {
    let own = cx.s("fontMono").trim();
    let mono = if own.is_empty() { mono_font(cx) } else { own.to_owned() };
    let size = if mono == "Monocraft" || mono == "Terminess Nerd Font Mono" { cx.font_px() * 3 / 4 } else { pt.max(11) };
    (mono, size)
}

/// GTK 3/4, gsettings и qt6ct берут шрифты из настроек шелла; терминалы сохраняют свою типографику.
/// Пиксельные шрифты — ровно по своей сетке (96 dpi: 16 px = 12 pt), иначе они мылятся
pub fn fonts(cx: &Cx, _p: &P) -> Res {
    let (fam, pt) = ui_font(cx);
    let (mono, mono_pt) = terminal_font(cx, pt);
    if cx.on("kitty") {
        kitty_font_detach(cx)?;
    }
    if cx.on("gtk") {
        for v in gtk_dirs() {
            ini_set(&cx.cfg.join(format!("gtk-{v}/settings.ini")), "gtk-font-name", &format!("{fam} {pt}"), "[Settings]")?;
        }
    }
    let qt = cx.cfg.join("qt6ct/qt6ct.conf");
    if cx.on("qt") && qt.exists() {
        let q = |f: &str, size: i64| format!("\"{f},{size},-1,5,400,0,0,0,0,0,0,0,0,0,0,1\"");
        let t = std::fs::read_to_string(&qt)?;
        let t = set_lines(&t, |l| l.starts_with("general="), &format!("general={}", q(&fam, pt)));
        let t = set_lines(&t, |l| l.starts_with("fixed="), &format!("fixed={}", q(&mono, mono_pt)));
        write(&qt, &t)?;
    }
    if cx.on("gtk") && which("gsettings") {
        gs_set("font-name", &format!("{fam} {pt}"));
        gs_set("document-font-name", &format!("{fam} {pt}"));
        gs_set("monospace-font-name", &format!("{mono} {mono_pt}"));
    }
    Ok(())
}

// ── terminales ───────────────────────────────────────────────────────────────
/// Paleta ANSI de las terminales (y de las apps de terminal: yazi, btop, cava…) a partir de la paleta
/// Aspire: los seis tonos semánticos con la saturación y el brillo del acento, para que no salgan seis azules.
pub fn ansi(p: &P) -> Vec<(String, String)> {
    let light = p.light();
    let to_light = if light { "#000000" } else { "#ffffff" };
    let brighter = |c: &str| mix(c, to_light, 0.22);
    let tone = |h: f64| crate::recolor_math::hue_of(p.g("accent"), h);
    // el color semántico de la paleta si lo tiene (respeta el tema); si no, el tono fijo
    let pick = |k: &str, h: f64| match p.g(k) {
        "" | "#000000" => tone(h),
        v => v.to_string(),
    };
    // Los slots azul y magenta toman tonos del acento; así las TUI y los colores de LazyVim siguen el tema.
    let normal = [pick("red", 0.0), pick("ok", 120.0), pick("warn", 45.0), p.g("accent").to_string(), p.g("bright").to_string(), pick("cyan", 185.0)]
        .map(|c| crate::recolor_math::at_least_v(&mix(&c, p.g("accent"), 0.18), if light { 0.55 } else { 0.72 }));
    let mut rows: Vec<(String, String)> = vec![
        ("foreground".into(), p.g("text").into()),
        ("background".into(), p.g("bg").into()),
        ("cursor".into(), p.g("accent").into()),
        ("selection_foreground".into(), p.g("text").into()),
        ("selection_background".into(), p.g("selection").into()),
        // htop en su esquema ANSI usa la paleta de la terminal; el fondo/texto y los tonos teñidos siguen Aspire.
        ("color0".into(), p.g("bg").into()),
        ("color7".into(), p.g("text").into()),
        ("color8".into(), p.g("textFaint").into()),
        ("color15".into(), p.g("text").into()),
    ];
    for (i, c) in normal.iter().enumerate() {
        rows.push((format!("color{}", i + 1), c.clone()));
        rows.push((format!("color{}", i + 9), brighter(c)));
    }
    rows
}

fn a_get<'a>(a: &'a [(String, String)], k: &str) -> &'a str {
    a.iter().find(|(x, _)| x == k).map_or("#000000", |(_, v)| v.as_str())
}

const KITTY_MARK: &str = "# ASPIRE: settings → color → apps → kitty off takes this line out";
const KITTY_INCLUDE: &str = "include aspire.conf";
const KITTY_COLORS_MARK: &str = "# ASPIRE: managed terminal palette";
const KITTY_COLORS_INCLUDE: &str = "include aspire-colors.conf";
const KITTY_HEADER: &str = "# ASPIRE // kitty";
const LEGACY_KITTY_MARK: &str = "# YAMI: settings → color → apps → kitty off takes this line out";
const LEGACY_KITTY_INCLUDE: &str = "include yami.conf";
const MAX_APP_CONFIG: u64 = 1024 * 1024;

fn kitty_font_marker() -> String {
    format!("# ASPIRE: written by {WHO} (settings → fonts)")
}

fn kitty_font_detach(cx: &Cx) -> Res {
    let profile = cx.cfg.join("kitty/aspire.conf");
    if kitty_managed(&profile, KITTY_HEADER) {
        let text = std::fs::read_to_string(&profile)?;
        let cleaned = text.lines().filter(|line| line.trim() != "include aspire-font.conf").collect::<Vec<_>>().join("\n") + "\n";
        if cleaned != text {
            crate::config::write_atomic(&profile, &cleaned)?;
        }
    }
    let font = cx.cfg.join("kitty/aspire-font.conf");
    if kitty_managed(&font, &kitty_font_marker()) {
        std::fs::remove_file(font)?;
    }
    Ok(())
}

fn kitty_color_marker() -> String {
    format!("# ASPIRE: palette generated by {WHO}")
}

fn kitty_managed(path: &Path, marker: &str) -> bool {
    let legacy = marker.replace(WHO, "tools/theme.py");
    aspire_px::paths::read_capped_nofollow(path, MAX_APP_CONFIG).is_some_and(|b| {
        let line = b.split(|&c| c == b'\n').next().unwrap_or_default();
        let first = line.strip_suffix(b"\r").unwrap_or(line);
        let old_palette = marker == format!("# ASPIRE: palette generated by {WHO}")
            && matches!(first, b"# ASPIRE: palette generated by yami recolor" | b"# YAMI: palette generated by yami recolor");
        first == marker.as_bytes() || first == legacy.as_bytes() || old_palette
    })
}

fn kitty_write(path: &Path, marker: &str, body: &str) -> Res {
    if !missing(path) && !kitty_managed(path, marker) {
        return Err(std::io::Error::other(format!("{} belongs to the user", path.display())));
    }
    crate::config::write_atomic(path, body)
}

fn kitty_pixel(cx: &Cx) -> bool {
    cx.st.get("kittyPixel").and_then(serde_json::Value::as_bool).unwrap_or(true)
}

fn kitty_profile(pixel: bool) -> &'static str {
    if pixel {
        include_str!("../../config/kitty/aspire.conf")
    } else {
        "# ASPIRE // kitty\ninclude aspire-colors.conf\n"
    }
}

fn has_managed_kitty_include(text: &str, marker: &str, include: &str) -> bool {
    text.lines().collect::<Vec<_>>().windows(2).any(|lines| lines[0].trim() == marker && lines[1].trim() == include)
}

fn strip_managed_kitty_include(text: &str, marker: &str, include: &str) -> String {
    let mut lines = text.split_inclusive('\n').peekable();
    let mut cleaned = String::new();
    while let Some(line) = lines.next() {
        if line.trim() == marker && lines.peek().is_some_and(|next| next.trim() == include) {
            lines.next();
        } else {
            cleaned.push_str(line);
        }
    }
    cleaned
}

fn rewrite_kitty_includes(original: &str, attach: bool, owned_profile: bool) -> String {
    let mut text = strip_managed_kitty_include(original, LEGACY_KITTY_MARK, LEGACY_KITTY_INCLUDE);
    if attach {
        if !text.lines().any(|line| line.trim() == KITTY_INCLUDE) {
            let sep = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
            text = format!("{text}{sep}{KITTY_MARK}\n{KITTY_INCLUDE}\n");
        }
        return text;
    }
    text = strip_managed_kitty_include(&text, KITTY_MARK, KITTY_INCLUDE);
    if owned_profile {
        text = text.split_inclusive('\n').filter(|line| line.trim() != KITTY_INCLUDE).collect();
    }
    text
}

fn rewrite_kitty_colors_include(original: &str, attach: bool) -> String {
    let mut text = strip_managed_kitty_include(original, KITTY_COLORS_MARK, KITTY_COLORS_INCLUDE);
    if attach && !text.lines().any(|line| line.trim() == KITTY_COLORS_INCLUDE) {
        let sep = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
        text = format!("{text}{sep}{KITTY_COLORS_MARK}\n{KITTY_COLORS_INCLUDE}\n");
    }
    text
}

fn kitty_config(cx: &Cx) -> Option<String> {
    let conf = cx.cfg.join("kitty/kitty.conf");
    let meta = std::fs::symlink_metadata(&conf).ok()?;
    let path = if meta.file_type().is_symlink() {
        conf.canonicalize().ok()?
    } else {
        conf
    };
    let bytes = aspire_px::paths::read_capped_nofollow(&path, MAX_APP_CONFIG)?;
    String::from_utf8(bytes).ok()
}

fn kitty_has_legacy_include(cx: &Cx) -> bool {
    kitty_config(cx).is_some_and(|text| has_managed_kitty_include(&text, LEGACY_KITTY_MARK, LEGACY_KITTY_INCLUDE))
}

fn kitty_has_include(cx: &Cx, include: &str) -> bool {
    kitty_config(cx).is_some_and(|text| text.lines().any(|line| line.trim() == include))
}

fn kitty_profile_loads_palette(config: &str, profile: &str) -> bool {
    config.lines().any(|line| line.trim() == KITTY_INCLUDE)
        && profile.lines().any(|line| line.trim() == KITTY_COLORS_INCLUDE)
}

fn kitty_profile_palette_loaded(cx: &Cx) -> bool {
    let config = kitty_config(cx).unwrap_or_default();
    let path = cx.cfg.join("kitty/aspire.conf");
    let profile = aspire_px::paths::read_capped_nofollow(&path, MAX_APP_CONFIG)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default();
    kitty_profile_loads_palette(&config, &profile)
}

fn kitty_should_attach(requested: bool, profile_owned: bool, profile_missing: bool, include_present: bool) -> bool {
    requested || profile_missing || (profile_owned && !include_present)
}

/// Обновляет kitty.conf, правя обычный файл за ссылкой stow атомарно.
fn kitty_config_update(cx: &Cx, rewrite: impl FnOnce(&str) -> String) -> std::io::Result<bool> {
    let conf = cx.cfg.join("kitty/kitty.conf");
    let (path, original) = match std::fs::symlink_metadata(&conf) {
        Ok(m) => {
            let path = if m.is_symlink() { conf.canonicalize()? } else { conf };
            let bytes = aspire_px::paths::read_capped_nofollow(&path, MAX_APP_CONFIG).ok_or_else(|| std::io::Error::other("cannot read kitty.conf"))?;
            let text = String::from_utf8(bytes).map_err(std::io::Error::other)?;
            (path, text)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (conf, String::new()),
        Err(e) => return Err(e),
    };
    let text = rewrite(&original);
    if original == text {
        return Ok(false);
    }
    crate::config::write_atomic(&path, &text)?;
    Ok(true)
}

fn kitty_include(cx: &Cx, attach: bool, owned_profile: bool) -> std::io::Result<bool> {
    kitty_config_update(cx, |original| rewrite_kitty_includes(original, attach, owned_profile))
}

fn kitty_colors_include(cx: &Cx, attach: bool) -> std::io::Result<bool> {
    kitty_config_update(cx, |original| rewrite_kitty_colors_include(original, attach))
}

fn kitty_detach(cx: &Cx) -> Res {
    let profile = kitty_include(cx, false, kitty_managed(&cx.cfg.join("kitty/aspire.conf"), KITTY_HEADER))?;
    let colors = kitty_colors_include(cx, false)?;
    if profile || colors {
        signal("USR1", "kitty");
    }
    Ok(())
}

pub fn kitty(cx: &Cx, p: &P) -> Res {
    kitty_theme(cx, p, false)
}

pub fn kitty_theme(cx: &Cx, p: &P, attach: bool) -> Res {
    kitty_font_detach(cx)?;
    if !cx.on("kitty") {
        return kitty_detach(cx);
    }
    let profile = cx.cfg.join("kitty/aspire.conf");
    let owned = kitty_managed(&profile, KITTY_HEADER);
    let migrate = kitty_has_legacy_include(cx);
    let attach = kitty_should_attach(attach, owned, missing(&profile), kitty_has_include(cx, KITTY_INCLUDE));
    if (attach || migrate) && !owned && !missing(&profile) {
        return Err(std::io::Error::other("kitty/aspire.conf belongs to the user"));
    }
    let pixel = kitty_pixel(cx);
    let a = ansi(p);
    let acc = p.g("accent");
    let mut cols: Vec<(String, String)> = [("foreground", a_get(&a, "foreground")), ("background", a_get(&a, "background")), ("selection_foreground", a_get(&a, "selection_foreground")), ("selection_background", a_get(&a, "selection_background")), ("cursor", a_get(&a, "cursor")), ("cursor_text_color", p.g("bg")), ("url_color", p.g("bright")), ("active_border_color", acc), ("inactive_border_color", p.g("border")), ("bell_border_color", p.g("bright")), ("visual_bell_color", p.g("border")), ("active_tab_foreground", p.g("text")), ("active_tab_background", acc), ("inactive_tab_foreground", p.g("textDim")), ("inactive_tab_background", p.g("panel")), ("tab_bar_background", p.g("bg")), ("mark1_background", acc)].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    for i in 0..16 {
        let k = format!("color{i}");
        let v = a_get(&a, &k).to_string();
        cols.push((k, v));
    }
    let body: String = cols.iter().map(|(k, v)| format!("{k:<24}{v}\n")).collect();
    let marker = kitty_color_marker();
    kitty_write(&cx.cfg.join("kitty/aspire-colors.conf"), &marker, &format!("{marker}\n{body}"))?;
    if owned || attach || migrate {
        crate::config::write_atomic(&profile, kitty_profile(pixel))?;
    }
    if attach || migrate {
        kitty_include(cx, true, true)?;
    }
    let profile_loads_palette = kitty_profile_palette_loaded(cx);
    kitty_colors_include(cx, !profile_loads_palette)?;
    signal("USR1", "kitty");
    Ok(())
}

const FOOT_MARK: &str = "# ASPIRE: settings → color → apps → foot off takes these lines out";
const LEGACY_FOOT_MARK: &str = "# YAMI: settings → color → apps → foot off takes these lines out";

fn foot_color_marker() -> String {
    format!("# ASPIRE: palette generated by {WHO}")
}

/// foot.ini без наших помеченных include-блоков, включая блок старой Yami-конфигурации
fn foot_strip(t: &str) -> String {
    let lines = lines_keep(t);
    let mut out = String::new();
    let mut i = 0;
    while i < lines.len() {
        if [FOOT_MARK, LEGACY_FOOT_MARK].contains(&lines[i].trim()) {
            i += 1;
            if i < lines.len() && lines[i].trim() == "[main]" {
                i += 1;
            }
            if i < lines.len() && foot_color_include(lines[i]) {
                i += 1;
            }
            continue;
        }
        out.push_str(lines[i]);
        i += 1;
    }
    let body = out.trim_end_matches('\n');
    if body.is_empty() { String::new() } else { format!("{body}\n") }
}

fn foot_color_include(line: &str) -> bool {
    let line = line.trim();
    line.strip_prefix("include").is_some_and(|rest| {
        rest.trim_start().starts_with('=') && (line.ends_with("aspire-colors.ini") || line.ends_with("yami-colors.ini"))
    })
}

/// (мажор, минор) из первого «1.22» в тексте
fn first_version(s: &str) -> Option<(u32, u32)> {
    let b = s.as_bytes();
    for i in 0..b.len() {
        if !b[i].is_ascii_digit() || (i > 0 && b[i - 1].is_ascii_digit()) {
            continue;
        }
        let dot = (i..b.len()).find(|&j| !b[j].is_ascii_digit())?;
        if b[dot] != b'.' || !b.get(dot + 1).is_some_and(u8::is_ascii_digit) {
            continue;
        }
        let end = (dot + 1..b.len()).find(|&j| !b[j].is_ascii_digit()).unwrap_or(b.len());
        return Some((s[i..dot].parse().ok()?, s[dot + 1..end].parse().ok()?));
    }
    None
}

/// foot: цвета в foot/aspire-colors.ini, include на него — в конце foot.ini под своим [main]: так наши
/// цвета перекрывают [colors] выше, пока foot отмечен. Не отмечен — наши строки уходят
pub fn foot(cx: &Cx, p: &P) -> Res {
    let ini = cx.cfg.join("foot/foot.ini");
    if !cx.on("foot") {
        if ini.exists() {
            let current = read_lossy(&ini)?;
            let stripped = foot_strip(&current);
            if stripped != current {
                write(&ini, &stripped)?;
            }
        }
        return Ok(());
    }
    if !(which("foot") || cx.cfg.join("foot").is_dir()) {
        return Ok(());
    }
    let a = ansi(p);
    let s = |k: &str| a_get(&a, k).trim_start_matches('#').to_string();
    // foot 1.22: секция [colors] стала [colors-dark] (старое имя ещё читается, но с предупреждением)
    let sec = if output_of(&["foot", "--version"]).and_then(|o| first_version(&o)).is_some_and(|v| v >= (1, 22)) { "colors-dark" } else { "colors" };
    let marker = foot_color_marker();
    let mut lines = vec![marker.clone(), format!("[{sec}]"), format!("foreground={}", s("foreground")), format!("background={}", s("background")), format!("selection-foreground={}", s("selection_foreground")), format!("selection-background={}", s("selection_background")), format!("cursor={} {}", p.g("bg").trim_start_matches('#'), s("cursor")), format!("urls={}", p.g("bright").trim_start_matches('#'))];
    lines.extend((0..8).map(|i| format!("regular{i}={}", s(&format!("color{i}")))));
    lines.extend((0..8).map(|i| format!("bright{i}={}", s(&format!("color{}", i + 8)))));
    let inc = cx.cfg.join("foot/aspire-colors.ini");
    if !missing(&inc) && !kitty_managed(&inc, &marker) {
        return Err(std::io::Error::other(format!("{} belongs to the user", inc.display())));
    }
    crate::config::write_atomic(&inc, &(lines.join("\n") + "\n"))?;
    // foot раскрывает «~/» в include сам; вне дома (XDG_CONFIG_HOME где-то ещё) — полный путь
    let body = if ini.exists() { foot_strip(&read_lossy(&ini)?) } else { String::new() };
    let block = format!("{FOOT_MARK}\n[main]\ninclude={}\n", cx.tilde(&inc));
    let r = write(&ini, &format!("{body}{}{block}", if body.is_empty() { "" } else { "\n" }));
    // foot relee su configuración con SIGUSR1: las ventanas abiertas ven la paleta nueva sin reabrirse
    signal("USR1", "foot");
    signal("USR1", "footclient");
    r
}

fn nvim_color_marker() -> String {
    format!("-- ASPIRE: palette generated by {WHO}")
}

fn nvim_managed(path: &Path) -> bool {
    let marker = nvim_color_marker();
    aspire_px::paths::read_capped_nofollow(path, MAX_APP_CONFIG).is_some_and(|text| {
        let line = text.split(|&b| b == b'\n').next().unwrap_or_default();
        line.strip_suffix(b"\r").unwrap_or(line) == marker.as_bytes()
    })
}

fn nvim_colorscheme(p: &P) -> String {
    let mut out = format!("{}\nvim.cmd(\"highlight clear\")\nvim.g.colors_name = \"aspire-shell\"\nvim.o.termguicolors = true\n\nlocal c = {{\n", nvim_color_marker());
    let colors = ansi(p);
    for (name, key) in [
        ("bg", "bg"), ("panel", "panel"), ("surface", "surface"), ("surface_hi", "surfaceHi"),
        ("selection", "selection"), ("border", "border"), ("text", "text"), ("hi", "hi"),
        ("dim", "textDim"), ("faint", "textFaint"), ("accent", "accent"), ("bright", "bright"),
        ("on_accent", "onAccent"), ("ok", "ok"), ("warn", "warn"), ("red", "red"),
        ("green", "green"), ("yellow", "yellow"), ("blue", "blue"), ("magenta", "magenta"), ("cyan", "cyan"),
    ] {
        let value = match key {
            "hi" => p.hi(),
            "red" => colors.iter().find(|(name, _)| name == "color1").map(|(_, color)| color.clone()).unwrap_or_else(|| p.g("accent").to_string()),
            "green" => colors.iter().find(|(name, _)| name == "color2").map(|(_, color)| color.clone()).unwrap_or_else(|| p.g("ok").to_string()),
            "yellow" => colors.iter().find(|(name, _)| name == "color3").map(|(_, color)| color.clone()).unwrap_or_else(|| p.g("warn").to_string()),
            "blue" => colors.iter().find(|(name, _)| name == "color4").map(|(_, color)| color.clone()).unwrap_or_else(|| p.g("accent").to_string()),
            "magenta" => colors.iter().find(|(name, _)| name == "color5").map(|(_, color)| color.clone()).unwrap_or_else(|| p.g("bright").to_string()),
            "cyan" => colors.iter().find(|(name, _)| name == "color6").map(|(_, color)| color.clone()).unwrap_or_else(|| p.g("bright").to_string()),
            _ => p.g(key).to_string(),
        };
        out.push_str(&format!("  {name} = {},\n", serde_json::to_string(&value).unwrap_or_else(|_| "\"#000000\"".into())));
    }
    out.push_str("}\nlocal ansi = {\n");
    for i in 0..16 {
        let key = format!("color{i}");
        let value = colors.iter().find(|(name, _)| name == &key).map(|(_, color)| color.as_str()).unwrap_or(p.g("text"));
        out.push_str(&format!("  {},\n", serde_json::to_string(value).unwrap_or_else(|_| "\"#000000\"".into())));
    }
    out.push_str(
        "}\nfor i, v in ipairs(ansi) do\n  vim.g[\"terminal_color_\" .. (i - 1)] = v\nend\n\nlocal function hl(group, opts)\n  vim.api.nvim_set_hl(0, group, opts)\nend\n\nhl(\"Normal\", { fg = c.text, bg = c.bg })\nhl(\"NormalFloat\", { fg = c.text, bg = c.surface })\nhl(\"FloatBorder\", { fg = c.border, bg = c.surface })\nhl(\"Cursor\", { fg = c.bg, bg = c.accent })\nhl(\"CursorLine\", { bg = c.panel })\nhl(\"CursorLineNr\", { fg = c.accent, bold = true })\nhl(\"LineNr\", { fg = c.faint })\nhl(\"SignColumn\", { bg = c.bg })\nhl(\"ColorColumn\", { bg = c.panel })\nhl(\"Visual\", { bg = c.selection })\nhl(\"Search\", { fg = c.on_accent, bg = c.accent })\nhl(\"IncSearch\", { fg = c.bg, bg = c.warn })\nhl(\"MatchParen\", { fg = c.hi, bg = c.selection, bold = true })\nhl(\"Pmenu\", { fg = c.text, bg = c.surface })\nhl(\"PmenuSel\", { fg = c.hi, bg = c.selection })\nhl(\"PmenuThumb\", { bg = c.border })\nhl(\"StatusLine\", { fg = c.text, bg = c.panel })\nhl(\"StatusLineNC\", { fg = c.dim, bg = c.panel })\nhl(\"WinSeparator\", { fg = c.border })\nhl(\"TabLine\", { fg = c.dim, bg = c.panel })\nhl(\"TabLineSel\", { fg = c.on_accent, bg = c.accent })\nhl(\"TabLineFill\", { bg = c.panel })\nhl(\"Folded\", { fg = c.dim, bg = c.panel })\nhl(\"NonText\", { fg = c.faint })\nhl(\"Whitespace\", { fg = c.faint })\nhl(\"Directory\", { fg = c.blue })\nhl(\"Title\", { fg = c.accent, bold = true })\nhl(\"ErrorMsg\", { fg = c.red })\nhl(\"WarningMsg\", { fg = c.warn })\nhl(\"MoreMsg\", { fg = c.ok })\nhl(\"Question\", { fg = c.ok })\nhl(\"Comment\", { fg = c.dim, italic = true })\nhl(\"Constant\", { fg = c.yellow })\nhl(\"String\", { fg = c.green })\nhl(\"Character\", { fg = c.green })\nhl(\"Number\", { fg = c.yellow })\nhl(\"Boolean\", { fg = c.yellow })\nhl(\"Identifier\", { fg = c.text })\nhl(\"Function\", { fg = c.blue })\nhl(\"Statement\", { fg = c.magenta })\nhl(\"Keyword\", { fg = c.magenta })\nhl(\"Conditional\", { fg = c.accent })\nhl(\"Repeat\", { fg = c.accent })\nhl(\"Operator\", { fg = c.bright })\nhl(\"PreProc\", { fg = c.cyan })\nhl(\"Type\", { fg = c.cyan })\nhl(\"Special\", { fg = c.bright })\nhl(\"Delimiter\", { fg = c.dim })\nhl(\"Todo\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"Underlined\", { underline = true })\nhl(\"DiagnosticError\", { fg = c.red })\nhl(\"DiagnosticWarn\", { fg = c.warn })\nhl(\"DiagnosticInfo\", { fg = c.blue })\nhl(\"DiagnosticHint\", { fg = c.cyan })\nhl(\"DiagnosticUnderlineError\", { undercurl = true, sp = c.red })\nhl(\"DiagnosticUnderlineWarn\", { undercurl = true, sp = c.warn })\nhl(\"DiffAdd\", { fg = c.green })\nhl(\"DiffDelete\", { fg = c.red })\nhl(\"DiffChange\", { fg = c.yellow })\nhl(\"Added\", { fg = c.green })\nhl(\"Removed\", { fg = c.red })\nhl(\"Changed\", { fg = c.yellow })\nhl(\"@variable\", { fg = c.text })\nhl(\"@variable.builtin\", { fg = c.bright })\nhl(\"@keyword.return\", { fg = c.accent })\nhl(\"@function.builtin\", { fg = c.cyan })\nhl(\"@markup.heading\", { fg = c.accent, bold = true })\nhl(\"@markup.link.url\", { fg = c.blue, underline = true })\n\nhl(\"TelescopeNormal\", { fg = c.text, bg = c.surface })\nhl(\"TelescopeBorder\", { fg = c.border, bg = c.surface })\nhl(\"TelescopeTitle\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"TelescopeSelection\", { fg = c.accent, bg = c.panel, bold = true })\nhl(\"TelescopeSelectionCaret\", { fg = c.accent, bg = c.panel })\nhl(\"TelescopeMultiSelection\", { fg = c.cyan, bg = c.panel })\nhl(\"TelescopeMatching\", { fg = c.accent, bold = true })\nhl(\"TelescopePromptNormal\", { fg = c.text, bg = c.panel })\nhl(\"TelescopePromptBorder\", { fg = c.accent, bg = c.panel })\nhl(\"TelescopePromptTitle\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"TelescopeResultsNormal\", { fg = c.text, bg = c.bg })\nhl(\"TelescopeResultsBorder\", { fg = c.accent, bg = c.bg })\nhl(\"TelescopeResultsTitle\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"TelescopePreviewNormal\", { fg = c.text, bg = c.bg })\nhl(\"TelescopePreviewBorder\", { fg = c.accent, bg = c.bg })\nhl(\"TelescopePreviewTitle\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"NeoTreeNormal\", { fg = c.text, bg = c.bg })\nhl(\"NeoTreeNormalNC\", { fg = c.text, bg = c.bg })\nhl(\"NeoTreeWinSeparator\", { fg = c.border })\nhl(\"NeoTreeRootName\", { fg = c.accent, bold = true })\nhl(\"NeoTreeDirectoryName\", { fg = c.blue })\nhl(\"NeoTreeDirectoryIcon\", { fg = c.blue })\nhl(\"NeoTreeFileName\", { fg = c.text })\nhl(\"NeoTreeFileIcon\", { fg = c.dim })\nhl(\"NeoTreeIndentMarker\", { fg = c.dim })\nhl(\"NeoTreeExpander\", { fg = c.dim })\nhl(\"NeoTreeGitAdded\", { fg = c.green })\nhl(\"NeoTreeGitModified\", { fg = c.yellow })\nhl(\"NeoTreeGitDeleted\", { fg = c.red })\nhl(\"NeoTreeGitUntracked\", { fg = c.cyan })\nhl(\"NeoTreeGitConflict\", { fg = c.red })\nhl(\"NeoTreeSymbolicLinkTarget\", { fg = c.cyan })\nhl(\"WhichKey\", { fg = c.accent, bold = true })\nhl(\"WhichKeyGroup\", { fg = c.blue })\nhl(\"WhichKeyDesc\", { fg = c.text })\nhl(\"WhichKeySeparator\", { fg = c.dim })\nhl(\"WhichKeyFloat\", { link = \"NormalFloat\" })\nhl(\"WhichKeyBorder\", { link = \"FloatBorder\" })\nhl(\"WhichKeyValue\", { fg = c.dim })\nhl(\"NoiceCmdline\", { link = \"Normal\" })\nhl(\"NoiceCmdlineIcon\", { fg = c.accent })\nhl(\"NoiceCmdlinePopup\", { link = \"NormalFloat\" })\nhl(\"NoiceCmdlinePopupBorder\", { link = \"FloatBorder\" })\nhl(\"NoiceConfirm\", { link = \"NormalFloat\" })\nhl(\"NoiceConfirmBorder\", { link = \"FloatBorder\" })\nhl(\"NoiceCmdlinePopupTitle\", { link = \"FloatTitle\" })\nhl(\"NoiceFormatProgressDone\", { fg = c.bg, bg = c.accent })\nhl(\"NoiceFormatProgressTodo\", { fg = c.dim, bg = c.panel })\nhl(\"GitSignsAdd\", { fg = c.green })\nhl(\"GitSignsAddNr\", { fg = c.green })\nhl(\"GitSignsAddLn\", { fg = c.green })\nhl(\"GitSignsChange\", { fg = c.yellow })\nhl(\"GitSignsChangeNr\", { fg = c.yellow })\nhl(\"GitSignsChangeLn\", { fg = c.yellow })\nhl(\"GitSignsDelete\", { fg = c.red })\nhl(\"GitSignsDeleteNr\", { fg = c.red })\nhl(\"GitSignsDeleteLn\", { fg = c.red })\nhl(\"GitSignsTopdelete\", { fg = c.red })\nhl(\"GitSignsChangedelete\", { fg = c.yellow })\nhl(\"GitSignsUntracked\", { fg = c.cyan })\nhl(\"BufferLineFill\", { bg = c.panel })\nhl(\"BufferLineBackground\", { fg = c.dim, bg = c.panel })\nhl(\"BufferLineBufferSelected\", { fg = c.text, bg = c.bg, bold = true })\nhl(\"BufferLineBufferVisible\", { fg = c.dim, bg = c.panel })\nhl(\"BufferLineIndicatorSelected\", { fg = c.accent, bg = c.bg })\nhl(\"BufferLineModified\", { fg = c.yellow, bg = c.panel })\nhl(\"BufferLineModifiedSelected\", { fg = c.yellow, bg = c.bg })\nhl(\"BufferLineCloseButton\", { fg = c.dim, bg = c.panel })\nhl(\"BufferLineCloseButtonSelected\", { fg = c.red, bg = c.bg })\nhl(\"BufferLineSeparator\", { fg = c.panel, bg = c.panel })\nhl(\"BufferLineSeparatorSelected\", { fg = c.panel, bg = c.bg })\nhl(\"LazyNormal\", { link = \"NormalFloat\" })\nhl(\"LazyButton\", { fg = c.text, bg = c.panel })\nhl(\"LazyButtonActive\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"LazySpecial\", { fg = c.accent })\nhl(\"LazyProgressDone\", { fg = c.accent, bold = true })\nhl(\"LazyProgressTodo\", { fg = c.dim })\nhl(\"LazyCommit\", { fg = c.yellow })\nhl(\"LazyDimmed\", { fg = c.dim })\nhl(\"LazyH1\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"LazyH2\", { fg = c.accent, bold = true })\nhl(\"LazyReasonPlugin\", { fg = c.blue })\nhl(\"LazyReasonStart\", { fg = c.blue })\nhl(\"LazyReasonSource\", { fg = c.blue })\nhl(\"LazyUrl\", { fg = c.cyan, underline = true })\nhl(\"LazyValue\", { fg = c.green })\nhl(\"LazyNoCond\", { fg = c.dim })\nhl(\"LazyBoldText\", { fg = c.text, bold = true })\nhl(\"LazyItalicText\", { fg = c.text, italic = true })\nhl(\"LazyLocal\", { fg = c.yellow })\nhl(\"LazyDir\", { fg = c.blue })\nhl(\"LazyError\", { fg = c.red })\nhl(\"LazyWarning\", { fg = c.yellow })\nhl(\"LazyInfo\", { fg = c.blue })\nhl(\"LazyHint\", { fg = c.cyan })\nhl(\"LazyComment\", { fg = c.dim })\nhl(\"MasonNormal\", { link = \"NormalFloat\" })\nhl(\"MasonHeader\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"MasonHeaderSecondary\", { fg = c.on_accent, bg = c.blue, bold = true })\nhl(\"MasonHighlight\", { fg = c.accent })\nhl(\"MasonHighlightBlock\", { fg = c.on_accent, bg = c.accent })\nhl(\"MasonHighlightBlockBold\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"MasonError\", { fg = c.red })\nhl(\"MasonWarning\", { fg = c.yellow })\nhl(\"MasonMuted\", { fg = c.dim })\nhl(\"MasonMutedBlock\", { fg = c.dim, bg = c.panel })\nhl(\"NotifyBackground\", { link = \"NormalFloat\" })\nhl(\"NotifyERRORBorder\", { fg = c.red })\nhl(\"NotifyERRORIcon\", { fg = c.red })\nhl(\"NotifyERRORTitle\", { fg = c.red, bold = true })\nhl(\"NotifyWARNBorder\", { fg = c.yellow })\nhl(\"NotifyWARNIcon\", { fg = c.yellow })\nhl(\"NotifyWARNTitle\", { fg = c.yellow, bold = true })\nhl(\"NotifyINFOBorder\", { fg = c.blue })\nhl(\"NotifyINFOIcon\", { fg = c.blue })\nhl(\"NotifyINFOTitle\", { fg = c.blue, bold = true })\nhl(\"NotifyDEBUGBorder\", { fg = c.dim })\nhl(\"NotifyDEBUGIcon\", { fg = c.dim })\nhl(\"NotifyDEBUGTitle\", { fg = c.dim, bold = true })\nhl(\"NotifyTRACEBorder\", { fg = c.bright })\nhl(\"NotifyTRACEIcon\", { fg = c.bright })\nhl(\"NotifyTRACETitle\", { fg = c.bright, bold = true })\nhl(\"TroubleNormal\", { link = \"Normal\" })\nhl(\"TroubleText\", { fg = c.text })\nhl(\"TroubleCount\", { fg = c.dim })\nhl(\"TroubleFile\", { fg = c.accent })\nhl(\"TroubleSource\", { fg = c.dim })\nhl(\"TroubleCode\", { fg = c.dim })\nhl(\"TroubleFoldIcon\", { fg = c.dim })\nhl(\"TroubleIndent\", { fg = c.dim })\nhl(\"CmpItemAbbr\", { fg = c.text })\nhl(\"CmpItemAbbrDeprecated\", { fg = c.dim, strikethrough = true })\nhl(\"CmpItemAbbrMatch\", { fg = c.accent, bold = true })\nhl(\"CmpItemAbbrMatchFuzzy\", { fg = c.accent, bold = true })\nhl(\"CmpItemMenu\", { fg = c.dim })\nhl(\"CmpGhostText\", { fg = c.dim, italic = true })\nhl(\"CmpDocumentation\", { fg = c.text, bg = c.panel })\nhl(\"CmpDocumentationBorder\", { fg = c.accent, bg = c.panel })\nhl(\"BlinkCmpMenu\", { fg = c.text, bg = c.panel })\nhl(\"BlinkCmpMenuBorder\", { fg = c.accent, bg = c.panel })\nhl(\"BlinkCmpMenuSelection\", { fg = c.on_accent, bg = c.selection, bold = true })\nhl(\"BlinkCmpLabel\", { fg = c.text })\nhl(\"BlinkCmpLabelMatch\", { fg = c.accent, bold = true })\nhl(\"BlinkCmpLabelDeprecated\", { fg = c.dim, strikethrough = true })\nhl(\"BlinkCmpLabelDetail\", { fg = c.dim })\nhl(\"BlinkCmpLabelDescription\", { fg = c.dim })\nhl(\"BlinkCmpKind\", { fg = c.blue })\nhl(\"BlinkCmpSource\", { fg = c.dim })\nhl(\"BlinkCmpGhostText\", { fg = c.dim, italic = true })\nhl(\"BlinkCmpDoc\", { fg = c.text, bg = c.panel })\nhl(\"BlinkCmpDocBorder\", { fg = c.accent, bg = c.panel })\nhl(\"BlinkCmpDocSeparator\", { fg = c.dim })\nhl(\"BlinkCmpSignatureHelp\", { fg = c.text, bg = c.panel })\nhl(\"BlinkCmpSignatureHelpBorder\", { fg = c.accent, bg = c.panel })\nhl(\"SnacksPicker\", { fg = c.text, bg = c.bg })\nhl(\"SnacksPickerBorder\", { fg = c.accent, bg = c.bg })\nhl(\"SnacksPickerTitle\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"SnacksPickerBox\", { link = \"NormalFloat\" })\nhl(\"SnacksPickerInput\", { fg = c.text, bg = c.panel })\nhl(\"SnacksPickerInputBorder\", { fg = c.accent, bg = c.panel })\nhl(\"SnacksPickerInputTitle\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"SnacksPickerList\", { fg = c.text, bg = c.bg })\nhl(\"SnacksPickerListBorder\", { fg = c.accent, bg = c.bg })\nhl(\"SnacksPickerListTitle\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"SnacksPickerPreview\", { fg = c.text, bg = c.bg })\nhl(\"SnacksPickerPreviewBorder\", { fg = c.accent, bg = c.bg })\nhl(\"SnacksPickerPreviewTitle\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"SnacksPickerMatch\", { fg = c.accent, bold = true })\nhl(\"SnacksPickerDir\", { fg = c.dim })\nhl(\"SnacksPickerFile\", { fg = c.text })\nhl(\"SnacksPickerIcon\", { fg = c.blue })\nhl(\"SnacksPickerComment\", { fg = c.dim })\nhl(\"SnacksPickerBufNr\", { fg = c.dim })\nhl(\"SnacksPickerBufFlags\", { fg = c.dim })\nhl(\"SnacksPickerCol\", { fg = c.dim })\nhl(\"SnacksPickerRow\", { fg = c.dim })\nhl(\"SnacksPickerSearch\", { fg = c.bg, bg = c.yellow })\nhl(\"SnacksPickerCursorLine\", { bg = c.panel })\nhl(\"SnacksPickerPathHidden\", { fg = c.dim })\nhl(\"SnacksPickerPathIgnored\", { fg = c.dim })\nhl(\"SnacksPickerToggle\", { fg = c.dim })\nhl(\"SnacksPickerPickWin\", { fg = c.text, bg = c.panel })\nhl(\"SnacksPickerPickWinCurrent\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"SnacksPickerLabel\", { fg = c.blue })\nhl(\"SnacksPickerDesc\", { fg = c.dim })\nhl(\"SnacksPickerKeymapLhs\", { fg = c.blue })\nhl(\"SnacksPickerKeymapRhs\", { fg = c.dim })\nhl(\"SnacksPickerGitStatusAdded\", { fg = c.green })\nhl(\"SnacksPickerGitStatusModified\", { fg = c.yellow })\nhl(\"SnacksPickerGitStatusDeleted\", { fg = c.red })\nhl(\"SnacksPickerGitStatusRenamed\", { fg = c.cyan })\nhl(\"SnacksPickerGitStatusUntracked\", { fg = c.cyan })\nhl(\"SnacksPickerVirtualText\", { fg = c.dim })\nhl(\"SnacksPickerNoFile\", { fg = c.dim })\nhl(\"SnacksPickerPrompt\", { fg = c.accent })\nhl(\"SnacksDashboardHeader\", { fg = c.accent, bold = true })\nhl(\"SnacksDashboardIcon\", { fg = c.blue })\nhl(\"SnacksDashboardKey\", { fg = c.yellow, bold = true })\nhl(\"SnacksDashboardDesc\", { fg = c.text })\nhl(\"SnacksDashboardDir\", { fg = c.dim })\nhl(\"SnacksDashboardFile\", { fg = c.cyan })\nhl(\"SnacksDashboardFooter\", { fg = c.dim, italic = true })\nhl(\"SnacksDashboardSpecial\", { fg = c.yellow })\nhl(\"SnacksDashboardTitle\", { fg = c.accent, bold = true })\nhl(\"SnacksNotifierINFO\", { fg = c.blue })\nhl(\"SnacksNotifierBorderINFO\", { fg = c.blue })\nhl(\"SnacksNotifierIconINFO\", { fg = c.blue })\nhl(\"SnacksNotifierTitleINFO\", { fg = c.blue, bold = true })\nhl(\"SnacksNotifierWARN\", { fg = c.yellow })\nhl(\"SnacksNotifierBorderWARN\", { fg = c.yellow })\nhl(\"SnacksNotifierIconWARN\", { fg = c.yellow })\nhl(\"SnacksNotifierTitleWARN\", { fg = c.yellow, bold = true })\nhl(\"SnacksNotifierERROR\", { fg = c.red })\nhl(\"SnacksNotifierBorderERROR\", { fg = c.red })\nhl(\"SnacksNotifierIconERROR\", { fg = c.red })\nhl(\"SnacksNotifierTitleERROR\", { fg = c.red, bold = true })\nhl(\"SnacksNotifierDEBUG\", { fg = c.dim })\nhl(\"SnacksNotifierBorderDEBUG\", { fg = c.dim })\nhl(\"SnacksNotifierIconDEBUG\", { fg = c.dim })\nhl(\"SnacksNotifierTitleDEBUG\", { fg = c.dim, bold = true })\nhl(\"SnacksNotifierTRACE\", { fg = c.bright })\nhl(\"SnacksNotifierBorderTRACE\", { fg = c.bright })\nhl(\"SnacksNotifierIconTRACE\", { fg = c.bright })\nhl(\"SnacksNotifierTitleTRACE\", { fg = c.bright, bold = true })\nhl(\"SnacksIndent\", { fg = c.panel })\nhl(\"SnacksIndentScope\", { fg = c.dim })\nhl(\"SnacksIndentChunk\", { fg = c.dim })\nhl(\"SnacksExplorerNormal\", { link = \"Normal\" })\nhl(\"SnacksExplorerWinSeparator\", { link = \"WinSeparator\" })\nhl(\"SnacksTerminal\", { link = \"Normal\" })\nhl(\"SnacksWinBar\", { fg = c.dim, bg = c.bg })\nhl(\"SnacksWinBarSel\", { fg = c.text, bg = c.bg, bold = true })\nhl(\"IblIndent\", { fg = c.panel })\nhl(\"IblScope\", { fg = c.dim })\nhl(\"IblWhitespace\", { fg = c.panel })\nhl(\"MiniIndentscopeSymbol\", { fg = c.dim })\nhl(\"MiniIndentscopeSymbolOff\", { fg = c.panel })\nhl(\"IlluminateIlluminatedWordText\", { bg = c.panel })\nhl(\"IlluminatedWordText\", { bg = c.panel })\nhl(\"IlluminatedWordRead\", { bg = c.panel })\nhl(\"IlluminatedWordWrite\", { bg = c.panel, underline = true })\nhl(\"RainbowDelimiterRed\", { fg = c.red })\nhl(\"RainbowDelimiterYellow\", { fg = c.yellow })\nhl(\"RainbowDelimiterBlue\", { fg = c.blue })\nhl(\"RainbowDelimiterOrange\", { fg = c.yellow })\nhl(\"RainbowDelimiterGreen\", { fg = c.green })\nhl(\"RainbowDelimiterViolet\", { fg = c.magenta })\nhl(\"RainbowDelimiterCyan\", { fg = c.cyan })\nhl(\"NavicText\", { fg = c.text })\nhl(\"NavicSeparator\", { fg = c.dim })\nhl(\"TodoBgTODO\", { fg = c.bg, bg = c.yellow, bold = true })\nhl(\"TodoFgTODO\", { fg = c.yellow })\nhl(\"TodoSignTODO\", { fg = c.yellow })\nhl(\"TodoBgFIX\", { fg = c.bg, bg = c.red, bold = true })\nhl(\"TodoFgFIX\", { fg = c.red })\nhl(\"TodoSignFIX\", { fg = c.red })\nhl(\"TodoBgHACK\", { fg = c.bg, bg = c.magenta, bold = true })\nhl(\"TodoFgHACK\", { fg = c.magenta })\nhl(\"TodoSignHACK\", { fg = c.magenta })\nhl(\"TodoBgWARN\", { fg = c.bg, bg = c.yellow, bold = true })\nhl(\"TodoFgWARN\", { fg = c.yellow })\nhl(\"TodoSignWARN\", { fg = c.yellow })\nhl(\"TodoBgPERF\", { fg = c.bg, bg = c.cyan, bold = true })\nhl(\"TodoFgPERF\", { fg = c.cyan })\nhl(\"TodoSignPERF\", { fg = c.cyan })\nhl(\"TodoBgNOTE\", { fg = c.bg, bg = c.blue, bold = true })\nhl(\"TodoFgNOTE\", { fg = c.blue })\nhl(\"TodoSignNOTE\", { fg = c.blue })\nhl(\"TodoBgTEST\", { fg = c.bg, bg = c.green, bold = true })\nhl(\"TodoFgTEST\", { fg = c.green })\nhl(\"TodoSignTEST\", { fg = c.green })\nhl(\"FlashLabel\", { fg = c.on_accent, bg = c.accent, bold = true })\nhl(\"FlashMatch\", { fg = c.bg, bg = c.yellow })\nhl(\"FlashCurrent\", { fg = c.bg, bg = c.green })\nhl(\"FlashBackdrop\", { fg = c.dim })\nhl(\"FidgetTitle\", { fg = c.accent, bold = true })\nhl(\"FidgetTask\", { fg = c.dim })\nhl(\"MiniIconsAzure\", { fg = c.blue })\nhl(\"MiniIconsBlue\", { fg = c.blue })\nhl(\"MiniIconsCyan\", { fg = c.cyan })\nhl(\"MiniIconsGreen\", { fg = c.green })\nhl(\"MiniIconsGrey\", { fg = c.text })\nhl(\"MiniIconsOrange\", { fg = c.yellow })\nhl(\"MiniIconsPurple\", { fg = c.magenta })\nhl(\"MiniIconsRed\", { fg = c.red })\nhl(\"MiniIconsYellow\", { fg = c.yellow })\n\n",
    );
    out
}

pub fn neovim(cx: &Cx, p: &P) -> Res {
    let dir = cx.cfg.join("nvim/colors");
    let path = dir.join("aspire-shell.lua");
    if !cx.on("nvim") {
        if nvim_managed(&path) {
            let _ = std::fs::remove_file(path);
        }
        return Ok(());
    }
    if !(which("nvim") || cx.cfg.join("nvim").is_dir()) {
        return Ok(());
    }
    if !missing(&path) && !nvim_managed(&path) {
        return Err(std::io::Error::other(format!("{} belongs to the user", path.display())));
    }
    std::fs::create_dir_all(&dir)?;
    write_keep_link(&path, &nvim_colorscheme(p))
}

/// Alacritty: escribe un archivo propio y conserva cualquier `aspire.toml` preexistente.
const ALACRITTY_IMPORT_MARK: &str = "# ASPIRE: alacritty-import-original=";
const GHOSTTY_THEME_MARK: &str = "# ASPIRE: ghostty-theme-original=";

fn toml_array_end(text: &str) -> Option<usize> {
    let mut quote = None;
    let mut escaped = false;
    let mut comment = false;
    let mut depth = 0usize;
    let mut started = false;
    for (i, ch) in text.char_indices() {
        if comment {
            if ch == '\n' { comment = false; }
            continue;
        }
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' && q == '"' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '#' => comment = true,
            '"' | '\'' => quote = Some(ch),
            '[' => { started = true; depth += 1; }
            ']' if started => {
                depth = depth.saturating_sub(1);
                if depth == 0 { return Some(i + ch.len_utf8()); }
            }
            _ => {}
        }
    }
    None
}

fn toml_string_array(value: &str) -> Option<Vec<String>> {
    let end = toml_array_end(value)?;
    let array = value.trim().get(..end)?;
    let body = array.strip_prefix('[')?.strip_suffix(']')?;
    let mut chars = body.char_indices().peekable();
    let mut out = Vec::new();
    while let Some((i, ch)) = chars.next() {
        if ch.is_whitespace() || ch == ',' { continue; }
        if ch == '#' {
            while chars.next().is_some_and(|(_, c)| c != '\n') {}
            continue;
        }
        if ch == '"' {
            let mut escaped = false;
            let mut end = None;
            for (j, c) in chars.by_ref() {
                if escaped { escaped = false; }
                else if c == '\\' { escaped = true; }
                else if c == '"' { end = Some(j + c.len_utf8()); break; }
            }
            let token = body.get(i..end?)?;
            out.push(serde_json::from_str(token).ok()?);
        } else if ch == '\'' {
            let end = body[i + 1..].find('\'')? + i + 1;
            out.push(body[i + 1..end].to_string());
            while chars.peek().is_some_and(|(_, c)| *c != '\'') { chars.next(); }
            chars.next();
        } else {
            return None;
        }
    }
    Some(out)
}

fn restore_alacritty_import(text: &str) -> Result<String, String> {
    let mut lines = text.split('\n').map(str::to_string).collect::<Vec<_>>();
    let Some(mark) = lines.iter().position(|line| line.trim_start().starts_with(ALACRITTY_IMPORT_MARK)) else { return Ok(text.to_string()) };
    let raw = lines[mark].trim_start().strip_prefix(ALACRITTY_IMPORT_MARK).unwrap_or("").trim();
    let created_general = raw == "created-general";
    let original = if matches!(raw, "none" | "created-general") { None } else { Some(serde_json::from_str::<String>(raw).map_err(|e| format!("invalid Aspire import marker: {e}"))?) };
    let import = (mark + 1..lines.len()).find(|&i| lines[i].trim_start().split_once('=').is_some_and(|(key, _)| key.trim() == "import"))
        .ok_or_else(|| "Aspire Alacritty import marker has no import line".to_string())?;
    let block = lines[import..].join("\n");
    let eq = lines[import].find('=').unwrap_or(0);
    let array_end = toml_array_end(block.get(eq + 1..).unwrap_or("")).ok_or_else(|| "cannot find the end of Aspire Alacritty import".to_string())?;
    let current_end = import + block[..eq + 1 + array_end].matches('\n').count();
    let replacement = original.map(|value| value.split('\n').map(str::to_string).collect::<Vec<_>>()).unwrap_or_default();
    lines.splice(mark..=current_end, replacement);
    if created_general {
        if let Some(section) = lines.iter().rposition(|line| line.trim() == "[general]") {
            if lines[section + 1..].iter().all(|line| line.trim().is_empty()) {
                lines.drain(section..);
            }
        }
    }
    let restored = lines.join("\n");
    Ok(restored)
}

fn rewrite_alacritty_import(text: &str, enabled: bool, import_path: &str) -> Result<String, String> {
    let restored = restore_alacritty_import(text)?;
    if !enabled { return Ok(restored); }
    let mut lines = restored.split('\n').map(str::to_string).collect::<Vec<_>>();
    let general = lines.iter().position(|line| line.trim() == "[general]");
    let Some(section) = general else {
        let original = if restored.trim().is_empty() { String::new() } else { restored.trim_end_matches('\n').to_string() };
        let mut out = original;
        if !out.is_empty() { out.push_str("\n\n"); }
        out.push_str("[general]\n");
        out.push_str(&format!("{ALACRITTY_IMPORT_MARK}created-general\nimport = [{}]\n", serde_json::to_string(import_path).unwrap_or_default()));
        return Ok(out);
    };
    let end = (section + 1..lines.len()).find(|&i| lines[i].trim_start().starts_with('[')).unwrap_or(lines.len());
    let imports = (section + 1..end).filter(|&i| lines[i].trim_start().split_once('=').is_some_and(|(key, _)| key.trim() == "import")).collect::<Vec<_>>();
    if imports.len() > 1 { return Err("Alacritty has multiple import keys in [general]".into()); }
    let Some(&index) = imports.first() else {
        let marker = format!("{ALACRITTY_IMPORT_MARK}none");
        lines.splice(end..end, [marker, format!("import = [{}]", serde_json::to_string(import_path).unwrap_or_default())]);
        return Ok(lines.join("\n"));
    };
    let tail = lines[index..end].join("\n");
    let array_start = tail.find('=').and_then(|i| tail[i + 1..].find('[').map(|j| i + 1 + j)).ok_or_else(|| "Alacritty import is not an array".to_string())?;
    let array_end = toml_array_end(&tail[array_start..]).ok_or_else(|| "cannot parse Alacritty import array".to_string())?;
    let mut values = toml_string_array(&tail[array_start..array_start + array_end]).ok_or_else(|| "Alacritty imports must be an array of strings".to_string())?;
    if values.iter().any(|value| value == import_path) { return Ok(restored); }
    let end_line = tail[..array_start + array_end].lines().count().saturating_sub(1) + index;
    let original = lines[index..=end_line].join("\n");
    values.push(import_path.to_string());
    let indent = &lines[index][..lines[index].len() - lines[index].trim_start().len()];
    let replacement = vec![
        format!("{ALACRITTY_IMPORT_MARK}{}", serde_json::to_string(&original).unwrap_or_default()),
        format!("{indent}import = {}", serde_json::to_string(&values).unwrap_or_default()),
    ];
    lines.splice(index..=end_line, replacement);
    Ok(lines.join("\n"))
}

fn restore_ghostty_theme(text: &str) -> Result<String, String> {
    let mut lines = text.split('\n').map(str::to_string).collect::<Vec<_>>();
    let Some(mark) = lines.iter().position(|line| line.trim_start().starts_with(GHOSTTY_THEME_MARK)) else { return Ok(text.to_string()) };
    let raw = lines[mark].trim_start().strip_prefix(GHOSTTY_THEME_MARK).unwrap_or("").trim();
    let original = if raw == "none" { None } else { Some(serde_json::from_str::<String>(raw).map_err(|e| format!("invalid Ghostty theme marker: {e}"))?) };
    let theme = (mark + 1..lines.len()).find(|&i| lines[i].trim_start().split_once('=').is_some_and(|(key, _)| key.trim() == "theme"))
        .ok_or_else(|| "Aspire Ghostty theme marker has no theme line".to_string())?;
    let replacement = original.into_iter().collect::<Vec<_>>();
    lines.splice(mark..=theme, replacement);
    Ok(lines.join("\n"))
}

fn rewrite_ghostty_theme(text: &str, enabled: bool) -> Result<String, String> {
    let restored = restore_ghostty_theme(text)?;
    if !enabled { return Ok(restored); }
    let mut lines = if restored.is_empty() { Vec::new() } else { restored.split('\n').map(str::to_string).collect::<Vec<_>>() };
    let themes = lines.iter().enumerate().filter(|(_, line)| {
        !line.trim_start().starts_with('#') && line.trim_start().split_once('=').is_some_and(|(key, _)| key.trim() == "theme")
    }).map(|(i, _)| i).collect::<Vec<_>>();
    if themes.len() > 1 { return Err("Ghostty has multiple theme keys".into()); }
    if let Some(&index) = themes.first() {
        let value = lines[index].split_once('=').map(|(_, value)| value.trim().trim_matches('"').trim_matches('\'')).unwrap_or("");
        if value == "aspire-shell" { return Ok(restored); }
        let original = lines[index].clone();
        lines.splice(index..=index, [format!("{GHOSTTY_THEME_MARK}{}", serde_json::to_string(&original).unwrap_or_default()), "theme = \"aspire-shell\"".into()]);
    } else {
        lines.push(format!("{GHOSTTY_THEME_MARK}none"));
        lines.push("theme = \"aspire-shell\"".into());
    }
    Ok(lines.join("\n"))
}

pub fn alacritty(cx: &Cx, p: &P) -> Res {
    let out = cx.cfg.join("alacritty/aspire-shell.toml");
    let conf = cx.cfg.join("alacritty/alacritty.toml");
    let marker = format!("# ASPIRE: palette generated by {WHO}");
    if !cx.on("alacritty") {
        if conf.exists() {
            let current = read_lossy(&conf)?;
            let restored = rewrite_alacritty_import(&current, false, &cx.tilde(&out)).map_err(std::io::Error::other)?;
            if restored != current { write(&conf, &restored)?; }
        }
        if !missing(&out) && kitty_managed(&out, &marker) {
            let _ = std::fs::remove_file(&out);
        }
        return Ok(());
    }
    if !(which("alacritty") || cx.cfg.join("alacritty").is_dir()) {
        return Ok(());
    }
    let current = if conf.exists() { read_lossy(&conf)? } else { String::new() };
    let configured = rewrite_alacritty_import(&current, true, &cx.tilde(&out)).map_err(std::io::Error::other)?;
    let a = ansi(p);
    let body = format!(
        "{marker}\n[colors.primary]\nbackground = \"{}\"\nforeground = \"{}\"\n\n[colors.cursor]\ncursor = \"{}\"\ntext = \"{}\"\n\n[colors.selection]\nbackground = \"{}\"\ntext = \"{}\"\n\n[colors.normal]\n{}\n[colors.bright]\n{}",
        a_get(&a, "background"),
        a_get(&a, "foreground"),
        a_get(&a, "cursor"),
        a_get(&a, "background"),
        a_get(&a, "selection_background"),
        a_get(&a, "selection_foreground"),
        ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"]
            .iter()
            .enumerate()
            .map(|(i, n)| format!("{n} = \"{}\"\n", a_get(&a, &format!("color{i}"))))
            .collect::<String>(),
        ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"]
            .iter()
            .enumerate()
            .map(|(i, n)| format!("{n} = \"{}\"\n", a_get(&a, &format!("color{}", i + 8))))
            .collect::<String>(),
    );
    kitty_write(&out, &marker, &body)?;
    if configured != current {
        std::fs::create_dir_all(conf.parent().unwrap_or(&cx.cfg))?;
        write(&conf, &configured)?;
    }
    Ok(())
}

/// Ghostty: genera un tema independiente y gestiona la referencia `theme = aspire-shell`.
pub fn ghostty(cx: &Cx, p: &P) -> Res {
    let out = cx.cfg.join("ghostty/themes/aspire-shell");
    let conf = cx.cfg.join("ghostty/config");
    let marker = format!("# ASPIRE: palette generated by {WHO}");
    if !cx.on("ghostty") {
        let mut changed = false;
        if conf.exists() {
            let current = read_lossy(&conf)?;
            let restored = rewrite_ghostty_theme(&current, false).map_err(std::io::Error::other)?;
            if restored != current { write(&conf, &restored)?; changed = true; }
        }
        if !missing(&out) && kitty_managed(&out, &marker) {
            let _ = std::fs::remove_file(&out);
            changed = true;
        }
        if changed { signal("USR2", "ghostty"); }
        return Ok(());
    }
    if !(which("ghostty") || cx.cfg.join("ghostty").is_dir()) {
        return Ok(());
    }
    let current = if conf.exists() { read_lossy(&conf)? } else { String::new() };
    let configured = rewrite_ghostty_theme(&current, true).map_err(std::io::Error::other)?;
    let a = ansi(p);
    let mut lines = vec![
        marker.clone(),
        format!("background = {}", a_get(&a, "background")),
        format!("foreground = {}", a_get(&a, "foreground")),
        format!("cursor-color = {}", a_get(&a, "cursor")),
        format!("cursor-text = {}", a_get(&a, "background")),
        format!("selection-background = {}", a_get(&a, "selection_background")),
        format!("selection-foreground = {}", a_get(&a, "selection_foreground")),
    ];
    for i in 0..16 {
        lines.push(format!("palette = {i}={}", a_get(&a, &format!("color{i}"))));
    }
    kitty_write(&out, &marker, &(lines.join("\n") + "\n"))?;
    if configured != current {
        std::fs::create_dir_all(conf.parent().unwrap_or(&cx.cfg))?;
        write(&conf, &configured)?;
    }
    signal("USR2", "ghostty");
    Ok(())
}

/// Delete only the old Aspire-generated Rio theme; Rio is no longer a terminal option.
pub fn remove_legacy_rio(cx: &Cx, _p: &P) -> Res {
    let path = cx.cfg.join("rio/themes/aspire-shell.toml");
    let marker = format!("# ASPIRE: palette generated by {WHO}");
    if !missing(&path) && kitty_managed(&path, &marker) {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

/// `[слово]` в начале строки: слово
fn head_word(line: &str) -> Option<&str> {
    let t = line.trim_start().strip_prefix('[')?;
    let end = t.find(|c: char| !is_word(c))?;
    (end > 0 && t[end..].starts_with(']')).then(|| &t[..end])
}

/// `слово =` в начале строки: слово
fn key_word(line: &str) -> Option<&str> {
    let t = line.trim_start();
    let end = t.find(|c: char| !is_word(c)).unwrap_or(t.len());
    (end > 0 && t[end..].trim_start().starts_with('=')).then(|| &t[..end])
}

/// Degradado de ocho pasos desde la paleta activa de Aspire, no un tema Cava estático.
fn cava_colors(p: &P) -> [(&'static str, String); 11] {
    let low = |amount| mix(p.g("dim"), p.g("accent"), amount);
    let high = |amount| mix(p.g("accent"), p.g("bright"), amount);
    let gradient = [low(0.25), low(0.5), low(0.75), p.g("accent").to_string(), high(0.25), high(0.5), high(0.75), p.g("bright").to_string()];
    [
        ("background", format!("'{}'", p.g("bg"))),
        ("gradient", "1".to_string()),
        ("gradient_count", "8".to_string()),
        ("gradient_color_1", format!("'{}'", gradient[0])),
        ("gradient_color_2", format!("'{}'", gradient[1])),
        ("gradient_color_3", format!("'{}'", gradient[2])),
        ("gradient_color_4", format!("'{}'", gradient[3])),
        ("gradient_color_5", format!("'{}'", gradient[4])),
        ("gradient_color_6", format!("'{}'", gradient[5])),
        ("gradient_color_7", format!("'{}'", gradient[6])),
        ("gradient_color_8", format!("'{}'", gradient[7])),
    ]
}

/// Cava relee los colores con SIGUSR2 si ya está abierta.
pub fn cava(cx: &Cx, p: &P) -> Res {
    let conf = cx.cfg.join("cava/config");
    if !cx.on("cava") {
        return Ok(());
    }
    let text = match std::fs::read_to_string(&conf) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !which("cava") => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let ours = cava_colors(p);
    let new = cava_merge(&text, &ours);
    if new != text {
        write(&conf, &new)?;
        signal("USR2", "cava");
    }
    Ok(())
}

// ── editores VS Code ─────────────────────────────────────────────────────────
const VSCODE_EXTENSION: &str = "aspire-shell.aspire-shell-theme-1.0.0";
const VSCODE_MARKER: &str = ".aspire-shell-managed";
const VSCODE_EXTENSION_ROOTS: &[(&str, &[&str])] = &[
    (".vscode/extensions", &["code"]),
    (".vscode-insiders/extensions", &["code-insiders"]),
    (".vscode-oss/extensions", &["code-oss", "codium"]),
    (".cursor/extensions", &["cursor"]),
    (".codeium/windsurf/extensions", &["windsurf"]),
];

fn vscode_extension_roots(home: &Path) -> Vec<PathBuf> {
    VSCODE_EXTENSION_ROOTS
        .iter()
        .filter_map(|(relative, programs)| {
            let root = home.join(relative);
            (root.is_dir() || programs.iter().any(|name| which(name))).then_some(root)
        })
        .collect()
}

pub fn vscode_installed() -> bool {
    !vscode_extension_roots(&aspire_px::paths::home()).is_empty()
}

fn vscode_theme(p: &P) -> serde_json::Value {
    let terminal = ansi(p);
    let ansi_color = |name: &str| terminal.iter().find(|(key, _)| key == name).map_or(p.g("text"), |(_, value)| value.as_str());
    let mut colors = serde_json::Map::new();
    for (key, value) in [
        ("focusBorder", p.g("accent")),
        ("foreground", p.g("text")),
        ("descriptionForeground", p.g("textDim")),
        ("disabledForeground", p.g("textFaint")),
        ("errorForeground", ansi_color("color1")),
        ("widget.shadow", "#00000066"),
        ("selection.background", p.g("selection")),
        ("icon.foreground", p.g("text")),
        ("activityBar.background", p.g("bg")),
        ("activityBar.foreground", p.g("text")),
        ("activityBar.inactiveForeground", p.g("textDim")),
        ("activityBar.activeBorder", p.g("accent")),
        ("activityBarBadge.background", p.g("accent")),
        ("activityBarBadge.foreground", p.g("onAccent")),
        ("sideBar.background", p.g("bg")),
        ("sideBar.foreground", p.g("text")),
        ("sideBarTitle.foreground", p.g("textDim")),
        ("sideBarSectionHeader.background", p.g("panel")),
        ("sideBarSectionHeader.foreground", p.g("text")),
        ("titleBar.activeBackground", p.g("bg")),
        ("titleBar.activeForeground", p.g("text")),
        ("titleBar.inactiveBackground", p.g("panel")),
        ("titleBar.inactiveForeground", p.g("textDim")),
        ("statusBar.background", p.g("panel")),
        ("statusBar.foreground", p.g("text")),
        ("statusBar.debuggingBackground", p.g("accent")),
        ("statusBar.debuggingForeground", p.g("onAccent")),
        ("tab.activeBackground", p.g("bg")),
        ("tab.activeForeground", p.g("textHi")),
        ("tab.activeBorderTop", p.g("accent")),
        ("tab.inactiveBackground", p.g("panel")),
        ("tab.inactiveForeground", p.g("textDim")),
        ("editor.background", p.g("bg")),
        ("editor.foreground", p.g("text")),
        ("editorLineNumber.foreground", p.g("textFaint")),
        ("editorLineNumber.activeForeground", p.g("accent")),
        ("editor.selectionBackground", p.g("selection")),
        ("editor.lineHighlightBackground", p.g("panel")),
        ("editorCursor.foreground", p.g("accent")),
        ("editorIndentGuide.background", p.g("border")),
        ("editorIndentGuide.activeBackground", p.g("textDim")),
        ("editorWhitespace.foreground", p.g("textFaint")),
        ("editorWidget.background", p.g("surface")),
        ("editorWidget.border", p.g("border")),
        ("input.background", p.g("surface")),
        ("input.foreground", p.g("text")),
        ("input.border", p.g("border")),
        ("inputOption.activeBorder", p.g("accent")),
        ("list.activeSelectionBackground", p.g("selection")),
        ("list.activeSelectionForeground", p.g("textHi")),
        ("list.hoverBackground", p.g("panel")),
        ("button.background", p.g("accent")),
        ("button.foreground", p.g("onAccent")),
        ("badge.background", p.g("accent")),
        ("badge.foreground", p.g("onAccent")),
        ("panel.background", p.g("panel")),
        ("panel.border", p.g("border")),
        ("terminal.background", p.g("bg")),
        ("terminal.foreground", p.g("text")),
        ("terminalCursor.foreground", p.g("accent")),
        ("terminal.selectionBackground", p.g("selection")),
        ("terminal.ansiBlack", ansi_color("color0")),
        ("terminal.ansiRed", ansi_color("color1")),
        ("terminal.ansiGreen", ansi_color("color2")),
        ("terminal.ansiYellow", ansi_color("color3")),
        ("terminal.ansiBlue", ansi_color("color4")),
        ("terminal.ansiMagenta", ansi_color("color5")),
        ("terminal.ansiCyan", ansi_color("color6")),
        ("terminal.ansiWhite", ansi_color("color7")),
        ("terminal.ansiBrightBlack", ansi_color("color8")),
        ("terminal.ansiBrightRed", ansi_color("color9")),
        ("terminal.ansiBrightGreen", ansi_color("color10")),
        ("terminal.ansiBrightYellow", ansi_color("color11")),
        ("terminal.ansiBrightBlue", ansi_color("color12")),
        ("terminal.ansiBrightMagenta", ansi_color("color13")),
        ("terminal.ansiBrightCyan", ansi_color("color14")),
        ("terminal.ansiBrightWhite", ansi_color("color15")),
        ("editorError.foreground", ansi_color("color1")),
        ("editorWarning.foreground", ansi_color("color3")),
        ("editorInfo.foreground", ansi_color("color4")),
        ("editorHint.foreground", p.g("textFaint")),
        ("gitDecoration.addedResourceForeground", ansi_color("color2")),
        ("gitDecoration.modifiedResourceForeground", ansi_color("color3")),
        ("gitDecoration.deletedResourceForeground", ansi_color("color1")),
        ("progressBar.background", p.g("accent")),
        ("scrollbarSlider.background", p.g("border")),
        ("scrollbarSlider.hoverBackground", p.g("textDim")),
        ("breadcrumb.foreground", p.g("textDim")),
        ("breadcrumb.activeSelectionForeground", ansi_color("color4")),
    ] {
        colors.insert(key.into(), value.into());
    }
    let token_colors = serde_json::json!([
            {"scope": ["comment", "punctuation.definition.comment"], "settings": {"foreground": p.g("textDim"), "fontStyle": "italic"}},
            {"scope": ["string", "string.quoted"], "settings": {"foreground": ansi_color("color2")}},
            {"scope": ["constant.numeric", "constant.language"], "settings": {"foreground": ansi_color("color3")}},
            {"scope": ["keyword", "storage", "keyword.operator"], "settings": {"foreground": ansi_color("color5")}},
            {"scope": ["entity.name.function", "support.function"], "settings": {"foreground": ansi_color("color4")}},
            {"scope": ["entity.name.type", "entity.name.class", "support.type"], "settings": {"foreground": ansi_color("color6")}},
            {"scope": ["variable", "meta.definition.variable"], "settings": {"foreground": p.g("text")}},
            {"scope": ["entity.name.tag", "punctuation.definition.tag"], "settings": {"foreground": ansi_color("color5")}},
            {"scope": ["invalid", "invalid.illegal"], "settings": {"foreground": ansi_color("color1")}}
        ]);
    serde_json::json!({
        "type": if p.light() { "light" } else { "dark" },
        "colors": colors,
        "tokenColors": token_colors
    })
}

fn vscode_manifest(p: &P) -> serde_json::Value {
    serde_json::json!({
        "name": "aspire-shell-theme",
        "displayName": "Aspire Shell Theme",
        "description": "Color theme generated from the active Aspire Shell palette",
        "publisher": "aspire-shell",
        "version": "1.0.0",
        "engines": {"vscode": "^1.70.0"},
        "categories": ["Themes"],
        "contributes": {
            "themes": [{
                "label": "Aspire Shell",
                "uiTheme": if p.light() { "vs" } else { "vs-dark" },
                "path": "./themes/aspire-shell-color-theme.json"
            }]
        }
    })
}

fn write_json(path: &Path, value: &serde_json::Value) -> Res {
    let text = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
    write(path, &(text + "\n"))
}

pub fn vscode(cx: &Cx, p: &P) -> Res {
    let enabled = cx.on("vscode");
    for root in vscode_extension_roots(&cx.home) {
        let extension = root.join(VSCODE_EXTENSION);
        let marker = extension.join(VSCODE_MARKER);
        if !enabled {
            if marker.is_file() {
                std::fs::remove_dir_all(&extension)?;
            }
            continue;
        }
        if extension.exists() && !marker.is_file() {
            return Err(std::io::Error::other(format!("{} exists and is not Aspire-managed", extension.display())));
        }
        std::fs::create_dir_all(extension.join("themes"))?;
        write(&marker, "Generated by aspire-shell; safe to remove when the VS Code palette integration is disabled.\n")?;
        write_json(&extension.join("package.json"), &vscode_manifest(p))?;
        write_json(&extension.join("themes/aspire-shell-color-theme.json"), &vscode_theme(p))?;
    }
    Ok(())
}

// ── favnyr ──────────────────────────────────────────────────────────────────
/// Tema de favnyr (Slint) en ~/.local/share/favnyr/themes/aspire-core.toml con sus variantes
/// clara y oscura; favnyr lo usa si su config.toml tiene theme_id = "user:aspire-core.toml".
pub fn favnyr(cx: &Cx, p: &P) -> Res {
    if !cx.on("favnyr") {
        return Ok(());
    }
    let dir = aspire_px::paths::data_dir().join("favnyr/themes");
    if !dir.is_dir() {
        return Ok(());
    }
    // la variante que no está activa se deriva del acento (no hay segunda paleta guardada)
    let other = derive(p.g("accent"), 1.0, !p.light());
    let (light, dark): (&P, &P) = if p.light() { (p, &other) } else { (&other, p) };
    let text = format!(
        "# Generado por aspire-shell; los cambios manuales se reemplazan.\nschema_version = 1\n{}{}",
        favnyr_section(light, "light"),
        favnyr_section(dark, "dark")
    );
    let f = dir.join("aspire-core.toml");
    if std::fs::read_to_string(&f).ok().as_deref() == Some(text.as_str()) {
        return Ok(());
    }
    write(&f, &text)
}

/// `[modo.opacity]` y `[modo.colors]` del tema de favnyr desde una paleta.
fn favnyr_section(p: &P, mode: &str) -> String {
    let a = ansi(p);
    let c = |k: &str| a.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_else(|| p.g("text").to_string());
    let g = |k: &str| p.g(k).to_string();
    let with_alpha = |k: &str, a: &str| format!("{}{a}", p.g(k));
    let on = |k: &str| if k == "folder_slate_foreground" { g("bg") } else { g("onAccent") };
    let rows: Vec<(&str, String)> = vec![
        ("background", g("bg")),
        ("surface", g("surface")),
        ("toolbar", g("panel")),
        ("foreground", g("text")),
        ("border", g("border")),
        ("accent_background", g("accent")),
        ("accent_foreground", g("onAccent")),
        ("disk_normal", g("dim")),
        ("danger", c("color1")),
        ("alternate_background", g("codeBg")),
        ("danger_foreground", g("onAccent")),
        ("success", g("ok")),
        ("warning", g("warn")),
        ("extension", g("accent")),
        ("disk_normal_foreground", g("text")),
        ("disk_warning_foreground", g("onAccent")),
        ("disk_critical_foreground", g("onAccent")),
        ("toast_success", g("surfaceHi")),
        ("toast_info", g("surfaceHi")),
        ("toast_danger", g("surfaceHi")),
        ("tooltip_background", g("panel")),
        ("tooltip_foreground", g("text")),
        ("shadow", "#000000".into()),
        ("file_application", c("color2")),
        ("file_archive", c("color3")),
        ("file_audio", c("color5")),
        ("file_document", c("color4")),
        ("file_image", c("color6")),
        ("file_video", c("color5")),
        ("file_registry", g("dim")),
        ("folder_default", g("warn")),
        ("folder_red", c("color1")),
        ("folder_green", c("color2")),
        ("folder_teal", c("color6")),
        ("folder_blue", c("color4")),
        ("folder_violet", c("color5")),
        ("folder_pink", c("color13")),
        ("folder_slate", g("textDim")),
        ("age_hour", g("accent")),
        ("age_hours", c("color3")),
        ("age_day", c("color3")),
        ("age_week", c("color6")),
        ("age_month", c("color4")),
        ("age_year", g("glow")),
        ("age_older", g("dim")),
        ("folder_red_foreground", on("folder_red_foreground")),
        ("folder_green_foreground", on("folder_green_foreground")),
        ("folder_teal_foreground", on("folder_teal_foreground")),
        ("folder_blue_foreground", on("folder_blue_foreground")),
        ("folder_violet_foreground", on("folder_violet_foreground")),
        ("folder_pink_foreground", on("folder_pink_foreground")),
        ("folder_slate_foreground", on("folder_slate_foreground")),
        ("track", with_alpha("border", "38")),
        ("disk_warning", with_alpha("warn", "88")),
        ("disk_critical", format!("{}88", c("color1"))),
        ("modal_overlay", "#00000073".into()),
    ];
    let mut o = format!("\n[{mode}.opacity]\nhidden = 0.56\nage = 0.18\n\n[{mode}.colors]\n");
    for (k, v) in rows {
        o += &format!("{k} = \"{v}\"\n");
    }
    o
}

/// [color] конфига cava с нашими строками: свои ключи заменены, `theme` погашен, остальное как было
fn cava_merge(text: &str, ours: &[(&str, String)]) -> String {
    let rows = || ours.iter().map(|(k, v)| format!("{k} = {v}"));
    let (mut out, mut in_color, mut done): (Vec<String>, bool, bool) = (vec![], false, false);
    for line in lines_of(text) {
        if let Some(h) = head_word(line) {
            in_color = h == "color";
            out.push(line.to_string());
            if in_color && !done {
                out.extend(rows());
                done = true;
            }
            continue;
        }
        if in_color && key_word(line).is_some_and(|k| ours.iter().any(|(x, _)| *x == k)) {
            continue;
        }
        // тема cava 0.10 (`theme = …`) главнее градиента: строку не стираем, а гасим, вернуть — убрать «;» (#34)
        if in_color && key_word(line) == Some("theme") {
            out.push(format!("; {}  ; aspire: off, the palette gradient of this section wins", line.trim()));
            continue;
        }
        out.push(line.to_string());
    }
    if !done {
        if out.iter().all(|line| line.is_empty()) {
            out.clear();
        } else if out.last().is_some_and(|line| !line.is_empty()) {
            out.push(String::new());
        }
        out.push("[color]".to_string());
        out.extend(rows());
    }
    out.join("\n") + "\n"
}

/// `[имя]` в начале строки: имя как есть
fn table_name(line: &str) -> Option<&str> {
    let t = line.trim_start().strip_prefix('[')?;
    let end = t.find(']')?;
    (end > 0).then(|| &t[..end])
}

/// значение `palette = …` верхнего уровня
fn palette_value(line: &str) -> Option<&str> {
    let t = line.trim_start().strip_prefix("palette")?.trim_start().strip_prefix('=')?.trim_start();
    let t = t.strip_prefix(['\'', '"']).unwrap_or(t);
    let end = t.find(|c: char| c == '\'' || c == '"' || c == '#' || c.is_whitespace()).unwrap_or(t.len());
    Some(&t[..end])
}

/// starship: палитра [palettes.aspire] и palette = "aspire", если палитры не выбрано: выбранную свою не
/// трогаем, [palettes.aspire] лежит рядом
pub fn starship(cx: &Cx, p: &P) -> Res {
    let conf = cx.cfg.join("starship.toml");
    if !cx.on("starship") {
        return Ok(());
    }
    let text = match std::fs::read_to_string(&conf) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && which("starship") => STARSHIP_DEFAULT.to_string(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let pal = starship_palette(p);
    // своя таблица палитры — заново; строка palette = … верхнего уровня — только если её нет
    let (mut out, mut skip, mut seen_table, mut chosen): (Vec<String>, bool, bool, Option<String>) = (vec![], false, false, None);
    for line in lines_of(&text) {
        if let Some(h) = table_name(line) {
            seen_table = true;
            skip = h.trim() == "palettes.aspire";
            if skip {
                continue;
            }
        }
        if skip {
            continue;
        }
        if !seen_table {
            if let Some(v) = palette_value(line) {
                chosen = Some(v.to_string());
            }
        }
        out.push(line.to_string());
    }
    if chosen.is_none() {
        out.insert(0, "palette = \"aspire\"".to_string());
    }
    cx.status("starship", chosen.as_deref().filter(|c| *c != "aspire").map(|c| serde_json::json!({ "palette": c })))?;
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    out.extend([String::new(), format!("# ASPIRE: пишет {WHO} по палитре шелла"), "[palettes.aspire]".to_string()]); // i18n-ok
    out.extend(pal.iter().map(|(k, v)| format!("{k} = {v:?}")));
    let new = out.join("\n") + "\n";
    if new != text {
        write(&conf, &new)?;
    }
    Ok(())
}

const STARSHIP_DEFAULT: &str = "palette = \"aspire\"\n\n[character]\nsuccess_symbol = \"[❯](bold accent)\"\nerror_symbol = \"[❯](bold accent)\"\n";

fn starship_palette(p: &P) -> Vec<(String, String)> {
    let a = ansi(p);
    let rows = [
        ("black", a_get(&a, "color0")),
        ("red", a_get(&a, "color1")),
        ("green", a_get(&a, "color2")),
        ("yellow", a_get(&a, "color3")),
        ("blue", a_get(&a, "color4")),
        ("purple", a_get(&a, "color5")),
        ("cyan", a_get(&a, "color6")),
        ("white", a_get(&a, "color7")),
        ("bright-black", a_get(&a, "color8")),
        ("bright-red", a_get(&a, "color9")),
        ("bright-green", a_get(&a, "color10")),
        ("bright-yellow", a_get(&a, "color11")),
        ("bright-blue", a_get(&a, "color12")),
        ("bright-purple", a_get(&a, "color13")),
        ("bright-cyan", a_get(&a, "color14")),
        ("bright-white", a_get(&a, "color15")),
        ("accent", p.g("accent")),
        ("accent_deep", p.g("deep")),
        ("accent_bright", p.g("bright")),
        ("text", p.g("text")),
        ("text_dim", p.g("textDim")),
        ("text_faint", p.g("textFaint")),
        ("bg", p.g("bg")),
        ("panel", p.g("panel")),
    ];
    rows.into_iter().map(|(key, value)| (key.to_string(), value.to_string())).collect()
}

// ── btop ────────────────────────────────────────────────────────────────────
/// тема btop в палитре: графики от тусклого к яркому акценту, рамки — как у панелей
pub fn btop(cx: &Cx, p: &P) -> Res {
    if !cx.on("btop") {
        return Ok(());
    }
    let (acc, deep, bright, border) = (p.g("accent"), p.g("deep"), p.g("bright"), p.g("border"));
    let m1 = mix(p.g("textFaint"), acc, 0.5);
    let m2 = mix(deep, p.g("textDim"), 0.5);
    let m3 = mix(acc, p.g("text"), 0.3);
    let th: Vec<(&str, &str)> = vec![("main_bg", p.g("bg")), ("main_fg", p.g("text")), ("title", p.g("text")), ("hi_fg", bright), ("selected_bg", deep), ("selected_fg", "#ffffff"), ("inactive_fg", p.g("textFaint")), ("graph_text", p.g("textDim")), ("meter_bg", p.g("surfaceHi")), ("proc_misc", acc), ("cpu_box", border), ("mem_box", border), ("net_box", border), ("proc_box", border), ("div_line", border), ("temp_start", &m1), ("temp_mid", acc), ("temp_end", bright), ("cpu_start", deep), ("cpu_mid", acc), ("cpu_end", bright), ("free_start", border), ("free_mid", deep), ("free_end", acc), ("cached_start", border), ("cached_mid", &m2), ("cached_end", p.g("textDim")), ("available_start", border), ("available_mid", deep), ("available_end", acc), ("used_start", deep), ("used_mid", acc), ("used_end", bright), ("download_start", border), ("download_mid", deep), ("download_end", acc), ("upload_start", border), ("upload_mid", &m3), ("upload_end", p.g("text")), ("process_start", deep), ("process_mid", acc), ("process_end", bright)];
    let body: String = th.iter().map(|(k, v)| format!("theme[{k}]=\"{v}\"\n")).collect();
    write(&cx.cfg.join("btop/themes/aspire.theme"), &format!("# ASPIRE: пишет {WHO} по палитре шелла\n{body}"))?; // i18n-ok
    let conf = cx.cfg.join("btop/btop.conf");
    if conf.exists() {
        let t = std::fs::read_to_string(&conf)?;
        let is_key = |l: &str| l.strip_prefix("color_theme").is_some_and(|r| r.trim_start().starts_with('='));
        let t = if t.split('\n').any(is_key) { set_lines(&t, is_key, "color_theme = \"aspire\"") } else { t + "\ncolor_theme = \"aspire\"\n" };
        write(&conf, &t)
    } else {
        write(&conf, "#? Config file for btop (ASPIRE: only the theme is set, btop fills the rest)\ncolor_theme = \"aspire\"\ntheme_background = false\n")
    }
}

// ── Firefox, LibreWolf, Floorp, Zen ─────────────────────────────────────────
/// профили из profiles.ini (бывают и вне папки браузера, IsRelative=0) и просто папки с prefs.js
pub fn firefox_profiles(cx: &Cx) -> Vec<PathBuf> {
    let mut roots = vec![cx.home.join(".mozilla/firefox"), cx.home.join(".librewolf"), cx.cfg.join("librewolf/librewolf"), cx.home.join(".floorp"), cx.home.join(".zen"), cx.cfg.join("zen"), cx.cfg.join("mozilla/firefox")];
    // Tor Browser (torbrowser-launcher): профиль внутри скачанного браузера
    if let Ok(rd) = std::fs::read_dir(cx.data.join("torbrowser/tbb")) {
        let mut tor: Vec<PathBuf> = rd.flatten().map(|e| e.path().join("tor-browser/Browser/TorBrowser/Data/Browser")).filter(|p| p.exists()).collect();
        tor.sort();
        roots.extend(tor);
    }
    let mut out: Vec<PathBuf> = vec![];
    for r in roots.iter().filter(|r| r.is_dir()) {
        let mut cands: Vec<PathBuf> = std::fs::read_dir(r).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
        let ini = r.join("profiles.ini");
        if ini.exists() {
            let (mut rel, mut path) = ("1".to_string(), None::<String>);
            let text = read_lossy(&ini).unwrap_or_default();
            for line in lines_of(&text).into_iter().chain(["["]) {
                let line = line.trim();
                if line.starts_with('[') {
                    if let Some(p) = path.take() {
                        cands.push(if rel == "1" { r.join(p) } else { PathBuf::from(p) });
                    }
                    rel = "1".to_string();
                } else if let Some(v) = line.strip_prefix("IsRelative=") {
                    rel = v.to_string();
                } else if let Some(v) = line.strip_prefix("Path=") {
                    path = Some(v.to_string());
                }
            }
        }
        for d in cands {
            let real = real_path(&d);
            if d.join("prefs.js").exists() && !out.iter().any(|o| real_path(o) == real) {
                out.push(d);
            }
        }
    }
    out
}

/// только меню браузера: квадратные, в палитре. Тему, панели и вкладки не трогаем; пиксельный шрифт
/// в интерфейсе — по желанию (browserFont)
pub fn firefox(cx: &Cx, p: &P) -> Res {
    if !cx.on("firefox") {
        return Ok(());
    }
    let menus = cx.st.get("browserMenus").is_none() || truthy(cx.st.get("browserMenus"));
    let font = truthy(cx.st.get("browserFont"));
    let px = cx.font_px();
    let edge = mix(p.g("border"), p.g("accent"), 0.5);
    let shadow = if p.light() { "#00000038" } else { "#000000b4" };
    let ev = |e: &str| match e {
        "edge" => edge.clone(),
        "shadow" => shadow.to_string(),
        "UI_FONT" => UI_FONT.to_string(),
        "px" => px.to_string(),
        "px + 8" => (px + 8).to_string(),
        _ => String::new(),
    };
    let mut css = String::new();
    if menus {
        css += &pyf(FF_MENUS, p, &ev);
    }
    if font {
        if css.is_empty() {
            css = format!("/* ASPIRE: written by {WHO} (settings → fonts → browser). Delete the file to drop it. */\n");
        }
        css += &pyf(FF_FONT, p, &ev);
    }
    let zen_root = real_path(&cx.cfg.join("zen"));
    for prof in firefox_profiles(cx) {
        let zen = real_path(&prof).starts_with(&zen_root);
        // Zen: además de los menús, chrome translúcido (el blur lo pone MangoWM detrás de la ventana).
        let css = if zen { css.clone() + &pyf(ZEN_GLASS, p, &ev) } else { css.clone() };
        let f = prof.join("chrome/userChrome.css");
        // свой userChrome.css пользователя не трогаем
        if f.exists() {
            let cur = read_lossy(&f)?;
            if !cur.starts_with("/* ASPIRE:") && !cur.starts_with("/* YAMI:") {
                continue;
            }
        }
        if css.is_empty() {
            if f.exists() {
                std::fs::remove_file(&f)?;
            }
            continue;
        }
        write(&f, &css)?;
        let uj = prof.join("user.js");
        let t = if uj.exists() { std::fs::read_to_string(&uj)? } else { String::new() };
        let mut add = String::new();
        if !t.contains("toolkit.legacyUserProfileCustomizations.stylesheets") {
            add += "// aspire: lets the browser read chrome/userChrome.css\nuser_pref(\"toolkit.legacyUserProfileCustomizations.stylesheets\", true);\n";
        }
        // Zen: deja que la ventana sea translúcida (MangoWM difumina detrás).
        if zen && !t.contains("browser.tabs.allow_transparent_browser") {
            add += "// aspire: translucent browser window (MangoWM blurs behind it)\nuser_pref(\"browser.tabs.allow_transparent_browser\", true);\n";
        }
        if !add.is_empty() {
            write(&uj, &format!("{t}{add}"))?;
        }
    }
    Ok(())
}

// ── fastfetch ───────────────────────────────────────────────────────────────
enum J {
    S(String),
    I(i64),
    O(Vec<(&'static str, J)>),
    A(Vec<J>),
}

fn s(v: impl Into<String>) -> J {
    J::S(v.into())
}

fn jstr(t: &str) -> String {
    serde_json::to_string(t).unwrap_or_default()
}

/// JSON с порядком ключей как написан (fastfetch читают и глазами)
fn jdump(j: &J, depth: usize, out: &mut String) {
    let pad = |n: usize| "  ".repeat(n);
    match j {
        J::S(t) => out.push_str(&jstr(t)),
        J::I(n) => out.push_str(&n.to_string()),
        J::O(o) if o.is_empty() => out.push_str("{}"),
        J::A(a) if a.is_empty() => out.push_str("[]"),
        J::O(o) => {
            out.push_str("{\n");
            for (i, (k, v)) in o.iter().enumerate() {
                out.push_str(&format!("{}{}: ", pad(depth + 1), jstr(k)));
                jdump(v, depth + 1, out);
                out.push_str(if i + 1 < o.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push('}');
        }
        J::A(a) => {
            out.push_str("[\n");
            for (i, v) in a.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                jdump(v, depth + 1, out);
                out.push_str(if i + 1 < a.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push(']');
        }
    }
}

fn missing(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

fn fastfetch_header() -> String {
    format!("// ASPIRE: пишет {WHO} по палитре шелла") // i18n-ok
}

fn fastfetch_owned(data: &[u8]) -> bool {
    let line = data.split(|&b| b == b'\n').next().unwrap_or_default();
    let first = line.strip_suffix(b"\r").unwrap_or(line);
    first == fastfetch_header().as_bytes() || first.starts_with("// YAMI: пишет ".as_bytes()) || first.starts_with("// ASPIRE: пишет ".as_bytes()) // i18n-ok
}

fn fastfetch_managed(path: &Path) -> bool {
    aspire_px::paths::read_capped_nofollow(path, MAX_APP_CONFIG).is_some_and(|data| fastfetch_owned(&data))
}

pub fn fastfetch(cx: &Cx, p: &P) -> Res {
    let dir = cx.cfg.join("fastfetch");
    let main = dir.join("config.jsonc");
    let managed = fastfetch_managed(&main);
    if !cx.on("fastfetch") {
        if managed {
            std::fs::remove_file(&main)?;
        }
        return cx.status("fastfetch", None);
    }
    let target = dir.join("aspire.jsonc");
    if !missing(&target) && !fastfetch_managed(&target) {
        return Err(std::io::Error::other("fastfetch/aspire.jsonc belongs to the user"));
    }
    let icon = dir.join("aspire-retro-icon.txt");
    let sea = dir.join("sea.gif");
    // el perfil compacto (config.jsonc) lleva siempre el icono retro de aspire;
    // el perfil hardware (aspire.jsonc) lleva siempre el logo sea.gif.
    let compact = fastfetch_config(p, &icon, false);
    let full_body = fastfetch_config(p, &sea, true);
    crate::config::write_atomic(&icon, &crate::recolor_art::aspire_retro_icon(p))?;
    crate::config::write_atomic(&target, &full_body)?;
    let legacy = dir.join("yami.jsonc");
    if fastfetch_managed(&legacy) {
        let _ = std::fs::remove_file(&legacy);
    }
    let own = !managed && !missing(&main);
    if !own {
        crate::config::write_atomic(&main, &compact)?;
    }
    cx.status("fastfetch", own.then(|| serde_json::json!({ "file": cx.tilde(&target) })))
}

pub fn fastfetch_preview(cx: &Cx, p: &P) -> Res {
    if !cx.on("fastfetch") {
        return Err(std::io::Error::other("the Aspire Fastfetch profile is disabled"));
    }
    let dir = aspire_px::paths::private_tmp("fastfetch")?;
    let result = (|| {
        let icon = dir.join("aspire-retro-icon.txt");
        let profile = dir.join("aspire.jsonc");
        crate::config::write_atomic(&icon, &crate::recolor_art::aspire_retro_icon(p))?;
        crate::config::write_atomic(&profile, &fastfetch_config(p, &icon, truthy(cx.st.get("fetchFull"))))?;
        if std::process::Command::new("fastfetch").arg("--config").arg(profile).status()?.success() {
            Ok(())
        } else {
            Err(std::io::Error::other("Fastfetch exited unsuccessfully"))
        }
    })();
    let _ = std::fs::remove_dir_all(dir);
    result
}

fn fastfetch_gradient(p: &P, count: usize) -> String {
    let stops = [p.g("deep"), p.g("accent"), p.g("bright"), p.g("warn"), p.g("text")];
    let mut out = String::new();
    for i in 0..count {
        let at = i as f64 / (count.saturating_sub(1).max(1)) as f64 * (stops.len() - 1) as f64;
        let lo = (at.floor() as usize).min(stops.len() - 2);
        let color = mix(stops[lo], stops[lo + 1], at - lo as f64);
        let (r, g, b) = rgb(&color);
        out.push_str(&format!("\u{1b}[48;2;{r};{g};{b}m  "));
    }
    out + "\u{1b}[0m"
}

fn fastfetch_config(p: &P, icon_path: &Path, full: bool) -> String {
    let e = |h: &str| {
        let (r, g, b) = rgb(h);
        format!("38;2;{r};{g};{b}")
    };
    let esc = |h: &str| format!("\u{1b}[{}m", e(h));
    let (a, d, t) = (p.g("accent"), p.g("border"), p.g("text"));
    let width = if full { 76 } else { 50 };
    let value_width = if full { 58 } else { 32 };
    let box_top = |label: &str| {
        let title = format!(" {label} ");
        let remaining = width - 2 - title.chars().count();
        format!("{}┌{}{}{}┐", esc(d), "─".repeat(remaining / 2), title, "─".repeat(remaining - remaining / 2))
    };
    let box_bottom = format!("{}└{}┘", esc(d), "─".repeat(width - 2));
    let section = |label: &str| format!("{}│ {} {}│", esc(d), label, "─".repeat(width.saturating_sub(label.chars().count() + 4)));
    let module = |typ: &'static str, key: String, extra: Vec<(&'static str, J)>| {
        let mut o = vec![("type", s(typ)), ("key", s(key))];
        o.extend(extra);
        J::O(o)
    };
    let row = |typ: &'static str, label: &str, value: Option<String>| {
        let mut extra = Vec::new();
        if let Some(value) = value {
            extra.push(("format", s(value)));
        }
        module(typ, format!("│ {label}"), extra)
    };
    let field = |name: &str| format!("{{{name}>{value_width}}}  {}│", esc(d));
    let custom = |v: String| J::O(vec![("type", s("custom")), ("format", J::S(v))]);
    let header = format!("{}ASPIRE {}// {}{}\u{1b}[0m", esc(a), esc(p.g("textDim")), esc(p.g("bright")), crate::mango::NAME);
    let mut mods = vec![custom(header), custom(fastfetch_gradient(p, if full { 26 } else { 20 })), custom(box_top("SYSTEM"))];
    mods.push(row("os", "OS", Some(field("pretty-name"))));
    mods.push(row("wm", "WM", Some(field("pretty-name"))));
    mods.push(row("shell", "Shell", Some(field("pretty-name"))));
    mods.push(row("terminal", "Terminal", Some(field("pretty-name"))));
    let uptime = format!("{{days>3}}d {{hours>2}}h {{minutes>2}}m{}  {}│", " ".repeat(value_width - 12), esc(d));
    let mem_size_width = if full { 14 } else { 8 };
    let mem_used = 16 + mem_size_width * 2;
    let memory = format!("{{percentage-bar}} {{used>{mem_size_width}}} / {{total>{mem_size_width}}}{}  {}│", " ".repeat(value_width - mem_used), esc(d));
    mods.push(row("uptime", "Uptime", Some(uptime)));
    mods.push(row("memory", "Memory", Some(memory)));
    if full {
        mods.push(row("title", "Host", Some(format!("{{user-name>20}}@{{host-name>37}}  {}│", esc(d)))));
        mods.push(row("kernel", "Kernel", Some(field("release"))));
        mods.push(custom(section("HARDWARE")));
        mods.push(row("host", "Model", Some(format!("{{name>45}} ({{version>10}})  {}│", esc(d)))));
        mods.push(row("board", "Board", Some(format!("{{vendor>12}} {{name>28}} ({{version>14}})  {}│", esc(d)))));
        mods.push(row("bios", "BIOS", Some(format!("{{vendor>19}} {{version>22}} {{date>15}}  {}│", esc(d)))));
        mods.push(row("chassis", "Chassis", Some(format!("{{type>21}} {{vendor>18}} {{version>17}}  {}│", esc(d)))));
        mods.push(row("cpu", "CPU", Some(format!("{{name>40}} x{{cores-logical>3}} @ {{freq-max>10}}  {}│", esc(d)))));
        let cpu_cache = format!("{{level>4}}: {{sum>{}}}  {}│", value_width - 6, esc(d));
        mods.push(row("cpuCache", "CPU cache", Some(cpu_cache)));
        let cpu_usage = format!("{{avg-bar}} {{avg>3}}{}  {}│", " ".repeat(value_width - 16), esc(d));
        mods.push(row("cpuUsage", "CPU load", Some(cpu_usage)));
        mods.push(row("gpu", "GPU", Some(field("name"))));
        mods.push(row("npu", "NPU", Some(field("name"))));
        mods.push(row("physicalMemory", "RAM modules", Some(format!("{{size>10}} {{type>8}} @ {{running-speed>5}} MT/s {{vendor>17}}{}  {}│", " ".repeat(8), esc(d)))));
        let swap = format!("{{percentage-bar}} {{used>14}} / {{total>14}}{}  {}│", " ".repeat(value_width - 44), esc(d));
        mods.push(row("swap", "Swap", Some(swap)));
        mods.push(custom(section("STORAGE · DISPLAY · DEVICES")));
        mods.push(row("physicalDisk", "Physical disks", Some(format!("{{name>29}} {{size>10}} {{physical-type>8}} {{interconnect>8}}  {}│", esc(d)))));
        mods.push(row("disk", "Filesystems", Some(format!("{{mountpoint>10}} {{size-percentage-bar}} {{size-used>10}} / {{size-total>10}} {{filesystem>10}}  {}│", esc(d)))));
        mods.push(row("display", "Displays", Some(format!("{{name>17}} {{type>8}} {{width>5}}x{{height>5}} {{refresh-rate>8}} Hz{}  {}│", " ".repeat(8), esc(d)))));
        mods.push(row("battery", "Battery", Some(format!("{{model-name>14}} {{capacity-bar}} {{capacity>3}} {{status>12}}{}  {}│", " ".repeat(value_width - 44), esc(d)))));
        mods.push(row("powerAdapter", "Power adapter", Some(format!("{{name>22}} {{watts>8}}W {{manufacturer>17}}{}  {}│", " ".repeat(8), esc(d)))));
        mods.push(row("sound", "Audio", Some(format!("{{name>30}} {{volume-percentage-bar}} {{volume-percentage>3}}{}  {}│", " ".repeat(value_width - 47), esc(d)))));
        mods.push(row("camera", "Camera", Some(format!("{{name>32}} {{width>5}}x{{height>5}} {{colorspace>5}}{}  {}│", " ".repeat(8), esc(d)))));
        mods.push(row("codec", "Video codecs", Some(format!("{{gpu>24}} {{direction>9}} {{types>15}}{}  {}│", " ".repeat(8), esc(d)))));
        mods.push(row("bluetoothRadio", "Bluetooth", Some(format!("{{name>24}} BT {{version>6}} {{vendor>14}}{}  {}│", " ".repeat(9), esc(d)))));
        mods.push(row("keyboard", "Keyboards", Some(field("name"))));
        mods.push(row("mouse", "Mice", Some(field("name"))));
        mods.push(row("gamepad", "Gamepads", Some(format!("{{name>30}} {{battery-percentage-bar}} {{battery-percentage>3}}{}  {}│", " ".repeat(value_width - 47), esc(d)))));
        mods.push(row("tpm", "TPM", Some(format!("{{version>20}} {{description>30}}{}  {}│", " ".repeat(7), esc(d)))));
        mods.push(custom(section("GRAPHICS APIS · SOFTWARE")));
        mods.push(row("opengl", "OpenGL", Some(format!("{{version>16}} {{renderer>32}}{}  {}│", " ".repeat(9), esc(d)))));
        mods.push(row("vulkan", "Vulkan", Some(format!("{{driver>20}} {{api-version>12}} {{conformance-version>15}}{}  {}│", " ".repeat(9), esc(d)))));
        mods.push(row("packages", "Packages", Some(field("all"))));
        mods.push(row("processes", "Processes", Some(format!("{{result>6}} processes / {{threads>6}} threads{}  {}│", " ".repeat(value_width - 33), esc(d)))));
        mods.push(row("initSystem", "Init", Some(format!("{{name>16}} {{version>33}}{}  {}│", " ".repeat(8), esc(d)))));
        mods.push(custom(box_bottom.clone()));
        mods.push(custom(fastfetch_gradient(p, 20)));
    }
    if !full {
        mods.push(custom(box_bottom));
    }
    let logo = if full {
        J::O(vec![
            ("type", s("auto")),
            ("source", s(icon_path.display().to_string())),
            ("padding", J::O(vec![("top", J::I(0)), ("left", J::I(1)), ("right", J::I(2))])),
        ])
    } else {
        J::O(vec![
            ("type", s("file-raw")),
            ("source", s(icon_path.display().to_string())),
            ("padding", J::O(vec![("top", J::I(0)), ("left", J::I(1)), ("right", J::I(2))])),
        ])
    };
    let conf = J::O(vec![
        ("$schema", s("https://github.com/fastfetch-cli/fastfetch/raw/dev/doc/json_schema.json")),
        ("logo", logo),
        (
            "display",
            J::O(vec![
                ("separator", s("  ")),
                ("color", J::O(vec![("keys", J::S(e(a))), ("title", J::S(e(p.g("bright")))), ("output", J::S(e(t))), ("separator", J::S(e(d)))])),
                ("key", J::O(vec![("width", J::I(13))])),
                ("bar", J::O(vec![("char", J::O(vec![("elapsed", s("■")), ("total", s("·"))])), ("width", J::I(12)), ("border", J::O(vec![("left", s("")), ("right", s(""))]))])),
                ("percent", J::O(vec![("type", J::I(3)), ("color", J::O(vec![("green", J::S(e(p.g("ok")))), ("yellow", J::S(e(p.g("warn")))), ("red", J::S(e(p.g("bright"))))]))])),
            ]),
        ),
        ("modules", J::A(mods)),
    ]);
    let mut body = format!("{}\n", fastfetch_header());
    jdump(&conf, 0, &mut body);
    body.push('\n');
    body
}

#[cfg(test)]
mod terminal_tests {
    use super::*;

    #[test]
    fn kitty_palette_keeps_the_users_typography_and_layout() {
        let profile = kitty_profile(false);
        assert!(profile.lines().any(|l| l == "include aspire-colors.conf"));
        assert!(!profile.contains("font_family"));
        assert!(!profile.contains("font_size"));
        assert!(!profile.contains("aspire-font.conf"));
        assert!(!profile.contains("background_opacity"));
        let pixel = kitty_profile(true);
        assert!(!pixel.contains("font_family"));
        assert!(!pixel.contains("font_size"));
        assert!(!pixel.contains("aspire-font.conf"));
    }

    #[test]
    fn new_starship_config_uses_the_shell_accent_for_its_prompt_symbols() {
        assert!(STARSHIP_DEFAULT.contains("palette = \"aspire\""));
        assert!(STARSHIP_DEFAULT.contains("success_symbol = \"[❯](bold accent)\""));
        assert!(STARSHIP_DEFAULT.contains("error_symbol = \"[❯](bold accent)\""));
    }

    #[test]
    fn kitty_migrates_only_its_marked_yami_include() {
        let original = format!("include theme.conf\n{LEGACY_KITTY_MARK}\n{LEGACY_KITTY_INCLUDE}\n");
        assert_eq!(rewrite_kitty_includes(&original, true, false), format!("include theme.conf\n{KITTY_MARK}\n{KITTY_INCLUDE}\n"));
    }

    #[test]
    fn kitty_detach_preserves_unmanaged_includes() {
        let original = format!("include theme.conf\n{LEGACY_KITTY_INCLUDE}\n{KITTY_MARK}\n{KITTY_INCLUDE}\ninclude custom.conf\n");
        assert_eq!(rewrite_kitty_includes(&original, false, false), format!("include theme.conf\n{LEGACY_KITTY_INCLUDE}\ninclude custom.conf\n"));
        assert_eq!(rewrite_kitty_includes(&format!("{KITTY_INCLUDE}\n"), false, true), "");
    }

    #[test]
    fn kitty_loads_colors_without_overwriting_a_custom_aspire_profile() {
        let original = format!("{KITTY_MARK}\n{KITTY_INCLUDE}\n");
        let active = rewrite_kitty_colors_include(&original, true);
        assert!(active.contains(&format!("{KITTY_INCLUDE}\n")));
        assert!(active.contains(&format!("{KITTY_COLORS_MARK}\n{KITTY_COLORS_INCLUDE}\n")));
        assert_eq!(rewrite_kitty_colors_include(&active, false), original);
    }

    #[test]
    fn kitty_colors_include_preserves_a_user_owned_import() {
        let original = format!("{KITTY_COLORS_INCLUDE}\n");
        assert_eq!(rewrite_kitty_colors_include(&original, true), original);
        assert_eq!(rewrite_kitty_colors_include(&original, false), original);
    }

    #[test]
    fn kitty_detects_a_user_profile_that_does_not_import_the_palette() {
        assert!(!kitty_profile_loads_palette("include aspire.conf\n", "background_opacity 0.9\n"));
        assert!(kitty_profile_loads_palette("include aspire.conf\n", "include aspire-colors.conf\n"));
    }

    #[test]
    fn kitty_selected_by_default_attaches_a_missing_profile() {
        assert!(kitty_should_attach(false, false, true, false));
        assert!(kitty_should_attach(false, true, false, false));
        assert!(!kitty_should_attach(false, true, false, true));
        assert!(!kitty_should_attach(false, false, false, false));
    }

    #[test]
    fn fastfetch_owns_only_its_generated_header() {
        let generated = format!("{}\n{{}}\n", fastfetch_header());
        assert!(fastfetch_owned(generated.as_bytes()));
        assert!(!fastfetch_owned(b"// YAMI colors, my own settings\n{}\n"));
        assert!(!fastfetch_owned(b"{}\n"));
    }

    #[test]
    fn alacritty_theme_import_merges_and_restores_the_original_array() {
        let original = "[general]\nimport = [\"~/.config/alacritty/colors.toml\"]\n\n[font]\nsize = 11\n";
        let active = rewrite_alacritty_import(original, true, "~/.config/alacritty/aspire-shell.toml").unwrap();
        assert!(active.contains("colors.toml"));
        assert!(active.contains("aspire-shell.toml"));
        assert!(active.contains(ALACRITTY_IMPORT_MARK));
        assert_eq!(rewrite_alacritty_import(&active, false, "~/.config/alacritty/aspire-shell.toml").unwrap(), original);
    }

    #[test]
    fn alacritty_adds_and_removes_its_import_without_a_general_section() {
        let original = "[font]\nsize = 11\n";
        let active = rewrite_alacritty_import(original, true, "~/.config/alacritty/aspire-shell.toml").unwrap();
        assert!(active.contains("[general]"));
        assert!(active.contains("aspire-shell.toml"));
        assert_eq!(rewrite_alacritty_import(&active, false, "~/.config/alacritty/aspire-shell.toml").unwrap(), original);
    }

    #[test]
    fn ghostty_theme_override_restores_the_users_previous_theme() {
        let original = "font-size = 11\ntheme = aspire\n";
        let active = rewrite_ghostty_theme(original, true).unwrap();
        assert!(active.contains("theme = \"aspire-shell\""));
        assert_eq!(rewrite_ghostty_theme(&active, false).unwrap(), original);
        let empty = rewrite_ghostty_theme("font-size = 11\n", true).unwrap();
        assert_eq!(rewrite_ghostty_theme(&empty, false).unwrap(), "font-size = 11\n");
    }

    #[test]
    fn default_fastfetch_config_uses_retro_icon() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../../config/fastfetch/config.jsonc")).unwrap();
        assert_eq!(config["logo"]["type"], "file-raw");
        assert!(config["logo"]["source"].as_str().unwrap().contains("aspire-retro-icon.txt"));
        assert!(config.to_string().contains("ASPIRE // MangoWM"));
    }

    #[test]
    fn fastfetch_compact_and_hardware_profiles_use_the_requested_layouts() {
        let p = crate::recolor_math::derive("#b35072", 1.0, false);
        let icon = Path::new("/tmp/aspire-retro-icon.txt");
        let parse = |text: String| serde_json::from_str::<serde_json::Value>(text.lines().skip(1).collect::<Vec<_>>().join("\n").as_str()).unwrap();
        let compact = parse(fastfetch_config(&p, icon, false));
        assert_eq!(compact["logo"]["type"], "file-raw");
        assert!(compact["logo"]["source"].as_str().unwrap().contains("aspire-retro-icon.txt"));
        assert!(!compact.to_string().contains("aspire-logo.txt"));
        assert!(compact.to_string().contains("ASPIRE"));
        assert!(!compact.to_string().contains("HARDWARE"));
        let full = parse(fastfetch_config(&p, icon, true));
        assert_eq!(full["logo"]["type"], "auto");
        for module in ["board", "bios", "cpu", "cpuCache", "gpu", "physicalMemory", "physicalDisk", "display", "battery", "keyboard", "tpm", "vulkan"] {
            assert!(full["modules"].as_array().unwrap().iter().any(|entry| entry["type"] == module), "missing {module}");
        }
        assert!(full.to_string().contains("level>4"));
        assert!(full.to_string().contains("sum>"));
    }
}

// ── MangoHud ────────────────────────────────────────────────────────────────
const MANGO_MARKS: [&str; 2] = ["# aspire: written by aspire-shell recolor", "# aspire: written by tools/theme.py"];

/// ~/.config/MangoHud/MangoHud.conf в цветах палитры, шрифт Tiny5 по сетке; свой конфиг не трогаем
pub fn mangohud(cx: &Cx, p: &P) -> Res {
    if !cx.on("mangohud") {
        return Ok(());
    }
    let path = cx.cfg.join("MangoHud/MangoHud.conf");
    if path.exists() {
        let t = read_lossy(&path)?;
        if !MANGO_MARKS.iter().any(|m| t.starts_with(m)) {
            return Ok(());
        }
    }
    // без MangoHud конфиг ему не нужен: папку в ~/.config не заводим
    if !path.exists() && !path.parent().is_some_and(Path::is_dir) && !which("mangohud") {
        return Ok(());
    }
    let h = |k: &str| p.g(k).trim_start_matches('#').to_string();
    let font = [cx.data.join("fonts/aspire-shell/Tiny5.ttf"), cx.data.join("fonts/yami/Tiny5.ttf"), cx.data.join("fonts/Tiny5.ttf")].into_iter().find(|f| f.exists());
    let mut lines: Vec<String> = vec![format!("{} (shell palette; delete this line to keep your own edits)", MANGO_MARKS[0]), "legacy_layout=false".into(), "horizontal".into(), "hud_compact".into(), "round_corners=0".into(), "background_alpha=0.7".into(), format!("background_color={}", h("bg")), format!("text_color={}", h("text")), format!("gpu_color={}", h("accent")), format!("cpu_color={}", h("bright")), format!("vram_color={}", h("deep")), format!("ram_color={}", h("deep")), format!("frametime_color={}", h("accent")), "fps_color_change".into(), format!("fps_color={},{},{}", h("warn"), h("bright"), h("ok")), "fps_value=30,60".into(), "fps".into(), "frametime".into(), "gpu_stats".into(), "cpu_stats".into(), "vram".into(), "ram".into(), "frame_timing".into(), "position=top-left".into(), "toggle_hud=Shift_R+F12".into(), "font_size=16".into()];
    if let Some(f) = font {
        lines.push(format!("font_file={}", f.display()));
    }
    write(&path, &(lines.join("\n") + "\n"))
}

// ── conjunto de iconos ───────────────────────────────────────────────────────────
/// набор, выбранный в шелле (iconTheme): GTK (settings.ini, gsettings) и Qt (qt6ct, kdeglobals) — те,
/// что перекрашиваются. Пусто — набор системы не трогаем
pub fn icons(cx: &Cx, _p: &P) -> Res {
    let name = cx.s("iconTheme").to_string();
    if cx.icon_dir(&name, false).is_none() {
        return Ok(());
    }
    if cx.on("gtk") {
        for v in gtk_dirs() {
            let ini = cx.cfg.join(format!("gtk-{v}/settings.ini"));
            if ini.exists() {
                ini_set(&ini, "gtk-icon-theme-name", &name, "[Settings]")?;
            }
        }
        if which("gsettings") {
            gs_set("icon-theme", &name);
        }
    }
    if cx.on("qt") {
        let qt = cx.cfg.join("qt6ct/qt6ct.conf");
        if qt.exists() {
            ini_set(&qt, "icon_theme", &name, "[Appearance]")?;
        }
        ini_section_set(&cx.cfg.join("kdeglobals"), "[Icons]", "Theme", &name)?;
    }
    Ok(())
}

// ── revertir recolorización (`aspire-shell recolor --revert`) y captura de gsettings ───────

const GS_KEYS: [&str; 9] = ["gtk-theme", "color-scheme", "font-name", "document-font-name", "monospace-font-name", "icon-theme", "cursor-theme", "cursor-size", "accent-color"];

fn write_keep_link(path: &Path, text: &str) -> Res {
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        std::fs::write(path, text)
    } else {
        write(path, text)
    }
}

/// сохранить текущие gsettings до первого перекрашивания (один раз, если снимка ещё нет)
pub fn save_gsettings(cx: &Cx) -> Res {
    let dst = cx.state.join("gsettings.orig");
    if dst.exists() || !which("gsettings") {
        return Ok(());
    }
    let mut lines = Vec::new();
    for k in GS_KEYS {
        if let Some(v) = output_of(&["gsettings", "get", "org.gnome.desktop.interface", k]) {
            let v = v.trim();
            if !v.is_empty() {
                lines.push(format!("{k}={v}"));
            }
        }
    }
    if !lines.is_empty() {
        write(&dst, &(lines.join("\n") + "\n"))?;
    }
    Ok(())
}

fn revert_gsettings(cx: &Cx) {
    if !which("gsettings") {
        return;
    }
    let orig = cx.state.join("gsettings.orig");
    if let Ok(text) = std::fs::read_to_string(&orig) {
        for l in text.lines() {
            if let Some((k, v)) = l.split_once('=') {
                if GS_KEYS.contains(&k) && !v.is_empty() {
                    let clean = v.trim().trim_matches('\'');
                    gs_set(k, clean);
                }
            }
        }
        let _ = std::fs::remove_file(&orig);
        return;
    }
    // снимка нет (старая установка): сбрасываем только ключи, в которых сейчас стоят значения aspire
    let get = |k: &str| output_of(&["gsettings", "get", "org.gnome.desktop.interface", k]).map(|s| s.trim().trim_matches('\'').to_string()).unwrap_or_default();
    let reset = |k: &str| quiet(&["gsettings", "reset", "org.gnome.desktop.interface", k]);
    let gt = get("gtk-theme");
    let was_our_gtk = gt == "adw-gtk3" || gt == "adw-gtk3-dark";
    if was_our_gtk {
        reset("gtk-theme");
        reset("color-scheme");
        reset("accent-color");
    }
    if get("font-name").starts_with("Tiny5") {
        reset("font-name");
    }
    if get("document-font-name").starts_with("Tiny5") {
        reset("document-font-name");
    }
    let mono = get("monospace-font-name");
    if mono.starts_with("Monocraft") || mono.starts_with("Terminess Nerd Font Mono") {
        reset("monospace-font-name");
    }
    let cur = get("cursor-theme");
    if cur.starts_with("aspire-") {
        reset("cursor-theme");
        reset("cursor-size");
    }
}

fn revert_cava(text: &str) -> String {
    let yami_keys = ["background", "gradient", "gradient_count", "gradient_color_1", "gradient_color_2", "gradient_color_3", "gradient_color_4", "gradient_color_5", "gradient_color_6", "gradient_color_7", "gradient_color_8"];
    let has_mark = text.contains("; aspire: off, the palette gradient of this section wins");
    let mut out: Vec<String> = vec![];
    let mut in_color = false;
    for line in lines_of(text) {
        if let Some(h) = head_word(line) {
            in_color = h == "color";
            out.push(line.to_string());
            continue;
        }
        if in_color {
            if let Some(rest) = line.strip_prefix("; ").and_then(|r| r.strip_suffix("  ; aspire: off, the palette gradient of this section wins")) {
                out.push(rest.to_string());
                continue;
            }
            if has_mark && key_word(line).is_some_and(|k| yami_keys.contains(&k)) {
                continue;
            }
        }
        out.push(line.to_string());
    }
    out.join("\n") + "\n"
}

fn revert_starship(text: &str) -> String {
    let mut out: Vec<String> = vec![];
    let mut skip = false;
    let mut seen_table = false;
    for line in lines_of(text) {
        if line.starts_with("# ASPIRE: пишет ") || line.starts_with("# ASPIRE: written by ") || line.starts_with("# YAMI: пишет ") || line.starts_with("# YAMI: written by ") { // i18n-ok
            continue;
        }
        if let Some(h) = table_name(line) {
            seen_table = true;
            skip = h.trim() == "palettes.aspire";
            if skip {
                continue;
            }
        }
        if skip {
            continue;
        }
        if !seen_table && palette_value(line) == Some("aspire") {
            continue;
        }
        out.push(line.to_string());
    }
    while out.last().is_some_and(|l| l.trim().is_empty()) {
        out.pop();
    }
    if out.is_empty() { String::new() } else { out.join("\n") + "\n" }
}

fn revert_firefox_user_js(text: &str) -> String {
    let lines: Vec<&str> = lines_of(text);
    let mut out: Vec<&str> = vec![];
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if (l.starts_with("// aspire: file dialogs through the portal (aspire-files)") && lines.get(i + 1).is_some_and(|n| n.contains("widget.use-xdg-desktop-portal.file-picker")))
            || (l.starts_with("// aspire: lets the browser read chrome/userChrome.css") && lines.get(i + 1).is_some_and(|n| n.contains("toolkit.legacyUserProfileCustomizations.stylesheets")))
        {
            i += 2;
            continue;
        }
        out.push(l);
        i += 1;
    }
    let body = out.join("\n");
    if body.trim().is_empty() { String::new() } else { body + "\n" }
}

/// симметричный откат всех правок recolor (вызывается из `aspire-shell recolor --revert` и деинсталлятора)
pub fn revert(cx: &Cx) -> Res {
    revert_gsettings(cx);
    // курсоры aspire-* и default/index.theme (если указывает на aspire-*)
    let icons = cx.data.join("icons");
    let def_cur = icons.join("default/index.theme");
    if read_lossy(&def_cur).ok().is_some_and(|t| t.contains("Inherits=aspire-")) {
        let _ = std::fs::remove_file(&def_cur);
    }
    if let Ok(rd) = std::fs::read_dir(&icons) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let rest = n.strip_prefix("aspire-").map(|r| r.strip_suffix("-l").unwrap_or(r));
            let is_ours = rest.is_some_and(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
            if is_ours && std::fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_dir()) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    // значки приложений aspire
    for name in ["aspire-files.svg", "aspire-view.svg", "aspire-play.svg", "aspire-connect.svg"] {
        let _ = std::fs::remove_file(icons.join("hicolor/scalable/apps").join(name));
    }
    // KDE / Qt
    let _ = std::fs::remove_file(cx.data.join("color-schemes/Yami.colors"));
    let _ = std::fs::remove_file(cx.cfg.join("qt6ct/colors/aspire.conf"));
    let _ = std::fs::remove_file(cx.cfg.join("qt6ct/qss/yami.qss"));
    let _ = std::fs::remove_dir_all(cx.cfg.join("qt6ct/qss/yami"));
    let qt = cx.cfg.join("qt6ct/qt6ct.conf");
    if let Ok(t) = read_lossy(&qt) {
        if t.contains("qt6ct/colors/yami.conf") || t.contains("qt6ct/qss/yami.qss") {
            let mut out: Vec<String> = vec![];
            for l in lines_of(&t) {
                if l.starts_with("color_scheme_path=") && l.contains("qt6ct/colors/yami.conf") {
                    continue;
                }
                if l.starts_with("stylesheets=") && l.contains("qt6ct/qss/yami.qss") {
                    continue;
                }
                if l == "custom_palette=true" {
                    out.push("custom_palette=false".into());
                    continue;
                }
                if l.starts_with("general=\"Tiny5,") || l.starts_with("fixed=\"Monocraft,") || l.starts_with("fixed=\"Terminess Nerd Font Mono,") {
                    continue;
                }
                out.push(l.to_string());
            }
            let _ = write_keep_link(&qt, &(out.join("\n") + "\n"));
        }
    }
    let kdeg = cx.cfg.join("kdeglobals");
    if let Ok(t) = read_lossy(&kdeg) {
        let mut secs = ini_parse(&t);
        let was_ours = secs.iter().any(|(s, kv)| s == "[General]" && kv.iter().any(|(k, v)| k == "ColorScheme" && (v == "Aspire" || v == "Yami")));
        if was_ours {
            secs.retain(|(s, _)| !s.starts_with("[Colors:") && s != "[WM]");
            for (s, kv) in &mut secs {
                if s == "[General]" {
                    kv.retain(|(k, v)| !(k == "ColorScheme" && (v == "Aspire" || v == "Yami")));
                } else if s == "[KDE]" {
                    kv.retain(|(k, v)| !(k == "widgetStyle" && v == "Fusion"));
                }
            }
            secs.retain(|(_, kv)| !kv.is_empty());
            if secs.is_empty() {
                let _ = std::fs::remove_file(&kdeg);
            } else {
                let text = secs.iter().map(|(s, kv)| format!("{s}\n{}", kv.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n"))).collect::<Vec<_>>().join("\n\n") + "\n";
                let _ = write_keep_link(&kdeg, &text);
            }
        }
    }
    // GTK 3/4
    for v in gtk_dirs() {
        let dir = cx.cfg.join(format!("gtk-{v}"));
        let _ = gtk_detach(&dir);
        let ini = dir.join("settings.ini");
        if let Ok(t) = read_lossy(&ini) {
            let keep: Vec<&str> = lines_of(&t)
                .into_iter()
                .filter(|l| {
                    !(l.starts_with("gtk-cursor-theme-name=aspire-")
                        || l.starts_with("gtk-font-name=Tiny5 ")
                        || *l == "gtk-theme-name=adw-gtk3"
                        || *l == "gtk-theme-name=adw-gtk3-dark")
                })
                .collect();
            if keep.len() != lines_of(&t).len() {
                let _ = write_keep_link(&ini, &(keep.join("\n") + "\n"));
            }
        }
    }
    // kitty
    let _ = kitty_detach(cx);
    for (name, marker) in [("aspire.conf", KITTY_HEADER.to_owned()), ("aspire-colors.conf", kitty_color_marker()), ("aspire-font.conf", kitty_font_marker())] {
        let file = cx.cfg.join("kitty").join(name);
        if kitty_managed(&file, &marker) {
            let _ = std::fs::remove_file(file);
        }
    }
    let nvim = cx.cfg.join("nvim/colors/aspire-shell.lua");
    if nvim_managed(&nvim) {
        let _ = std::fs::remove_file(nvim);
    }
    // foot
    let foot_ini = cx.cfg.join("foot/foot.ini");
    if let Ok(t) = read_lossy(&foot_ini) {
        if t.contains("aspire-colors.ini") || t.contains("yami-colors.ini") || t.contains(FOOT_MARK) || t.contains(LEGACY_FOOT_MARK) {
            let stripped = foot_strip(&t);
            if stripped != t {
                let _ = write_keep_link(&foot_ini, &stripped);
            }
        }
    }
    let foot_colors = cx.cfg.join("foot/aspire-colors.ini");
    if kitty_managed(&foot_colors, &foot_color_marker()) {
        let _ = std::fs::remove_file(foot_colors);
    }
    let rio_theme = cx.cfg.join("rio/themes/aspire-shell.toml");
    if kitty_managed(&rio_theme, &format!("# ASPIRE: palette generated by {WHO}")) {
        let _ = std::fs::remove_file(rio_theme);
    }
    // fastfetch
    let _ = std::fs::remove_file(cx.cfg.join("fastfetch/aspire-logo.txt"));
    let _ = std::fs::remove_file(cx.cfg.join("fastfetch/aspire-retro-icon.txt"));
    let _ = std::fs::remove_file(cx.cfg.join("fastfetch/yami-logo.txt"));
    for name in ["config.jsonc", "aspire.jsonc", "yami.jsonc"] {
        let path = cx.cfg.join("fastfetch").join(name);
        if fastfetch_managed(&path) {
            let _ = std::fs::remove_file(&path);
        }
    }
    // btop
    let _ = std::fs::remove_file(cx.cfg.join("btop/themes/aspire.theme"));
    let _ = std::fs::remove_file(cx.cfg.join("btop/themes/yami.theme"));
    let btop_c = cx.cfg.join("btop/btop.conf");
    if let Ok(t) = read_lossy(&btop_c) {
        if t.starts_with("#? Config file for btop (ASPIRE:") || t.starts_with("#? Config file for btop (YAMI:") {
            let _ = std::fs::remove_file(&btop_c);
        } else if t.lines().any(|l| l.trim() == "color_theme = \"aspire\"") {
            let replaced = set_lines(&t, |l| l.trim() == "color_theme = \"aspire\"", "color_theme = \"Default\"");
            let _ = write_keep_link(&btop_c, &replaced);
        }
    }
    // cava
    let cava_c = cx.cfg.join("cava/config");
    if let Ok(t) = read_lossy(&cava_c) {
        let rev = revert_cava(&t);
        if rev != t {
            let _ = write_keep_link(&cava_c, &rev);
            signal("USR2", "cava");
        }
    }
    // starship
    let star_c = cx.cfg.join("starship.toml");
    if let Ok(t) = read_lossy(&star_c) {
        let rev = revert_starship(&t);
        if rev != t {
            let _ = write_keep_link(&star_c, &rev);
        }
    }
    // MangoHud
    let mh = cx.cfg.join("MangoHud/MangoHud.conf");
    if read_lossy(&mh).ok().is_some_and(|t| MANGO_MARKS.iter().any(|m| t.starts_with(m))) {
        let _ = std::fs::remove_file(&mh);
    }
    // Firefox / форки
    for prof in firefox_profiles(cx) {
        let css = prof.join("chrome/userChrome.css");
        if read_lossy(&css).ok().is_some_and(|t| t.starts_with("/* ASPIRE:") || t.starts_with("/* YAMI:")) {
            let _ = std::fs::remove_file(&css);
        }
        let uj = prof.join("user.js");
        if let Ok(t) = read_lossy(&uj) {
            let rev = revert_firefox_user_js(&t);
            if rev != t {
                if rev.is_empty() {
                    let _ = std::fs::remove_file(&uj);
                } else {
                    let _ = write_keep_link(&uj, &rev);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gtk_uses_shell_accent_for_gtk3_and_gtk4() {
        let p = crate::recolor_math::derive("#6c6299", 1.0, false);
        let css = gtk_css(&p);
        assert!(css.contains("@define-color accent_color #6c6299;"));
        assert!(css.contains("@define-color accent_bg_color #6c6299;"));
        assert!(css.contains("@define-color theme_selected_bg_color #6c6299;"));
    }

    #[test]
    fn neovim_colorscheme_tracks_shell_accent_and_ansi_palette() {
        let p = crate::recolor_math::derive("#6c6299", 1.0, false);
        let lua = nvim_colorscheme(&p);
        assert!(lua.contains("accent = \"#6c6299\","));
        assert!(lua.contains("red = \"#") && !lua.contains("red = \"#000000\","));
        assert!(lua.contains("green = \"#") && !lua.contains("green = \"#000000\","));
        assert!(!lua.contains("red = \"#000000\","));
        assert!(lua.contains("vim.g.colors_name = \"aspire-shell\""));
        assert!(lua.contains("vim.g[\"terminal_color_\" .. (i - 1)] = v"));
        let colors = ansi(&p);
        assert!(lua.contains(&format!("blue = \"{}\"", a_get(&colors, "color4"))));
        assert!(lua.contains(&format!("magenta = \"{}\"", a_get(&colors, "color5"))));
        assert!(lua.contains(&format!("cyan = \"{}\"", a_get(&colors, "color6"))));
        assert_eq!(nvim_color_marker(), "-- ASPIRE: palette generated by aspire-shell recolor");
    }

    #[test]
    fn gtk_attach_replaces_stale_aspire_core_palette_after_its_import() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("aspire-shell-gtk-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old = format!("{GTK_IMPORT}\n/* Generado por aspire-core (theme-engine) — NO EDITAR A MANO */\n@define-color accent_color #faa968;\n@define-color theme_selected_bg_color #faa968;\n");
        std::fs::write(dir.join("gtk.css"), old).unwrap();

        gtk_attach(&dir, "@define-color accent_color #6c6299;\n").unwrap();
        let result = std::fs::read_to_string(dir.join("gtk.css")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        assert!(!result.contains("#faa968"));
        assert!(result.starts_with(&format!("{GTK_IMPORT}\n")));
    }

    #[test]
    fn gtk_attach_replaces_an_old_shell_owned_stylesheet() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("aspire-shell-gtk-owned-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("gtk.css"), "/* ASPIRE: generated stylesheet */\n@define-color accent_color #faa968;\n").unwrap();

        gtk_attach(&dir, "@define-color accent_color #6c6299;\n").unwrap();
        let result = std::fs::read_to_string(dir.join("gtk.css")).unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        assert!(result.contains(GTK_IMPORT));
        assert!(!result.contains("#faa968"));
    }

    #[test]
    fn kitty_accepts_legacy_aspire_recolor_palette_as_managed() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("aspire-shell-kitty-{}-{stamp}.conf", std::process::id()));
        std::fs::write(&path, "# ASPIRE: palette generated by yami recolor\nbackground #00172e\n").unwrap();

        let managed = kitty_managed(&path, &kitty_color_marker());
        let _ = std::fs::remove_file(path);

        assert!(managed);
    }

    #[test]
    fn parts_of_config_lines() {
        assert_eq!(head_word("  [color] # x"), Some("color"));
        assert_eq!(head_word("[a b]"), None);
        assert_eq!(key_word("  gradient = 1"), Some("gradient"));
        assert_eq!(palette_value("palette = 'x' # y"), Some("x"));
        assert_eq!(palette_value("palette=\"my_pal\""), Some("my_pal"));
        assert_eq!(first_version("foot version: 1.22.3 -pgo"), Some((1, 22)));
        assert_eq!(first_version("nothing"), None);
    }

    #[test]
    fn foot_lines_come_out() {
        let t = "[main]\nfont=x\n\n# YAMI: settings → color → apps → foot off takes these lines out\n[main]\ninclude=~/.config/foot/yami-colors.ini\n";
        assert_eq!(foot_strip(t), "[main]\nfont=x\n");
        let aspire = "[main]\nfont=x\n\n# ASPIRE: settings → color → apps → foot off takes these lines out\n[main]\ninclude=~/.config/foot/aspire-colors.ini\n";
        assert_eq!(foot_strip(aspire), "[main]\nfont=x\n");
        let user_include = "[main]\ninclude=~/.config/foot/yami-colors.ini\n";
        assert_eq!(foot_strip(user_include), user_include);
    }

    #[test]
    fn cava_gets_the_gradient_and_its_theme_goes_quiet() {
        let ours = [("gradient", "1".to_string()), ("gradient_color_1", "'#000000'".to_string())];
        let t = "[general]\nbars = 0\n\n[color]\ntheme = 'tricolor'\ngradient = 0\nbackground = default\n";
        let once = cava_merge(t, &ours);
        assert_eq!(once, "[general]\nbars = 0\n\n[color]\ngradient = 1\ngradient_color_1 = '#000000'\n; theme = 'tricolor'  ; aspire: off, the palette gradient of this section wins\nbackground = default\n");
        assert_eq!(cava_merge(&once, &ours), once, "a second run changes nothing");
        assert!(cava_merge("[general]\n", &ours).ends_with("[color]\ngradient = 1\ngradient_color_1 = '#000000'\n"));
        let fresh = cava_merge("", &ours);
        assert!(fresh.starts_with("[color]\ngradient = 1\n"));
        assert_eq!(cava_merge(&fresh, &ours), fresh, "a fresh partial config remains stable");
        let rev = revert_cava(&once);
        assert!(rev.contains("theme = 'tricolor'\n") && !rev.contains("gradient_color_1"));
    }

    #[test]
    fn cava_gradient_tracks_each_active_shell_palette() {
        let warm = derive("#faa968", 1.0, false);
        let cool = derive("#3a9fd0", 1.0, false);
        let warm_colors = cava_colors(&warm);
        let cool_colors = cava_colors(&cool);
        assert_eq!(warm_colors[1], ("gradient", "1".into()));
        assert_eq!(warm_colors[2], ("gradient_count", "8".into()));
        assert_eq!(warm_colors[3].1, format!("'{}'", mix(warm.g("dim"), warm.g("accent"), 0.25)));
        assert_eq!(warm_colors[6].1, format!("'{}'", warm.g("accent")));
        assert_eq!(warm_colors[10].1, format!("'{}'", warm.g("bright")));
        assert_ne!(warm_colors, cool_colors, "the gradient follows the selected shell accent");
    }

    #[test]
    fn cava_gradient_keeps_eight_distinct_steps_when_yaml_deep_matches_accent() {
        let p = P::of(vec![
            ("bg", "#292828".into()),
            ("dim", "#435a54".into()),
            ("accent", "#7daea3".into()),
            ("deep", "#7daea3".into()),
            ("bright", "#ea6962".into()),
        ]);
        let gradient = cava_colors(&p);
        let colors: std::collections::HashSet<&str> = gradient[3..].iter().map(|(_, c)| c.as_str()).collect();
        assert_eq!(colors.len(), 8, "all gradient stops should remain distinct");
    }

    #[test]
    fn vscode_theme_uses_the_same_ansi_palette_and_shell_appearance() {
        let p = derive("#6c6299", 1.0, false);
        let theme = vscode_theme(&p);
        let colors = &theme["colors"];
        let terminal = ansi(&p);
        assert_eq!(theme["type"], "dark");
        assert_eq!(colors["editor.background"], p.g("bg"));
        assert_eq!(colors["terminal.ansiBlue"], a_get(&terminal, "color4"));
        assert_eq!(colors["terminal.ansiBrightBlue"], a_get(&terminal, "color12"));
        assert_eq!(colors["terminal.ansiRed"], a_get(&terminal, "color1"));
    }

    #[test]
    fn vscode_extension_manifest_contributes_a_theme_with_supported_ui_mode() {
        let manifest = vscode_manifest(&derive("#6c6299", 1.0, false));
        assert_eq!(manifest["contributes"]["themes"][0]["label"], "Aspire Shell");
        assert_eq!(manifest["contributes"]["themes"][0]["path"], "./themes/aspire-shell-color-theme.json");
    }

    #[test]
    fn revert_helpers_keep_user_settings() {
        let star = "palette = \"aspire\"\nformat = \"$all\"\n\n# YAMI: пишет aspire-shell recolor по палитре шелла\n[palettes.aspire]\naccent = \"#c4161c\"\n\n[character]\nsuccess_symbol = \">\"\n"; // i18n-ok
        assert_eq!(revert_starship(star), "format = \"$all\"\n\n[character]\nsuccess_symbol = \">\"\n");
        let uj = "user_pref(\"foo.bar\", 1);\n// aspire: file dialogs through the portal (aspire-files)\nuser_pref(\"widget.use-xdg-desktop-portal.file-picker\", 1);\n";
        assert_eq!(revert_firefox_user_js(uj), "user_pref(\"foo.bar\", 1);\n");
    }

    #[test]
    fn terminal_colors_and_starship_palette_follow_the_shell_theme() {
        let p = derive("#faa968", 1.0, false);
        let terminal = ansi(&p);
        assert_eq!(a_get(&terminal, "foreground"), p.g("text"));
        assert_eq!(a_get(&terminal, "background"), p.g("bg"));
        assert_eq!(a_get(&terminal, "cursor"), p.g("accent"));
        assert_eq!(a_get(&terminal, "selection_foreground"), p.g("text"));
        assert_eq!(a_get(&terminal, "color0"), p.g("bg"));
        assert_eq!(a_get(&terminal, "color7"), p.g("text"));
        assert_eq!(a_get(&terminal, "color15"), p.g("text"));
        assert_eq!(a_get(&terminal, "color2"), at_least_v(&mix(p.g("ok"), p.g("accent"), 0.18), 0.72));
        assert_eq!(a_get(&terminal, "color4"), at_least_v(&mix(p.g("accent"), p.g("accent"), 0.18), 0.72));
        assert_eq!(a_get(&terminal, "color5"), at_least_v(&mix(p.g("bright"), p.g("accent"), 0.18), 0.72));
        assert_eq!(a_get(&terminal, "color6"), at_least_v(&mix(&hue_of(p.g("accent"), 185.0), p.g("accent"), 0.18), 0.72));
        // con un acento azul los seis tonos NO colapsan a azules: el rojo sigue siendo rojo (regresión htop/yazi/nvim)
        let blue_terminal = ansi(&derive("#3788b3", 1.0, false));
        let blue_six: std::collections::HashSet<&str> = (1..=6).map(|i| a_get(&blue_terminal, &format!("color{i}"))).collect();
        assert_eq!(blue_six.len(), 6, "six distinct hues with a blue accent: {blue_six:?}");
        let (r, g, b) = crate::recolor_math::rgb(a_get(&blue_terminal, "color1"));
        assert!(r > g && r > b, "color1 stays red with a blue accent, got {}: {r},{g},{b}", a_get(&blue_terminal, "color1"));
        let (r, g, b) = crate::recolor_math::rgb(a_get(&blue_terminal, "color2"));
        assert!(g > r && g > b, "color2 stays green with a blue accent, got {}: {r},{g},{b}", a_get(&blue_terminal, "color2"));
        // los seis tonos base son distintos entre sí (antes se repetían en azules oscuros)
        let six: std::collections::HashSet<&str> = (1..=6).map(|i| a_get(&terminal, &format!("color{i}"))).collect();
        assert_eq!(six.len(), 6, "six distinct hues: {six:?}");
        for i in 1..=6 {
            let n = a_get(&terminal, &format!("color{i}"));
            let b = a_get(&terminal, &format!("color{}", i + 8));
            assert_eq!(b, mix(n, "#ffffff", 0.22), "bright {i} lifts its base colour");
        }
        assert!(!terminal.iter().any(|(_, color)| color == "#ffffff"));
        let light = derive("#faa968", 1.0, true);
        let light_terminal = ansi(&light);
        assert_eq!(a_get(&light_terminal, "foreground"), light.g("text"));
        assert_eq!(a_get(&light_terminal, "background"), light.g("bg"));
        assert_eq!(a_get(&light_terminal, "color0"), light.g("bg"));
        assert_eq!(a_get(&light_terminal, "color7"), light.g("text"));
        assert_eq!(a_get(&light_terminal, "color15"), light.g("text"));
        assert!(starship_palette(&p).iter().any(|(name, color)| name == "accent" && color == p.g("accent")));
    }

    #[test]
    fn blue_and_magenta_terminal_slots_follow_the_active_accent() {
        let p = derive("#b35072", 1.0, false);
        let terminal = ansi(&p);

        assert_eq!(a_get(&terminal, "color4"), at_least_v(&mix(p.g("accent"), p.g("accent"), 0.18), 0.72));
        assert_eq!(a_get(&terminal, "color5"), at_least_v(&mix(p.g("bright"), p.g("accent"), 0.18), 0.72));
    }

}
