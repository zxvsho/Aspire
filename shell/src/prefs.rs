// Применение настроек: любое изменение (панель, правка shell.json руками, CLI) пересобирает
// тему и шрифты, переписывает то, что читают композитор и другие программы, перезапускает процессы шелла.

use crate::app::*;
use crate::config::{self, Settings};
use crate::font::Fonts;


/// пустая папка шаблонов получает пример (выключенный: без строки aspire-output он не пишется)
pub fn templates_example(d: &std::path::Path) {
    let _ = std::fs::create_dir_all(d);
    let empty = std::fs::read_dir(d).map(|mut r| r.next().is_none()).unwrap_or(false);
    if empty {
        let ex = "# aspire template example: copy this file, put your app's colour config below and add the line\n# «aspire-output: ~/.config/APP/colors» (where to write) and, if the app can reload,\n# «aspire-reload: USR1 APP». Colours: {{accent}} {{deep}} {{bright}} {{bg}} {{panel}} {{surface}}\n# {{border}} {{text}} {{textDim}} {{textFaint}} {{foreground}} {{background}} {{cursor}} {{color0}}…{{color15}};\n# {{accent.strip}} — without «#», {{accent.rgb}} — «r, g, b». Files ending in .md are skipped.\n";
        let _ = std::fs::write(d.join("example.md"), ex);
    }
}

/// общий вид для модулей. Тот же текст не перезаписывается: модули не перечитывают его зря
pub fn write_style(s: &Settings) {
    let mut v = s.style_value();
    if let Some(o) = v.as_object_mut() {
        o.insert("_".into(), "written by aspire-shell (settings → look); what one module does differently goes to style.<module>.json".into());
    }
    let t = serde_json::to_string_pretty(&v).unwrap_or_default() + "\n";
    let _ = config::write_atomic(&config::config_dir().join("aspire-shell/style.json"), &t);
}

fn palette_json_with_ansi(theme: &crate::theme::Theme, colors: &std::collections::BTreeMap<String, String>, tint: f64, force_derived: bool) -> String {
    let mut palette = serde_json::from_str::<serde_json::Value>(&theme.palette_json())
        .ok()
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();
    // Siempre completa los 16 colores derivados; cuando viene del fondo, forzar que se apliquen
    // aunque el tema ya tenga ansi0…ansi15 definidos, para que terminales y apps usen la paleta del fondo.
    let derived = crate::recolor_math::derive(&theme.red.hex_str(), tint, theme.light);
    for (key, value) in &derived.0 {
        if (key.starts_with("ansi") || matches!(key.as_str(), "red" | "green" | "yellow" | "blue" | "magenta" | "cyan")) && (force_derived || !palette.contains_key(key)) {
            palette.insert(key.clone(), serde_json::Value::String(value.clone()));
        }
    }
    for i in 0..16 {
        let ansi = format!("ansi{i}");
        let alias = format!("color{i}");
        if let Some(color) = colors.get(&ansi).or_else(|| colors.get(&alias)) {
            palette.insert(ansi, serde_json::Value::String(color.clone()));
        }
    }
    for (key, index) in [("red", 1), ("green", 2), ("yellow", 3), ("blue", 4), ("magenta", 5), ("cyan", 6)] {
        if let Some(color) = colors.get(key) {
            palette.insert(key.to_string(), serde_json::Value::String(color.clone()));
            let ansi = format!("ansi{index}");
            if !colors.contains_key(&ansi) && !colors.contains_key(&format!("color{index}")) {
                palette.insert(ansi, serde_json::Value::String(color.clone()));
            }
        }
    }
    let has_semantic = ["red", "green", "yellow", "blue", "magenta", "cyan"].iter().any(|key| colors.contains_key(*key));
    if has_semantic && !colors.contains_key("blue") && !colors.contains_key("ansi4") && !colors.contains_key("color4") {
        palette.insert("ansi4".into(), serde_json::Value::String(theme.red.hex_str()));
    }
    serde_json::to_string_pretty(&palette).unwrap_or_default() + "\n"
}

pub(crate) fn palette_json_for_settings(settings: &Settings) -> String {
    let theme = aspire_px::look::Look::from_json(&settings.style_value(), Some(settings.light)).theme;
    // Cuando la paleta viene del fondo, los overrides guardados en settings.colors
    // (ansi, color0-15, red…cyan) no deben desplazar los colores derivados de la imagen,
    // y los derivados deben forzar su aplicación aunque el tema ya tenga ansi0…ansi15 definidos.
    let force = settings.wall_accent;
    let colors = if force {
        let palette_keys: &[&str] = &[
            "ansi0", "ansi1", "ansi2", "ansi3", "ansi4", "ansi5", "ansi6", "ansi7",
            "ansi8", "ansi9", "ansi10", "ansi11", "ansi12", "ansi13", "ansi14", "ansi15",
            "color0", "color1", "color2", "color3", "color4", "color5", "color6", "color7",
            "color8", "color9", "color10", "color11", "color12", "color13", "color14", "color15",
            "red", "green", "yellow", "blue", "magenta", "cyan",
        ];
        settings.colors.iter().filter(|(k, _)| !palette_keys.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect()
    } else {
        settings.colors.clone()
    };
    palette_json_with_ansi(&theme, &colors, settings.tint as f64, force)
}

fn should_recolor_palette(first_publish: bool, changed: bool, wallpaper_exists: bool) -> bool {
    first_publish || changed || !wallpaper_exists
}

fn mango_focus_color(accent: &str, foreground: &str) -> String {
    let rgb = |value: &str| u32::from_str_radix(value.trim_start_matches('#'), 16).unwrap_or(0);
    let color = aspire_px::gfx::C::hex(rgb(accent)).lerp(aspire_px::gfx::C::hex(rgb(foreground)), 0.30).hex_str();
    format!("0x{}ff", color.trim_start_matches('#'))
}

fn mango_unfocused_border(bg: aspire_px::gfx::C, foreground: aspire_px::gfx::C) -> String {
    bg.lerp(foreground, 0.26).hex_str()
}

fn mango_cursor_theme(s: &Settings, accent: &str) -> Option<String> {
    if s.cursor == "system" {
        return None;
    }
    if !s.cursor.is_empty() && s.cursor != "aspire" {
        let installed = crate::iconsets::installed().into_iter().any(|set| set.cursors && set.name == s.cursor);
        if installed {
            return Some(s.cursor.clone());
        }
    }
    Some(format!("aspire-{}{}", accent.trim_start_matches('#').to_ascii_lowercase(), if s.light { "-l" } else { "" }))
}

fn mango_shadow_color(s: &Settings, accent: &str, bg: &str) -> String {
    let base = match s.mango_shadow_color.as_str() {
        "accent" => accent.trim_start_matches('#'),
        "theme" => bg.trim_start_matches('#'),
        "slate" => "0f172a",
        _ => "000000",
    };
    let alpha = (s.mango_shadow_alpha.clamp(10, 100) as f32 / 100.0 * 255.0).round() as u8;
    format!("0x{base}{alpha:02x}")
}

fn mango_settings_fragment(s: &Settings, bg: &str, border: &str, accent: &str, foreground: &str, urgent: &str, shell_blur_fallback: bool) -> String {
    let b = |v: bool| if v { "1" } else { "0" };
    let focus = mango_focus_color(accent, foreground);
    let accent_hex = format!("0x{}ff", accent.trim_start_matches('#'));
    let root = format!("0x{}ff", bg.trim_start_matches('#'));
    let edge = format!("0x{}ff", border.trim_start_matches('#'));
    let urgent = format!("0x{}ff", urgent.trim_start_matches('#'));
    let sh_color = mango_shadow_color(s, accent, bg);
    // esquinas de la shell -> ventanas MangoWM: cuando están redondas, usa el radius del shell como border_radius
    let mango_border_radius = if s.corners == "round" && s.radius >= 0 {
        s.radius.max(0)
    } else if s.corners == "round" {
        4
    } else {
        0
    };
    let mut c = format!(
        "# written by aspire-shell (settings → windows / look); loaded from config.toml\nroot_color = {root}\nborder_color = {edge}\nfocus_color = {focus}\ndrop_color = {accent_hex}\nsplit_color = {accent_hex}\nmaximized_screen_color = {accent_hex}\nurgent_color = {urgent}\nscratchpad_color = {accent_hex}\nglobal_color = {accent_hex}\noverlay_color = {accent_hex}\n"
    );
    c += &format!(
        "\n[global]\nroot_color = {root}\nborder_color = {edge}\nfocus_color = {focus}\ndrop_color = {accent_hex}\nsplit_color = {accent_hex}\nmaximized_screen_color = {accent_hex}\nurgent_color = {urgent}\nscratchpad_color = {accent_hex}\nglobal_color = {accent_hex}\noverlay_color = {accent_hex}\ngap_outer_horizontal = {}\ngap_outer_vertical = {}\ngap_inner_horizontal = {}\ngap_inner_vertical = {}\nborder_radius = {}\nborder_px = {}\nsloppy_focus = {}\ntap_to_click = {}\ntrackpad_natural_scrolling = {}\ncursor_size = {}\n",
        s.win_left.max(0), s.win_top.max(0), s.win_gap.max(0), s.win_gap.max(0), mango_border_radius, s.win_border.max(0), b(s.focus_follows_mouse), b(s.touchpad_tap), b(s.touchpad_natural), s.cursor_size.clamp(12, 96)
    );
    if let Some(cursor) = mango_cursor_theme(s, accent) {
        c += &format!("cursor_theme = {cursor:?}\n");
    }
    if !s.kb_layout.trim().is_empty() {
        c += &format!("xkb_rules_layout = {:?}\n", s.kb_layout.trim());
    }
    let anim = s.mango_anim && s.animations && !s.lite;
    let kind = if crate::mangotab::ANIM_KINDS.contains(&s.mango_anim_kind.as_str()) { s.mango_anim_kind.as_str() } else { "slide" };
    let sp = s.mango_anim_speed.clamp(0.25, 4.0);
    let dur = |base: i32| (base as f32 * sp).round() as i32;
    // Mango не анимирует свои layer-поверхности: их плавно анимирует Aspire Shell.
    c += &format!(
        "animations = {}\nanimation_type_open = \"{kind}\"\nanimation_type_close = \"{kind}\"\nanimation_duration_move = {}\nanimation_duration_open = {}\nanimation_duration_tag = {}\nanimation_duration_close = {}\nanimation_duration_focus = {}\nanimation_curve_open = [0.46, 1.0, 0.29, 1.1]\nanimation_curve_move = [0.46, 1.0, 0.29, 1]\nanimation_curve_tag = [0.46, 1.0, 0.29, 1]\nanimation_curve_close = [0.08, 0.92, 0, 1]\nanimation_curve_focus = [0.46, 1.0, 0.29, 1]\nlayer_animations = 0\nlayer_animation_type_open = \"none\"\nlayer_animation_type_close = \"none\"\nblur = {}\nblur_layer = {}\nshadows = {}\nshadow_only_floating = {}\nshadows_size = {}\nshadows_blur = {}\nshadows_color = {sh_color}\nno_border_when_single = {}\nno_radius_when_single = {}\nsmart_gaps = {}\nwarp_cursor = {}\nfocus_cross_monitor = {}\nfocus_cross_tag = {}\nfocus_on_activate = {}\nenable_floating_snap = {}\ndrag_tile_to_tile = {}\nnew_is_master = {}\nsingle_scratchpad = {}\nscroller_focus_center = {}\nnumlock_on = {}\ntrackpad_disable_while_typing = {}\nmouse_natural_scrolling = {}\nenable_hotarea = {}\nhotarea_size = {}\nhotarea_corner = {}\nhotarea_disable_on_fullscreen = {}\noverview_gap_inner = {}\noverview_gap_outer = {}\nfocused_opacity = 1.0\nunfocused_opacity = {}\n",
        b(anim), dur(500), dur(400), dur(350), dur(800), dur(400),
        b(s.mango_blur && !s.lite),
        b((s.mango_blur_layer || (shell_blur_fallback && s.blur_shell)) && !s.lite),
        b(s.mango_shadows && !s.lite),
        b(s.mango_shadow_only_floating),
        s.mango_shadow_size.clamp(2, 48),
        s.mango_shadow_blur.clamp(0, 64),
        b(s.mango_no_border_single),
        b(s.mango_no_radius_single),
        b(s.mango_smart_gaps),
        b(s.mango_warp_cursor),
        b(s.mango_focus_cross_monitor),
        b(s.mango_focus_cross_tag),
        b(s.mango_focus_on_activate),
        b(s.mango_floating_snap),
        b(s.mango_drag_tile),
        b(s.mango_new_is_master),
        b(s.mango_single_scratchpad),
        b(s.mango_scroller_center),
        b(s.mango_numlock),
        b(s.mango_trackpad_dwt),
        b(s.mango_mouse_natural),
        b(s.mango_hotarea),
        s.mango_hotarea_size.clamp(4, 64),
        s.mango_hotarea_corner.clamp(0, 3),
        b(s.mango_hotarea_no_fs),
        s.mango_ov_gappi.clamp(0, 64),
        s.mango_ov_gappo.clamp(0, 128),
        if s.lite { "1.0" } else { "0.9" }
    );
    c += &format!("mouse_accel_speed = {}\ntrackpad_accel_speed = {}\naxis_scroll_factor = {}\n", s.mango_mouse_speed.clamp(-1.0, 1.0), s.mango_trackpad_speed.clamp(-1.0, 1.0), s.mango_axis_scroll_factor.clamp(0.1, 10.0));
    c
}

fn write_if_changed(path: &std::path::Path, text: &str) -> bool {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return false;
    }
    config::write_atomic(path, text).is_ok()
}

impl App {
    // ── ajustes ───────────────────────────────────────────────────────────
    pub fn settings_changed(&mut self) {
        self.st.set.sync_yaml_colors();
        let s = &self.st.set;
        crate::audio::viz_options(s.media_viz_sensitivity, s.media_viz_smooth);
        crate::i18n::set(&s.lang);
        crate::proc::set_defaults(&s.default_terminal, &s.default_files);
        if s.font_family() != self.res.font {
            self.res.font = s.font_family();
            self.res.fonts = Fonts::with(&self.res.font);
        }
        // тот же разбор, что у модулей: шелл и модули не могут разойтись во внешности
        let look = aspire_px::look::Look::from_json(&s.style_value(), Some(s.light));
        self.st.t = look.theme;
        // уход карточек уведомлений (настройки → анимации)
        self.st.notifs.leave_s = crate::notif::leave_s(s);
        // набор значков сменился (или «авто» и в системе теперь другой) — собрать заново
        let iset = crate::app::icon_set(&s.icon_theme);
        if iset != self.res.iset {
            self.res.icons = crate::icons::Icons::new(&iset);
            self.res.iset = iset;
        }
        self.res.icons.set_style(look.icon_style, s.icon_pixel);
        self.sync_bar_outputs();
        self.sync_widgets();
        self.sync_dock();
        self.sync_bar();
        self.dirty_all();
        // во время перетаскивания ползунка не делаем тяжёлые fsync / reload композитора / recolor на каждый кадр —
        // отложим их до отпускания кнопки мыши
        if self.press.is_some() {
            self.prefs_pending = true;
            return;
        }
        self.flush_prefs_side_effects();
    }

    /// применить дисковые и системные побочные эффекты настроек (конфиги, recolor, обои, службы)
    pub(crate) fn flush_prefs_side_effects(&mut self) {
        self.prefs_pending = false;
        crate::prefs::write_style(&self.st.set);
        self.write_palette();
        crate::keys::write(&self.st.set);
        self.write_fx();
        self.side_sync();
        crate::agents::write_portals(&self.st.set);
        self.sync_wall();
        crate::login::publish(&self.st.set);
        self.setup_idle();
    }

    fn write_settings_file(&mut self) -> bool {
        let j = self.st.set.to_json();
        if j != self.set_saved {
            if config::write_atomic(&config::settings_path(), &j).is_err() {
                return false;
            }
            self.set_saved = j;
            self.set_mtime = std::fs::metadata(config::settings_path()).and_then(|m| m.modified()).ok();
        }
        self.set_seen = self.st.set.clone();
        true
    }

    /// записать настройки сейчас (перед перезапуском), даже посреди перетаскивания
    pub fn save_now(&mut self) {
        self.write_settings_file();
    }

    pub(crate) fn save_settings_if_changed(&mut self) {
        if self.press.is_some() {
            return;
        }
        if self.prefs_pending {
            self.flush_prefs_side_effects();
        }
        if self.st.set == self.set_seen {
            return;
        }
        self.write_settings_file();
    }

    pub(crate) fn check_settings_file(&mut self) {
        let m = std::fs::metadata(config::settings_path()).and_then(|m| m.modified()).ok();
        if m != self.set_mtime {
            self.set_mtime = m;
            // синтаксическая ошибка при правке руками — оставляем текущие настройки, не затираем дефолтами
            let Some(s) = Settings::try_load() else { return };
            if s != self.st.set {
                // правка извне (своя тема, aspire-shell config set, руками): шрифты и курсор программ
                // recolor перекрашивает сам только со сменой палитры — их входы сверяем отдельно
                let fonts = |s: &Settings| (s.font_ui.clone(), s.font_mono.clone(), s.font_mono_pt, s.font_pt, s.font_size, s.font_lock.clone(), s.browser_font, s.browser_menus);
                let cursor = |s: &Settings| (s.cursor.clone(), s.cursor_size);
                let (f0, c0, pal0) = (fonts(&self.st.set), cursor(&self.st.set), self.palette_written.clone());
                self.st.set = s;
                self.set_saved = self.st.set.to_json();
                self.set_seen = self.st.set.clone();
                self.settings_changed();
                // новая палитра — recolor уже идёт целиком (шрифты и курсор в нём)
                if self.palette_written == pal0 {
                    if fonts(&self.st.set) != f0 {
                        self.apply_fonts();
                    }
                    if cursor(&self.st.set) != c0 {
                        self.apply_cursor();
                    }
                }
        }
    }
    }

    /// палитра для остальных программ; aspire-shell recolor перекрашивает их и рисует обои
    pub fn write_palette(&mut self) {
        if !self.write_settings_file() {
            return;
        }
        let j = palette_json_for_settings(&self.st.set);
        if j == self.palette_written { return; }
        let first_publish = self.palette_written.is_empty();
        self.palette_written = j.clone();
        let p = config::state_dir().join("palette.json");
        let changed = std::fs::read_to_string(&p).map(|t| t != j).unwrap_or(true);
        let _ = config::write_atomic(&p, &j);
        if should_recolor_palette(first_publish, changed, config::state_dir().join("wallpaper.png").exists()) {
            let wave = self.theme_wave_begin(true);
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                if wave {
                    crate::theme_wave::settle();
                }
                crate::proc::recolor_run(&[p.as_os_str()]);
                let _ = tx.send(Msg::Theme);
            });
        }
    }

    /// перекрасить программы заново той же палитрой (включили foot или свой шаблон): recolor
    /// читает настройки с диска — сначала сохранить
    pub fn theme_rerun(&mut self) {
        self.save_now();
        let p = config::state_dir().join("palette.json");
        let wave = self.theme_wave_begin(true);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            if wave {
                crate::theme_wave::settle();
            }
            crate::proc::recolor_run(&[p.as_os_str()]);
            let _ = tx.send(Msg::Theme);
        });
    }

    /// ползунок настроек: значение в настройки, всё зависящее — следом
    pub fn slider_set(&mut self, key: &str, v: f32) {
        if key == "pixel_level" {
            self.set_pixel_level(v.round().clamp(0.0, 3.0) as usize);
            return;
        }
        crate::prefs::settings_set_f32(&mut self.st.set, key, v);
        if matches!(key, "mango_mouse_speed" | "mango_trackpad_speed" | "mango_axis_scroll_factor") {
            if self.press.is_none() {
                self.apply_mango_input_settings();
            }
            return;
        }
        self.settings_changed();
    }

    /// Persistir y aplicar los controles de entrada sin reconstruir el tema ni sincronizar todos los paneles.
    pub(crate) fn apply_mango_input_settings(&mut self) {
        self.write_fx();
        self.write_settings_file();
    }

    /// пиксельность одним ползунком (настройки → вид): шрифты шелла, файлов, просмотра и программ,
    /// пиксельные значки и курсор. 3 — всё пиксельное (как по умолчанию), 2 — только aspire (GTK и Qt
    /// гладкие), 1 — мягче (пиксельные только панели шелла), 0 — гладко везде
    pub fn set_pixel_level(&mut self, lvl: usize) {
        if lvl == crate::settabs::pixel_level(&self.st.set) {
            return;
        }
        let (shell, apps, ui, icons, cursor) = match lvl {
            0 => ("sans", "sans", "sans", false, "system"),
            1 => ("", "sans", "sans", false, "aspire"),
            2 => ("", "", "sans", true, "aspire"),
            _ => ("", "", "", true, "aspire"),
        };
        let s = &mut self.st.set;
        // свой набор курсоров (не aspire и не system) ползунок не трогает: его выбрали руками
        let cursor = if matches!(s.cursor.as_str(), "aspire" | "system" | "") { cursor } else { s.cursor.as_str() }.to_string();
        let (ui_new, cur_new) = (s.font_ui != ui, s.cursor != cursor);
        s.font_shell = shell.into();
        s.font_files = apps.into();
        s.font_view = apps.into();
        s.font_ui = ui.into();
        s.icon_pixel = icons;
        s.cursor = cursor;
        self.settings_changed();
        // программы (GTK, Qt) и курсор перекрашивает recolor — только если они правда сменились,
        // и не на каждое деление, пока ползунок тянут: один раз при отпускании (look_apply)
        self.look_pending.0 |= ui_new;
        self.look_pending.1 |= cur_new;
        if self.press.is_none() {
            self.look_apply();
        }
    }

    /// отложенное от ползунка пиксельности: шрифты программ и курсор
    pub fn look_apply(&mut self) {
        let (fonts, cursor) = std::mem::take(&mut self.look_pending);
        if fonts {
            self.apply_fonts();
        }
        if cursor {
            self.apply_cursor();
        }
    }

    /// la paleta pasa al sistema del shell: fuera los colores del tema .yaml
    pub fn leave_yaml(&mut self, clear_all: bool) {
        self.st.set.leave_yaml(clear_all);
    }

    /// курсор сменили в настройках: recolor --cursor
    pub fn apply_cursor(&mut self) {
        // настройки должны быть на диске до запуска скрипта
        self.write_settings_file();
        std::thread::spawn(|| {
            crate::proc::recolor_run(&["--cursor".as_ref()]);
        });
    }

    /// размер шрифта программ сменили (или экраны): recolor --fonts — GTK, Qt и браузер; терминалы сохраняют свой шрифт
    pub fn apply_fonts(&mut self) {
        self.write_settings_file();
        let lock_font = self.st.set.lock_font_family();
        if self.res.lock_font != lock_font {
            self.res.lock_fonts = Fonts::with(&lock_font);
            self.res.lock_font = lock_font;
            for lock_surface in &mut self.lock_surfs {
                lock_surface.dirty = true;
            }
        }
        std::thread::spawn(|| {
            crate::proc::recolor_run(&["--fonts".as_ref()]);
        });
    }

    pub fn terminal_recolor(&mut self, app: &str) {
        if !self.write_settings_file() {
            return;
        }
        let tx = self.tx.clone();
        let step = match app {
            "kitty" | "foot" | "alacritty" | "ghostty" => "--terminals",
            _ => return,
        };
        std::thread::spawn(move || {
            crate::proc::recolor_run(&[step.as_ref()]);
            let _ = tx.send(Msg::Restyled);
        });
    }

    /// Carpeta de capturas: diálogo de Aspire Files o del sistema (Ajustes cerrado mientras está abierto).
    pub fn shot_dir_ask(&mut self) {
        let from = self.st.shot_cfg.folder();
        self.close_modal();
        let tx = self.tx.clone();
        let title = crate::i18n::tr("папка снимков").to_string();
        std::thread::spawn(move || {
            let got = crate::proc::files_pick("dir", &from, &["--title", &title]);
            let _ = tx.send(crate::app::Msg::ShotDir(got));
        });
    }

    /// Carpeta elegida (o cancelada): se guarda y se vuelve a Ajustes → capturas.
    pub fn shot_dir_picked(&mut self, got: Option<String>) {
        if let Some(d) = got {
            self.st.shot_cfg.fresh();
            self.st.shot_cfg.dir = d;
            self.st.shot_cfg.save();
        }
        self.open_settings_tab("shots");
    }


    /// процессы при шелле: ночной свет, модули-скрипты — по настройкам
    pub fn side_sync(&mut self) {
        self.night_sync();
        self.privacy_sync();
        self.ddc_sync();
        let s = &self.st.set;
        let mut on_bar: Vec<String> = s.bar_left.iter().chain(&s.bar_center).chain(&s.bar_right).cloned().collect();
        // виджет-скрипт на столе — тот же модуль, запущенный один раз
        on_bar.extend(s.widgets.iter().filter(|w| w.on && w.kind == "script" && !w.source.is_empty()).map(|w| format!("x:{}", w.source)));
        on_bar.dedup();
        self.st.plugins.sync(&on_bar, &self.tx);
    }

    /// изменения вида и правил окон: записываем MangoWM-фрагменты, подключаемые из config.toml
    /// (`aspire-shell.toml` и `aspire-rule.toml`)
    pub fn write_fx(&mut self) {
        let dir = config::config_dir().join("mango");
        if !dir.is_dir() {
            return;
        }
        let s = &self.st.set;
        let border = mango_unfocused_border(self.st.t.bg, self.st.t.text);
        let c = mango_settings_fragment(s, &self.st.t.bg.hex_str(), &border, &self.st.t.red.hex_str(), &self.st.t.text.hex_str(), &self.st.t.ember.hex_str(), self.fx_mgr.is_none());
        let mut changed = write_if_changed(&dir.join("aspire-shell.toml"), &c);

        let mut r = String::from("# written by aspire-shell (settings → windows / games); loaded from config.toml\n");
        let mut rule = |body: String| {
            r += "\n[[rule.window_rule]]\n";
            r += &body;
        };
        if s.float_media {
            for id in ["org.telegram.desktop", "imv", "mpv", "aspire-view", "vlc", "org.gnome.eog"] {
                rule(format!("is_floating = 1\napp_id = \"^{}$\"\n", crate::games::regex_escape(id)));
            }
        }
        if s.float_pip {
            rule("is_floating = 1\ntitle = \"^[Pp]icture.in.[Pp]icture$\"\n".into());
        }
        for re in crate::games::id_regexes(&s.float_apps) {
            rule(format!("is_floating = 1\napp_id = \"{re}\"\n"));
        }
        for (id, tag) in crate::mangotab::parse_app_tags(&s.app_tags) {
            rule(format!("app_id = \"^{}$\"\ntags = {tag}\n", crate::games::regex_escape(&id)));
        }
        if s.game_fullscreen || s.game_vrr || s.num("win_radius") > 0 {
            let mut ids = Vec::new();
            for id in crate::games::GAME_IDS {
                ids.push((*id).to_string());
            }
            for id in crate::games::id_regexes(&s.game_apps) {
                ids.push(id);
            }
            if !ids.is_empty() {
                for re in ids {
                    let mut body = String::new();
                    body += &format!("app_id = \"{re}\"\n");
                    if s.game_fullscreen {
                        body += "is_fullscreen = 1\n";
                    }
                    if s.num("win_radius") > 0 {
                        body += "no_radius = 1\n";
                    }
                    body += "no_border = 1\n";
                    rule(body);
                }
            }
        }
        // aparición de capas Aspire Shell: la animación es del shell, Mango no la duplica
        r += "\n[[rule.layer_rule]]\nno_animation = 1\nanimation_type_open = \"none\"\nanimation_type_close = \"none\"\nlayer_name = \"^aspire-.*$\"\n";
        r += "\n[[rule.layer_rule]]\nno_blur = 1\nno_shadow = 1\nlayer_name = \"^aspire-(wall|dim)$\"\n";
        changed |= write_if_changed(&dir.join("aspire-rule.toml"), &r);
        if changed {
            crate::mango::run("reload_config");
        }
    }
}

/// ползунки настроек (SSlider): число в поле Settings по ключу и обратно
pub fn settings_set_f32(s: &mut Settings, key: &str, v: f32) {
    match key {
        "tint" => s.tint = (v * 10.0).round() / 10.0,
        "glass" => s.glass = (v * 100.0).round() / 100.0,
        "lift" => s.lift = (v * 100.0).round() / 100.0,
        "inner" => s.inner = (v * 100.0).round() / 100.0,
        "dim" => s.dim = (v * 100.0).round() / 100.0,
        "anim_speed" => s.anim_speed = (v * 10.0).round() / 10.0,
        "icon_mix" => s.icon_mix = (v * 20.0).round() / 20.0,
        "icon_vivid" => s.icon_vivid = (v * 20.0).round() / 20.0,
        "media_viz_sensitivity" => s.media_viz_sensitivity = (v * 20.0).round() / 20.0,
        "media_viz_smooth" => s.media_viz_smooth = (v * 20.0).round() / 20.0,
        "float_w" => s.float_w = (v * 20.0).round() / 20.0,
        "dock_size" => s.dock_size = ((v / 4.0).round() * 4.0) as i32,
        "float_h" => s.float_h = (v * 20.0).round() / 20.0,
        "lock_after" => s.lock_after = v.round() as u32,
        "screen_off_after" => s.screen_off_after = v.round() as u32,
        "notif_timeout" => s.notif_timeout = v.round().max(2.0) as u32,
        "task_width" => s.task_width = (v / 10.0).round() as i32 * 10,
        "wall_pixel" => s.wall_pixel = v.round().max(1.0) as i32,
        "wall_dim" => s.wall_dim = (v * 20.0).round() / 20.0,
        "greet_dim" => s.greet_dim = ((v * 20.0).round() / 20.0).clamp(0.2, 0.9),
        "greet_off" => s.greet_off = v.round() as u32,
        "mango_mouse_speed" => s.mango_mouse_speed = (v * 10.0).round() / 10.0,
        "mango_trackpad_speed" => s.mango_trackpad_speed = (v * 10.0).round() / 10.0,
        "mango_axis_scroll_factor" => s.mango_axis_scroll_factor = (v * 10.0).round() / 10.0,
        _ => {}
    }
}

pub fn settings_get_f32(s: &Settings, key: &str) -> f32 {
    match key {
        "pixel_level" => crate::settabs::pixel_level(s) as f32,
        "tint" => s.tint,
        "glass" => s.glass,
        "lift" => s.lift,
        "inner" => s.inner,
        "dim" => s.dim,
        "anim_speed" => s.anim_speed,
        "icon_mix" => s.icon_mix,
        "icon_vivid" => s.icon_vivid,
        "media_viz_sensitivity" => s.media_viz_sensitivity,
        "media_viz_smooth" => s.media_viz_smooth,
        "float_w" => s.float_w,
        "dock_size" => s.dock_size as f32,
        "float_h" => s.float_h,
        "lock_after" => s.lock_after as f32,
        "screen_off_after" => s.screen_off_after as f32,
        "notif_timeout" => s.notif_timeout as f32,
        "task_width" => s.task_width as f32,
        "wall_pixel" => s.wall_pixel as f32,
        "wall_dim" => s.wall_dim,
        "greet_dim" => s.greet_dim,
        "greet_off" => s.greet_off as f32,
        "mango_mouse_speed" => s.mango_mouse_speed,
        "mango_trackpad_speed" => s.mango_trackpad_speed,
        "mango_axis_scroll_factor" => s.mango_axis_scroll_factor,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::{mango_cursor_theme, mango_focus_color, mango_settings_fragment, mango_unfocused_border, write_if_changed};
    use crate::config::Settings;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn mango_focus_color_follows_the_current_theme() {
        assert_eq!(mango_focus_color("#6c6299", "#ebe5e4"), "0x9289b0ff");
    }

    #[test]
    fn mango_cursor_theme_tracks_accent_and_respects_system_cursor_choice() {
        assert_eq!(mango_cursor_theme(&Settings::default(), "#6c6299").as_deref(), Some("aspire-6c6299"));
        let system = Settings { cursor: "system".into(), ..Settings::default() };
        assert_eq!(mango_cursor_theme(&system, "#6c6299"), None);
    }

    #[test]
    fn mango_unfocused_border_is_a_slightly_lighter_opaque_tint_of_terminal_background() {
        let bg = aspire_px::gfx::C::hex(0x0c0a0c);
        let foreground = aspire_px::gfx::C::hex(0xebe5e4);
        assert_eq!(mango_unfocused_border(bg, foreground), "#464344");
    }

    #[test]
    fn mango_settings_are_written_to_global_with_the_palette_accent() {
        let settings = Settings::default();
        let border = mango_unfocused_border(aspire_px::gfx::C::hex(0x0c0a0c), aspire_px::gfx::C::hex(0xebe5e4));
        let text = mango_settings_fragment(&settings, "#0c0a0c", &border, "#6c6299", "#ebe5e4", "#d0352d", false);
        assert!(text.starts_with("# written by aspire-shell"));
        assert!(text.contains("root_color = 0x0c0a0cff\n"));
        assert!(text.contains("border_color = 0x464344ff\n"));
        assert!(text.contains("focus_color = 0x9289b0ff\n"));
        assert!(text.contains("drop_color = 0x6c6299ff\n"));
        assert!(text.contains("split_color = 0x6c6299ff\n"));
        assert!(text.contains("global_color = 0x6c6299ff\n"));
        assert!(text.contains("urgent_color = 0xd0352dff\n"));
        assert!(text.contains("scratchpad_color = 0x6c6299ff\n"));
        let global = text.split_once("[global]\n").unwrap().1;
        assert!(global.contains("focus_color = 0x9289b0ff\n"));
        assert!(global.contains("root_color = 0x0c0a0cff\n"));
        assert!(global.contains("cursor_theme = \"aspire-6c6299\"\n"));
        assert!(global.contains("mouse_accel_speed = 0\n"));
        assert!(global.contains("trackpad_accel_speed = 0.5\n"));
        assert!(global.contains("axis_scroll_factor = 1\n"));
        assert!(global.contains("animation_type_open = \"slide\"\n"));
        assert!(global.contains("animation_duration_open = 400\n"));
        assert!(global.contains("animation_curve_open = [0.46, 1.0, 0.29, 1.1]\n"));
        assert!(global.contains("gap_outer_horizontal = 2\n"));
        assert!(global.contains("gap_outer_vertical = 2\n"));
        assert!(global.contains("gap_inner_horizontal = 4\n"));
    }

    #[test]
    fn mouse_and_touchpad_speed_settings_write_to_their_own_devices() {
        let mut settings = Settings::default();
        super::settings_set_f32(&mut settings, "mango_mouse_speed", -0.4);
        super::settings_set_f32(&mut settings, "mango_trackpad_speed", 0.7);
        super::settings_set_f32(&mut settings, "mango_axis_scroll_factor", 2.5);
        assert_eq!(super::settings_get_f32(&settings, "mango_mouse_speed"), -0.4);
        assert_eq!(super::settings_get_f32(&settings, "mango_trackpad_speed"), 0.7);
        assert_eq!(super::settings_get_f32(&settings, "mango_axis_scroll_factor"), 2.5);

        let text = mango_settings_fragment(&settings, "#0c0a0c", "#2e293c", "#6c6299", "#ebe5e4", "#d0352d", false);
        let global = text.split_once("[global]\n").unwrap().1;
        assert!(global.contains("mouse_accel_speed = -0.4\n"));
        assert!(global.contains("trackpad_accel_speed = 0.7\n"));
        assert!(global.contains("axis_scroll_factor = 2.5\n"));
    }

    #[test]
    fn loom_base24_ansi_colors_survive_palette_publication_and_recolor() {
        let entries = (0..24)
            .map(|i| format!("  base{i:02X}: \"#{:06x}\"", i + 1))
            .collect::<Vec<_>>()
            .join("\n");
        let yaml = format!("system: \"base24\"\nname: \"LOOM integration\"\npalette:\n{entries}\n");
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("aspire-loom-palette-{stamp}.yaml"));
        std::fs::write(&path, yaml).unwrap();
        let (_, imported) = crate::base16::load_base16_named(&path).unwrap();
        std::fs::remove_file(path).unwrap();

        let mut settings = Settings::default();
        crate::base16::apply_to_settings(&mut settings, &imported);
        let published = super::palette_json_for_settings(&settings);
        let palette = crate::recolor_math::P::parse(&published).unwrap();
        assert_eq!(palette.g("bg"), settings.colors.get("bg").unwrap());
        assert_eq!(palette.g("accent"), settings.colors.get("accent").unwrap());
        assert_ne!(palette.g("text"), "#ebe5e4");
        let terminal = crate::recolor_apps::ansi(&palette);
        for i in 0..16 {
            let key = format!("color{i}");
            let expected = format!("#{:06x}", [1, 9, 12, 11, 14, 15, 13, 6, 4, 19, 21, 20, 23, 24, 22, 8][i]);
            let actual = terminal.iter().find(|(name, _)| name == &key).map(|(_, color)| color.as_str());
            assert_eq!(actual, Some(expected.as_str()));
        }
    }

    #[test]
    fn yaml_semantic_colors_survive_palette_publication_for_terminal_apps() {
        let colors = std::collections::BTreeMap::from([
            ("red".to_string(), "#ea6962".to_string()),
            ("green".to_string(), "#a9b665".to_string()),
            ("yellow".to_string(), "#d8a657".to_string()),
            ("cyan".to_string(), "#89b482".to_string()),
        ]);
        let theme = aspire_px::theme::Theme::new(0x7daea3, 1.0, 0.9, 0.0, 1.0, false);
        let published = super::palette_json_with_ansi(&theme, &colors, 1.0, false);
        let palette = crate::recolor_math::P::parse(&published).unwrap();
        let terminal: std::collections::BTreeMap<_, _> = crate::recolor_apps::ansi(&palette).into_iter().collect();
        assert_eq!(terminal.get("color1").map(String::as_str), Some("#ea6962"));
        assert_eq!(terminal.get("color2").map(String::as_str), Some("#a9b665"));
        assert_eq!(terminal.get("color3").map(String::as_str), Some("#d8a657"));
        assert_eq!(terminal.get("color4").map(String::as_str), Some("#7daea3"));
        assert_eq!(terminal.get("color6").map(String::as_str), Some("#89b482"));
        assert_ne!(terminal.get("color5").map(String::as_str), Some("#ea6962"));
    }

    #[test]
    fn partial_ansi_overrides_keep_the_derived_palette_complete() {
        let colors = std::collections::BTreeMap::from([("ansi4".to_string(), "#123456".to_string())]);
        let theme = aspire_px::theme::Theme::new(0x7daea3, 1.0, 0.9, 0.0, 1.0, false);
        let published = super::palette_json_with_ansi(&theme, &colors, 1.0, false);
        let palette = crate::recolor_math::P::parse(&published).unwrap();

        assert_eq!(palette.g("ansi4"), "#123456");
        assert_ne!(palette.g("ansi0"), "#000000");
        assert!(palette.0.contains_key("ansi15"));
    }

    #[test]
    fn wallpaper_derived_palette_reaches_terminal_recolor() {
        let theme = aspire_px::theme::Theme::new(0x7daea3, 1.0, 0.9, 0.0, 1.0, false);
        let published = super::palette_json_with_ansi(&theme, &std::collections::BTreeMap::new(), 1.0, false);
        let palette = crate::recolor_math::P::parse(&published).unwrap();
        let terminal = crate::recolor_apps::ansi(&palette);
        let accent = theme.red.hex_str();

        assert_eq!(palette.g("accent"), accent);
        assert_eq!(terminal.iter().find(|(key, _)| key == "cursor").map(|(_, color)| color.as_str()), Some(accent.as_str()));
        assert_eq!(terminal.iter().find(|(key, _)| key == "selection_background").map(|(_, color)| color.as_str()), Some(palette.g("accent")));
        assert_eq!(terminal.iter().find(|(key, _)| key == "selection_foreground").map(|(_, color)| color.as_str()), Some(palette.g("onAccent")));
        assert_eq!(terminal.iter().find(|(key, _)| key == "background").map(|(_, color)| color.as_str()), Some(palette.g("bg")));
    }

    #[test]
    fn palette_apps_are_recolored_once_on_startup_even_when_the_cached_wallpaper_exists() {
        assert!(super::should_recolor_palette(true, false, true));
        assert!(super::should_recolor_palette(false, true, true));
        assert!(super::should_recolor_palette(false, false, false));
        assert!(!super::should_recolor_palette(false, false, true));
    }

    #[test]
    fn mango_lite_mode_disables_blur_and_animations() {
        let settings = Settings { lite: true, ..Settings::default() };
        let text = mango_settings_fragment(&settings, "#0c0a0c", "#2e293c", "#6c6299", "#ebe5e4", "#d0352d", false);
        assert!(!settings.anim());
        assert!(!settings.blur_on());
        assert!(text.contains("animations = 0\n"));
        assert!(text.contains("blur = 0\n"));
        assert!(text.contains("blur_layer = 0\n"));
        assert!(text.contains("shadows = 0\n"));
        assert!(text.contains("unfocused_opacity = 1.0\n"));
    }

    #[test]
    fn shell_layer_blur_uses_mango_fallback_when_wayland_effects_are_missing() {
        let settings = Settings { mango_blur_layer: false, blur_shell: true, ..Settings::default() };
        let fragment = mango_settings_fragment(&settings, "#0c0a0c", "#2e293c", "#6c6299", "#ebe5e4", "#d0352d", true);
        assert!(fragment.contains("blur_layer = 1\n"));

        let lite = Settings { lite: true, ..settings };
        let fragment = mango_settings_fragment(&lite, "#0c0a0c", "#2e293c", "#6c6299", "#ebe5e4", "#d0352d", true);
        assert!(fragment.contains("blur_layer = 0\n"));
    }

    #[test]
    fn mango_fragments_are_written_only_when_changed() {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("aspire-shell-prefs-{}-{stamp}.toml", std::process::id()));
        assert!(write_if_changed(&path, "focus_color = 0x9289b0ff\n"));
        assert!(!write_if_changed(&path, "focus_color = 0x9289b0ff\n"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "focus_color = 0x9289b0ff\n");
        let _ = std::fs::remove_file(path);
    }
}
