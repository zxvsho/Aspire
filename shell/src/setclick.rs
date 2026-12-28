// Ajustes: los clics (Act::S…) cambian Settings y aplican los cambios (settings_changed);
// las pestañas con archivos propios delegan en sus controladores (fondos, atajos y actualizaciones).

use crate::app::{App, SKind};
use crate::config::Widget;
use crate::settings::cycle;
use crate::theme::{parse_hex, PRESETS};
use crate::ui::Act;
use crate::widgets::{self, ANIMS, APPEARS, COLORS, SIZES, SOURCES, STYLES};
use std::path::Path;

impl App {
    /// Gestiona los clics dentro de Ajustes; true indica que se procesaron.
    pub fn settings_click(&mut self, a: &Act) -> bool {
        if self.welcome_click(a) || self.anim_click(a) || self.comp_click(a) {
            return true;
        }
        if matches!(a, Act::SCycle("theme_base16_pick")) {
            self.theme_base16_pick();
            return true;
        }
        if matches!(a, Act::SCycle("app_icon_pick")) {
            self.app_icon_pick();
            return true;
        }
        match a {
            Act::FontPick(target) => {
                self.font_target(target);
                return true;
            }
            Act::FontSet(name) => return self.font_set(name),
            _ => {}
        }
        let s = &mut self.st.set;
        match a {
            Act::KeyCapture(id) => self.keys_capture(Some((*id).to_string())),
            Act::KeyCategory(id) => {
                if crate::keys::CATEGORIES.iter().any(|(category, _, _)| *category == *id) {
                    self.keys_capture(None);
                    self.st.keys.category = (*id).to_string();
                    self.dirty(&SKind::Modal);
                }
            }
            Act::KeyReset(id) => self.keys_reset(id),
            Act::KeyCaptureCustom(i) => {
                self.keys_capture(None);
                self.st.keys.custom_capture = Some(*i);
                self.st.keys.note.clear();
                self.dirty(&SKind::Modal);
            }
            Act::CustomAdd => self.custom_add(),
            Act::CustomDel(i) => self.custom_del(*i),
            Act::STab(id) => {
                self.st.stab = id;
                if s.last_settings_tab != *id {
                    s.last_settings_tab = (*id).into();
                    self.save_now();
                }
                if *id == "launcher" {
                    self.st.launcher.style_pick = None;
                    self.st.launcher.img_dir_field.set(&self.st.set.launcher_img_dir);
                }
                self.st.field_focus = None;
                self.keys_capture(None);
                self.tab_probe();
            }
            Act::SPreset(i) => {
                s.palette = PRESETS[*i].id.into();
                s.accent.clear();
                // El color se eligió manualmente: el fondo ya no lo cambia.
                s.wall_accent = false;
                self.st.hex.set(&format!("#{:06x}", PRESETS[*i].accent));
                // fuera la paleta .yaml/guardada: este preset manda de verdad
                self.leave_yaml(true);
                self.settings_changed();
            }
            Act::SWs(k, d) => self.ws_set(k, *d),
            Act::SNum(k, d) => {
                s.step_num(k, *d);
                self.settings_changed();
                // Notificaciones y OSD: recrear la superficie en la nueva posición.
                match *k {
                    "notif_offset" => self.renew_notif(SKind::Notifs),
                    "osd_offset" => self.renew_notif(SKind::Osd),
                    _ => {}
                }
            }
            Act::STplToggle(i) => {
                if let Some(f) = self.st.restyle.tpls.get(*i).map(|t| t.file.clone()) {
                    match s.templates_off.iter().position(|x| *x == f) {
                        Some(k) => drop(s.templates_off.remove(k)),
                        None => s.templates_off.push(f),
                    }
                    // recolor lee los ajustes desde el disco.
                    self.save_now();
                    self.templates_run(None);
                }
            }
            Act::SCtlTile(k) => {
                let l = &mut self.st.set.control_tiles;
                if let Some(i) = l.iter().position(|x| x == k) {
                    l.remove(i);
                } else if l.len() < crate::control::MAX {
                    l.push(k.to_string());
                }
                self.settings_changed();
            }
            Act::STplPick(i) => {
                if let Some((file, _, _, _)) = crate::catalog::ALL.get(*i) {
                    if let Some(k) = self.st.set.templates_off.iter().position(|x| x == file) {
                        self.st.set.templates_off.remove(k);
                    } else if !crate::catalog::dir().join(file).exists() {
                        crate::catalog::add(*i);
                    } else {
                        self.st.set.templates_off.push(file.to_string());
                    }
                    self.settings_changed();
                    self.templates_run(None);
                }
            }
            Act::STplForce(i) => {
                if let Some(f) = self.st.restyle.tpls.get(*i).map(|t| t.file.clone()) {
                    self.templates_run(Some(f));
                }
            }
            Act::SThemeApp(id) => {
                let on = !s.theme_enabled(id);
                s.set_theme_app(id, on);
                self.settings_changed();
                if *id == "kitty" {
                    self.terminal_recolor(id);
                } else {
                    self.theme_rerun();
                }
                return true;
            }
            // Opciones de aspire-agents: se guardan en su archivo, no en los ajustes de la shell.
            Act::SBool(k) if matches!(*k, "agent_polkit" | "automount" | "automount_open") => {
                crate::agents::AgentsCfg::flip(k);
                crate::agents::write_portals(&self.st.set);
                self.dirty(&SKind::Modal);
            }
            Act::SBool(k) if k.starts_with("shot_") => {
                // Los ajustes de capturas pertenecen al archivo de aspire-shot, no a la shell.
                self.st.shot_cfg.fresh();
                let c = &mut self.st.shot_cfg;
                match *k {
                    "shot_copy" => c.copy = !c.copy,
                    "shot_save" => c.save = !c.save,
                    "shot_loupe" => c.loupe = !c.loupe,
                    "shot_notify" => c.notify = !c.notify,
                    "shot_panels" => c.capture_panels = !c.capture_panels,
                    _ => {}
                }
                c.save();
                self.dirty(&SKind::Modal);
            }
            Act::SBool(k) => {
                match *k {
                    "animations" => s.animations = !s.animations,
                    "lite" => {
                        s.lite = !s.lite;
                        if s.lite {
                            self.st.dock_bounce.clear();
                        }
                        // redibujar todo para aplicar/quitar blur de inmediato y regenerar config de mango
                        self.settings_changed();
                        for surf in self.surfs.values_mut() {
                            surf.dirty = true;
                            surf.frame_pending = false;
                        }
                    }
                    "anim_close" => s.anim_close = !s.anim_close,
                    "scanlines" => s.scanlines = !s.scanlines,
                    "wall_engine" => s.wall_engine = !s.wall_engine,
                    "lock_sleep" => s.lock_sleep = !s.lock_sleep,
                    "osd_bright" => s.osd_bright = !s.osd_bright,
                    "icon_pixel" => s.icon_pixel = !s.icon_pixel,
                    "icon_tint" => s.icon_tint = !s.icon_tint,
                    "icon_shade" => s.icon_shade = !s.icon_shade,
                    "media_viz_peaks" => s.media_viz_peaks = !s.media_viz_peaks,
                    "media_viz_reflect" => s.media_viz_reflect = !s.media_viz_reflect,
                    "media_viz_sparks" => s.media_viz_sparks = !s.media_viz_sparks,
                    "theme_gtk4" => {
                        s.theme_gtk4 = !s.theme_gtk4;
                        self.theme_rerun();
                        self.dirty(&SKind::Modal);
                        return true;
                    }
                    "wall_skwd" | "wall_skwd_colors" => {
                        if *k == "wall_skwd" {
                            s.wall_skwd = !s.wall_skwd;
                        } else {
                            s.wall_skwd_colors = !s.wall_skwd_colors;
                        }
                        self.settings_changed();
                        // Aplicar de inmediato, sin esperar al siguiente ciclo: fondo y paleta de skwd-wall.
                        self.skwd_tick();
                        self.skwd_colors();
                        self.dirty(&SKind::Modal);
                        return true;
                    }
                    "bar_float" => s.bar_float = !s.bar_float,
                    "bar_border" => s.bar_border = !s.bar_border,
                    "bar_pila" => s.bar_pila = !s.bar_pila,
                    "widget_contrast" => s.widget_contrast = !s.widget_contrast,
                    "blur_shell" => s.blur_shell = !s.blur_shell,
                    "blur_term" => s.blur_term = !s.blur_term,
                    "clock_seconds" => s.clock_seconds = !s.clock_seconds,
                    "tray_pixel" => s.tray_pixel = !s.tray_pixel,
                    "bat_hide_full" => s.bat_hide_full = !s.bat_hide_full,
                    "privacy_mic" => s.privacy_mic = !s.privacy_mic,
                    "privacy_cam" => s.privacy_cam = !s.privacy_cam,
                    "privacy_screen" => s.privacy_screen = !s.privacy_screen,
                    "clock_date" => s.clock_date = !s.clock_date,
                    "dnd" => s.dnd = !s.dnd,
                    "float_media" => s.float_media = !s.float_media,
                    "focus_follows_mouse" => s.focus_follows_mouse = !s.focus_follows_mouse,
                    "touchpad_tap" => s.touchpad_tap = !s.touchpad_tap,
                    "touchpad_natural" => s.touchpad_natural = !s.touchpad_natural,
                    "dock" => s.dock = !s.dock,
                    "dock_bounce" => s.dock_bounce = !s.dock_bounce,
                    "dock_running" => s.dock_running = !s.dock_running,
                    "dock_labels" => s.dock_labels = !s.dock_labels,
                    "dock_launcher" => s.dock_launcher = !s.dock_launcher,
                    "dock_trash" => s.dock_trash = !s.dock_trash,
                    "theme_wave" => s.theme_wave = !s.theme_wave,
                    "wall_outline" => s.wall_outline = !s.wall_outline,
                    "float_pip" => s.float_pip = !s.float_pip,
                    "game_fullscreen" => s.game_fullscreen = !s.game_fullscreen,
                    "game_vrr" => s.game_vrr = !s.game_vrr,
                    "game_tearing" => s.game_tearing = !s.game_tearing,
                    "game_cache" => s.game_cache = !s.game_cache,
                    "game_dnd" => s.game_dnd = !s.game_dnd,
                    "game_profile" => s.game_profile = !s.game_profile,
                    "game_ntsync" => s.game_ntsync = !s.game_ntsync,
                    "game_gamemode" => s.game_gamemode = !s.game_gamemode,
                    "night" => s.night = !s.night,
                    "session_restore" => s.session_restore = !s.session_restore,
                    "update_check" => s.update_check = !s.update_check,
                    k if crate::login::toggle(s, k) => {}
                    k if crate::agents::toggle(s, k) => {
                        // los textos de la red se activaron: «no encontrado» para la pista actual — buscar de nuevo
                        if k == "lyrics_net" {
                            self.st.lyrics = Default::default();
                            self.lyrics_want();
                        }
                    }
                    "browser_menus" | "browser_font" => {
                        if *k == "browser_menus" {
                            s.browser_menus = !s.browser_menus;
                        } else {
                            s.browser_font = !s.browser_font;
                        }
                        self.settings_changed();
                        self.apply_fonts();
                        self.dirty(&SKind::Modal);
                        return true;
                    }
                    _ => {}
                }
                // el modo no molestar (dnd) manda el sistema de color del shell,
                // fuera de la paleta .yaml/guardado (como claro/oscuro)
                if *k == "dnd" {
                    self.leave_yaml(false);
                }
                if *k == "theme_wave" && !self.st.set.theme_wave {
                    self.theme_wave_end();
                }
                if *k == "wall_outline" && !self.st.set.wall_outline {
                    self.wall_outline_end();
                }
                self.settings_changed();
                if *k == "game_profile" {
                    self.game_sync();
                }
                if *k == "wall_engine" {
                    self.ensure_output_surfaces();
                    // repintar ya: el indicador lleno se ve al momento, sin esperar al fondo
                    self.dirty(&SKind::Modal);
                    return true;
                }
                // Actualizar la vista previa de los conjuntos con el nuevo estilo de iconos.
                if matches!(*k, "icon_pixel" | "icon_tint" | "icon_shade") && self.st.sets.is_some() {
                    self.st.sets = None;
                    self.sets_load();
                }
            }
            Act::SIconSet(i) => {
                let Some(name) = self.st.sets.as_ref().and_then(|x| x.icons.get(*i)).map(|c| c.name.clone()) else { return true };
                s.icon_theme = name;
                self.icons_apply();
                // el shell se recarga a sí mismo (como al aplicar el estilo retro):
                // así sus iconos cambian en la sesión activa, sin reabrir
                self.save_now();
                self.restart = true;
            }
            Act::SCursorSet(i) => {
                let Some(name) = self.st.sets.as_ref().and_then(|x| x.cursors.get(*i)).map(|c| c.name.clone()) else { return true };
                s.cursor = name;
                self.settings_changed();
                self.apply_cursor();
                self.save_now();
                self.restart = true;
            }
            Act::SCycle(k) if k.starts_with("font_") && *k != "font_size" => {
                let k: &str = k;
                return self.font_cycle(k);
            }
            Act::SPlace(k, v) => {
                match *k {
                    "bar_pos" => s.bar_pos = v.to_string(),
                    "notif_pos" => s.notif_pos = v.to_string(),
                    "osd_pos" => s.osd_pos = v.to_string(),
                    _ => return true,
                }
                self.settings_changed();
                match *k {
                    "notif_pos" => {
                        self.renew_notif(SKind::Notifs);
                        self.notif_preview();
                    }
                    "osd_pos" => {
                        self.renew_notif(SKind::Osd);
                        self.show_osd("volume");
                    }
                    _ => {}
                }
            }
            Act::SCycle(k) => match *k {
                "cpu_style" => {
                    s.cpu_style = cycle(&[("gauge", ""), ("graph", ""), ("number", "")], &s.cpu_style).into();
                    self.settings_changed();
                }
                "notif_pos" => {
                    s.notif_pos = cycle(crate::notif::POS, &s.notif_pos).into();
                    self.settings_changed();
                    self.renew_notif(SKind::Notifs);
                }
                "osd_pos" => {
                    s.osd_pos = cycle(crate::notif::OSD_POS, &s.osd_pos).into();
                    self.settings_changed();
                    self.renew_notif(SKind::Osd);
                }
                "shot_confirm" => {
                    self.st.shot_cfg.fresh();
                    let c = &mut self.st.shot_cfg;
                    c.confirm = if c.confirm == "instant" { "space" } else { "instant" }.into();
                    c.save();
                    self.dirty(&SKind::Modal);
                }
                "media_view" => self.media_view_next(),
                "media_viz" => {
                    let mut l = crate::widgets::VIZ_STYLES.to_vec();
                    l.push(("off", "выкл"));
                    s.media_viz = cycle(&l, &s.media_viz).into();
                    self.media_sync();
                }
                "media_viz_color" => {
                    s.media_viz_color = cycle(crate::widgets::VIZ_COLORS, &s.media_viz_color).into();
                    self.settings_changed();
                }
                "media_viz_cell" => {
                    s.media_viz_cell = if s.media_viz_cell >= 4 { 1 } else { s.media_viz_cell + 1 };
                    self.settings_changed();
                }
                "media_cover" => {
                    s.media_cover = cycle(crate::widgets::MEDIA_COVERS, &s.media_cover).into();
                    self.settings_changed();
                }
                "tray_mode" => {
                    s.tray_mode = if s.tray_mode == "arrow" { "icons" } else { "arrow" }.into();
                    self.settings_changed();
                }
                "network_backend" => {
                    s.network_backend = cycle(&[("auto", ""), ("iwd", ""), ("networkmanager", "")], &s.network_backend).into();
                    self.settings_changed();
                }
                "network_apply" => {
                    let tx = self.tx.clone();
                    crate::net::refresh_wifi(tx);
                    self.settings_changed();
                }
                "menu_icon" => {
                    s.menu_icon = cycle(&[("dots", ""), ("distro", ""), ("aspire", "")], &s.menu_icon).into();
                    self.settings_changed();
                }
                "icon_tone" | "icon_edge" | "icon_cell" => {
                    match *k {
                        "icon_tone" => s.icon_tone = match s.icon_tone.as_str() { "" => "duo", "duo" => "mono", _ => "" }.into(),
                        "icon_edge" => s.icon_edge = match s.icon_edge.as_str() { "soft" => "dark", "dark" => "none", _ => "soft" }.into(),
                        "icon_cell" => s.icon_cell = match s.icon_cell { 0 => 2, 2 => 3, 3 => 4, 4 => 5, 5 => 6, _ => 0 },
                        _ => {}
                    }
                    self.settings_changed();
                    if self.st.sets.is_some() {
                        self.st.sets = None;
                        self.sets_load();
                    }
                }
                // programas predeterminados: terminal y gestor de archivos de la shell, navegador del sistema
                "default_terminal" => {
                    let mut list: Vec<(&str, &str)> = vec![("", "")];
                    list.extend(crate::proc::terminals().into_iter().map(|t| (t, "")));
                    s.default_terminal = cycle(&list, &s.default_terminal).into();
                    crate::proc::set_defaults(&s.default_terminal, &s.default_files);
                    self.settings_changed();
                }
                "default_browser" => {
                    let ids: Vec<(String, String)> = self.st.apps.iter().filter(|a| a.mime.iter().any(|m| m == "x-scheme-handler/http" || m == "x-scheme-handler/https")).map(|a| (a.id.clone(), a.name.clone())).collect();
                    if !ids.is_empty() {
                        let i = ids.iter().position(|(id, _)| *id == s.default_browser).map(|i| (i + 1) % ids.len()).unwrap_or(0);
                        s.default_browser = ids[i].0.clone();
                        let _ = std::process::Command::new("xdg-settings").args(["set", "default-web-browser", &s.default_browser]).status();
                        self.settings_changed();
                    }
                }
                "default_editor" => {
                    let ids: Vec<(String, String)> = self.st.apps.iter().filter(|app| app.mime.iter().any(|mime| mime == "text/plain" || mime == "text/markdown" || mime == "text/x-readme"))
                        .map(|app| (app.id.clone(), app.name.clone())).collect();
                    if !ids.is_empty() {
                        let i = ids.iter().position(|(id, _)| *id == s.default_editor).map(|i| (i + 1) % ids.len()).unwrap_or(0);
                        s.default_editor = ids[i].0.clone();
                        crate::proc::set_default_editor(&s.default_editor);
                        self.settings_changed();
                    }
                }
                "default_files" => {
                    s.default_files = cycle(&[("aspire-files", ""), ("system", "")], &s.default_files).into();
                    let id = match s.default_files.as_str() {
                        "aspire-files" => "aspire-files.desktop",
                        _ => "",
                    };
                    if !id.is_empty() {
                        let _ = std::process::Command::new("xdg-mime").args(["default", id, "inode/directory"]).status();
                    }
                    crate::proc::set_defaults(&s.default_terminal, &s.default_files);
                    self.settings_changed();
                }
                "temp_style" => {
                    s.temp_style = if s.temp_style == "compact" { "full" } else { "compact" }.into();
                    self.settings_changed();
                }
                "color_page_pal" | "color_page_themes" | "color_page_apps" | "open_color_apps" => {
                    if *k == "open_color_apps" {
                        self.st.stab = "color";
                        s.last_settings_tab = "color".into();
                    }
                    self.st.color_page = match *k {
                        "color_page_themes" => 1,
                        "color_page_apps" | "open_color_apps" => 2,
                        _ => 0,
                    };
                    s.last_settings_color_page = self.st.color_page;
                    self.save_now();
                    if self.st.color_page == 1 {
                        self.theme_do("list", 0);
                    }
                    if self.st.color_page == 2 {
                        self.st.restyle = crate::restyle::load();
                    }
                    self.dirty(&SKind::Modal);
                }
                "theme_terminals" => {
                    let on = !self.st.set.all_terminal_themes_enabled();
                    for id in crate::config::THEME_TERMINALS {
                        self.st.set.set_theme_app(id, on);
                    }
                    self.settings_changed();
                    self.theme_rerun();
                    return true;
                }
                "theme_rerun" => self.theme_rerun(),
                "templates_open" => {
                    let d = crate::config::config_dir().join("aspire-shell/templates");
                    crate::prefs::templates_example(&d);
                    App::open_dir(d.display().to_string());
                }
                "theme_base16_import" => {
                    let path = self.st.yaml_field.text.trim().to_string();
                    if !path.is_empty() {
                        match crate::base16::load_base16_named(Path::new(&path)) {
                            Ok((_, colors)) if colors.is_empty() => {
                                self.st.yaml_theme_note = crate::tf!("el YAML no contiene colores base00–base17", "the YAML has no base00–base17 colours", "o YAML não contém cores base00–base17").to_string();
                            }
                            Ok((yaml_name, colors)) => {
                                crate::base16::apply_to_settings(&mut self.st.set, &colors);
                                // queda asociado al control YAML/sistema de la pestaña de color
                                self.save_now();
                                // nombre: el del campo; si está vacío, el declarado en el YAML; si no hay, automático
                                let given = self.st.yaml_name_field.text.trim().to_string();
                                let want = if !given.is_empty() { given } else { yaml_name.unwrap_or_default() };
                                match crate::bundle::save(&want) {
                                    Ok(name) => {
                                        let n = name.clone();
                                        match crate::bundle::apply(&n) {
                                            Ok(()) => {
                                                self.st.yaml_theme_note = format!("{} «{}»", crate::tf!("tema base16 importado y aplicado", "base16 theme imported and applied", "tema base16 importado e aplicado"), n);
                                                let _ = self.tx.send(crate::app::Msg::Themes(crate::bundle::cards(), String::new(), false));
                                            }
                                            Err(e) => {
                                                self.st.yaml_theme_note = format!("{} {}", crate::tf!("error al aplicar:", "apply error:", "erro ao aplicar:"), e);
                                            }
                                        }
                                    }
                                    Err(e) => {
                                        self.st.yaml_theme_note = format!("{} {}", crate::tf!("error al guardar tema:", "save theme error:", "erro ao salvar tema:"), e);
                                    }
                                }
                            }
                            Err(e) => {
                                self.st.yaml_theme_note = format!("{} {}", crate::tf!("no se pudo leer el YAML:", "cannot read YAML:", "não foi possível ler o YAML:"), e);
                            }
                        }
                    } else {
                        self.st.yaml_theme_note = crate::tf!("indica la ruta al archivo YAML", "enter the YAML file path", "informe o caminho do arquivo YAML").to_string();
                    }
                    self.dirty(&SKind::Modal);
                }
                "bar_page_mods" | "bar_page_look" | "bar_page_ws" => {
                    self.st.bar_ed.page = match *k {
                        "bar_page_look" => 1,
                        "bar_page_ws" => 2,
                        _ => 0,
                    };
                    self.st.field_focus = None;
                    self.dirty(&SKind::Modal);
                }
                "bar_center_align" => {
                    s.bar_center_align = if s.bar_center_align == "after-left" { "center" } else { "after-left" }.into();
                    self.settings_changed();
                }
                "bar_pos" => {
                    s.bar_pos = cycle(crate::bar::EDGES, &s.bar_pos).into();
                    self.settings_changed();
                }
                "bar_sep" => {
                    s.bar_sep = cycle(&[("dots", ""), ("line", ""), ("blocks", ""), ("gap", "")], &s.bar_sep).into();
                    self.settings_changed();
                }
                "bar_sep_color" => {
                    s.bar_sep_color = cycle(&[("border", ""), ("accent", ""), ("dim", "")], &s.bar_sep_color).into();
                    self.settings_changed();
                }
                "launcher_style" => {
                    let cur = self.st.launcher.style_pick.clone().unwrap_or_else(|| self.st.set.launcher_style.clone());
                    self.st.launcher.style_pick = Some(cycle(crate::launcher::STYLES, &cur).to_string());
                }
                "lstyle_classic" => self.st.launcher.style_pick = Some("classic".into()),
                "lstyle_card" => self.st.launcher.style_pick = Some("card".into()),
                "lstyle_style5" => self.st.launcher.style_pick = Some("style5".into()),
                "lstyle_power3" => self.st.launcher.style_pick = Some("power3".into()),
                "lstyle_power5" => self.st.launcher.style_pick = Some("power5".into()),
                "lstyle_bottom" => self.st.launcher.style_pick = Some("bottom".into()),
                "launcher_style_apply" => {
                    let pick = self.st.launcher.style_pick.take().unwrap_or_else(|| self.st.set.launcher_style.clone());
                    self.st.set.launcher_style = pick;
                    self.st.launcher.img_dir_field.set(&self.st.set.launcher_img_dir);
                    self.settings_changed();
                }
                "launcher_img_save" => {
                    s.launcher_img_dir = self.st.launcher.img_dir_field.text.trim().to_string();
                    self.st.field_focus = None;
                    self.settings_changed();
                }
                "launcher_img_pick" => self.launcher_img_dir_ask(),
                "app_icon_next" => self.app_icon_next(),
                "app_icon_apply" => self.app_icon_apply(),
                "app_icon_reset" => self.app_icon_reset(),
                "launcher_open" => {
                    self.st.launcher.return_settings = true;
                    self.st.launcher.preview_pending_style(&mut self.st.set);
                    self.launcher_with("");
                }
                "reveal" => {
                    s.reveal = cycle(&[("dither", ""), ("scan", ""), ("noise", ""), ("wipe", ""), ("blocks", ""), ("fade", ""), ("none", "")], &s.reveal).into();
                    self.settings_changed();
                }
                // El estilo también determina el revelado, los iconos y el efecto de cristal para mantener la coherencia visual.
                "preset" => {
                    let plain = s.preset != "plain";
                    // El patrón de aparición se elige por separado en «Animaciones»; cambiar el estilo no lo modifica.
                    s.apply_preset(plain);
                    self.settings_changed();
                }
                "corners" => {
                    s.corners = cycle(&[("round", ""), ("square", "")], &s.corners).into();
                    if s.corners == "round" && s.radius == 0 {
                        s.radius = -1;
                    }
                    // esquinas redondas de la shell también redondean ventanas de MangoWM
                    if s.corners == "round" {
                        if s.radius < 0 { s.radius = 4; }
                        s.win_radius = s.radius.max(0);
                    } else {
                        s.win_radius = 0;
                    }
                    self.settings_changed();
                }
                "shadow" => {
                    s.shadow = cycle(&[("", ""), ("hard", ""), ("soft", ""), ("none", "")], &s.shadow).into();
                    self.settings_changed();
                }
                "radius" => {
                    // Con esquinas redondeadas el radio 0 las haría cuadradas: se salta.
                    let round = match s.corners.as_str() {
                        "round" => true,
                        "square" => false,
                        _ => s.preset == "plain",
                    };
                    s.radius = match s.radius {
                        -1 => {
                            if round {
                                4
                            } else {
                                0
                            }
                        }
                        0 => 4,
                        4 => 6,
                        6 => 8,
                        8 => 12,
                        12 => 16,
                        _ => -1,
                    };
                    self.settings_changed();
                }
                "open_setup" => self.welcome_open("modules"),
                "open_welcome" => self.welcome_open("hello"),
                "dock_anim" => {
                    s.dock_anim = cycle(&[("grow", ""), ("wave", ""), ("lift", ""), ("none", "")], &s.dock_anim).into();
                    self.settings_changed();
                }
                "font_size" => {
                    s.font_size = match s.font_size {
                        0 => 16,
                        16 => 24,
                        24 => 32,
                        _ => 0,
                    };
                    self.settings_changed();
                    self.apply_fonts();
                }
                "hex_apply" => self.apply_hex(),
                "theme_dark" | "theme_light" => {
                    s.light = *k == "theme_light";
                    // claro/oscuro lo manda el sistema de color del shell:
                    // la paleta .yaml (colores completos) lo taparía y no se vería el cambio
                    self.leave_yaml(true);
                    self.settings_changed();
                }
                "kitty_own" | "kitty_palette" => {
                    s.set_theme_app("kitty", *k != "kitty_own");
                    self.settings_changed();
                    self.terminal_recolor("kitty");
                }
                "lang" => {
                    s.lang = aspire_px::i18n::next(&s.lang).into();
                    self.settings_changed();
                }
                "wall_apply" => {
                    let p = self.st.wall_field.text.clone();
                    if !self.wall_dir_typed(&p) {
                        let output = self.st.wall_output.clone();
                        if output.is_empty() || !self.set_wall_for_output(&output, &p) {
                            self.set_wall(&p);
                        }
                    }
                }
                "shot_delay" => {
                    self.st.shot_cfg.fresh();
                    let c = &mut self.st.shot_cfg;
                    c.delay = match c.delay {
                        3 => 5,
                        5 => 10,
                        _ => 3,
                    };
                    c.save();
                    self.dirty(&SKind::Modal);
                }
                "set_add" => self.sets_add(),
                "cursor_size" => {
                    s.cursor_size = match s.cursor_size {
                        24 => 32,
                        32 => 48,
                        48 => 64,
                        _ => 24,
                    };
                    self.settings_changed();
                    self.apply_cursor();
                }
                "dock_side" => {
                    s.dock_side = match s.dock_side.as_str() {
                        "bottom" => "left",
                        "left" => "right",
                        "right" => "top",
                        _ => "bottom",
                    }
                    .into();
                    // Cambió el borde: recrear la superficie.
                    for k in [SKind::Dock, SKind::DockEdge] {
                        for id in self.find(&k) {
                            self.destroy(id);
                        }
                    }
                    self.settings_changed();
                }
                "dock_hide" => {
                    let s = &mut self.st.set;
                    s.dock_hide = match s.dock_hide.as_str() {
                        "smart" => "always",
                        "always" => "never",
                        _ => "smart",
                    }
                    .into();
                    for k in [SKind::Dock, SKind::DockEdge] {
                        for id in self.find(&k) {
                            self.destroy(id);
                        }
                    }
                    self.settings_changed();
                }
                "dock_style" => {
                    s.dock_style = if s.dock_style == "pixel" { "floating" } else { "pixel" }.into();
                    self.settings_changed();
                }
                "kb_apply" => {
                    self.st.set.kb_layout = self.st.keys.lay.text.trim().to_string();
                    self.st.keys.lay.clear();
                    self.st.field_focus = None;
                    self.settings_changed();
                }
                "kb_switch" => {
                    let sw = crate::keys::SWITCHES;
                    let i = sw.iter().position(|x| x.0 == self.st.set.kb_switch).map(|i| (i + 1) % sw.len()).unwrap_or(0);
                    self.st.set.kb_switch = sw[i].0.to_string();
                    self.settings_changed();
                }
                "weather_apply" => {
                    // Cambió la ciudad: no mostrar la respuesta anterior y consultar de inmediato.
                    self.st.set.weather_city = self.st.weather_field.text.trim().chars().take(64).collect();
                    self.st.field_focus = None;
                    self.weather_reset();
                }
                "weather_units" => {
                    self.st.set.weather_units = if self.st.set.weather_units == "f" { "c" } else { "f" }.into();
                    self.weather_reset();
                }
                "game_apply" => {
                    let p = self.st.game_field.text.trim().to_string();
                    self.st.set.game_apps = p;
                    self.st.set.sanitize();
                    self.st.field_focus = None;
                    self.settings_changed();
                }
                "float_apply" => {
                    let p = self.st.float_field.text.trim().to_string();
                    self.st.set.float_apps = p;
                    self.st.set.sanitize();
                    self.st.field_focus = None;
                    self.settings_changed();
                }
                "cast_apply" => {
                    let p = self.st.cast_field.text.trim().to_string();
                    self.st.set.cast_hide = p;
                    self.st.set.sanitize();
                    self.st.field_focus = None;
                    self.settings_changed();
                }
                "shot_dir_pick" => self.shot_dir_ask(),
                "shot_dir_apply" => {
                    let p = self.st.shot_field.text.trim().to_string();
                    self.st.shot_cfg.fresh();
                    self.st.shot_cfg.dir = p;
                    self.st.shot_cfg.save();
                    self.st.field_focus = None;
                    self.dirty(&SKind::Modal);
                }
                "do_lock" => {
                    self.close_modal();
                    self.lock_now();
                }
                "reload" => self.ipc("reload"),
                k if self.update_cycle(k) || self.agents_cycle(k) || self.login_cycle(k) => {}
                "open_config" => {
                    // El archivo debe reflejar los ajustes actuales.
                    let j = self.st.set.to_json();
                    let _ = crate::config::write_atomic(&crate::config::settings_path(), &j);
                    self.set_saved = j;
                    // Ajustes es una capa sobre las ventanas; el editor podría abrirse debajo (#8).
                    self.close_modal();
                    App::spawn(&["xdg-open".into(), crate::config::settings_path().display().to_string()]);
                }
                _ => {}
            },
            Act::STheme(i) => self.theme_do("apply", *i),
            Act::SThemeDel(i) => self.theme_do("remove", *i),
            Act::SModDel(si, i) => {
                let l = s.side_mut(*si);
                if *i < l.len() {
                    l.remove(*i);
                }
                self.settings_changed();
            }
            Act::SModNew(m) => {
                // Clic (no arrastre): colocar en la posición habitual.
                let m = m.to_string();
                let m = &m;
                if m == "tasks" {
                    s.bar_center.push(m.clone());
                } else if matches!(m.as_str(), "launcher" | "workspaces") {
                    s.bar_left.push(m.clone());
                } else {
                    // a la derecha — antes de la configuración y del alimentación
                    let at = s.bar_right.iter().position(|x| x == "settings" || x == "power").unwrap_or(s.bar_right.len());
                    s.bar_right.insert(at, m.clone());
                }
                self.settings_changed();
            }
            Act::SWidgetSel(id) => self.st.sel_widget = *id,
            Act::SWidgetAdd(k) => {
                let id = s.next_widget_id();
                let mut w = Widget::new(id, k);
                if *k == "net" {
                    w.style = "line".into();
                }
                if *k == "media" {
                    w.style = "bars".into();
                }
                // script — el primero de la carpeta de módulos
                if *k == "script" {
                    w.source = crate::plugins::scripts().into_iter().next().unwrap_or_default();
                }
                s.widgets.push(w);
                self.st.sel_widget = id;
                self.settings_changed();
            }
            Act::SWidgetDel(id) => {
                s.widgets.retain(|w| w.id != *id);
                self.st.sel_widget = self.st.set.widgets.first().map(|w| w.id).unwrap_or(0);
                self.settings_changed();
            }
            Act::SWidgetOpt(id, key) => {
                if let Some(w) = s.widget_mut(*id) {
                    let v = match *key {
                        "source" if w.kind == "script" => {
                            let v = crate::plugins::scripts();
                            v.iter().position(|n| *n == w.source).map(|i| v[(i + 1) % v.len()].clone()).or_else(|| v.first().cloned()).unwrap_or_default()
                        }
                        "source" => cycle(SOURCES, &w.source).to_string(),
                        "style" => cycle(STYLES, &w.style).to_string(),
                        "anim" => cycle(ANIMS, &w.anim).to_string(),
                        "size" => cycle(SIZES, &w.size).to_string(),
                        "color" => cycle(COLORS, &w.color).to_string(),
                        "appear" => cycle(APPEARS, &w.appear).to_string(),
                        _ => String::new(),
                    };
                    widgets::set_opt(w, key, &v);
                }
                self.settings_changed();
            }
            Act::SEdit => {
                self.close_all();
                self.set_editing(true);
            }
            Act::SResetPos => {
                let id = self.st.sel_widget;
                if let Some(w) = self.st.set.widget_mut(id) {
                    w.x = -1;
                    w.y = -1;
                }
                self.settings_changed();
            }
            Act::DockPin(id, _) => {
                let id = id.clone();
                self.st.set.dock_pins.retain(|p| *p != id);
                self.settings_changed();
            }
            Act::SField(k) => {
                self.st.field_focus = Some(k);
                if *k == "float_apps" && self.st.float_field.text.is_empty() {
                    let p = self.st.set.float_apps.clone();
                    self.st.float_field.set(&p);
                }
                if *k == "cast_hide" && self.st.cast_field.text.is_empty() {
                    let p = self.st.set.cast_hide.clone();
                    self.st.cast_field.set(&p);
                }
                if *k == "kb_layout" && self.st.keys.lay.text.is_empty() {
                    let p = self.st.set.kb_layout.clone();
                    self.st.keys.lay.set(&p);
                }
                if *k == "ws_labels" && self.st.bar_ed.labels.text.is_empty() {
                    let cur = crate::workspaces::cfg(&self.st.set, crate::workspaces::KEY).labels.join(" ");
                    self.st.bar_ed.labels.set(&cur);
                }
                if *k == "weather_city" && self.st.weather_field.text.is_empty() {
                    let p = self.st.set.weather_city.clone();
                    self.st.weather_field.set(&p);
                }
                if *k == "game_apps" && self.st.game_field.text.is_empty() {
                    let p = self.st.set.game_apps.clone();
                    self.st.game_field.set(&p);
                }
                if *k == "shot_dir" && self.st.shot_field.text.is_empty() {
                    let p = self.st.shot_cfg.dir.clone();
                    self.st.shot_field.set(&p);
                }
                if *k == "wall" && self.st.wall_field.text.is_empty() {
                    let p = self.st.set.wallpaper.clone();
                    self.st.wall_field.set(&p);
                }
                if *k == "launcher_img_dir" && self.st.launcher.img_dir_field.text.is_empty() {
                    let p = self.st.set.launcher_img_dir.clone();
                    self.st.launcher.img_dir_field.set(&p);
                }
            }
            _ => return self.wall_click(a) || self.update_click(a),
        }
        self.dirty(&SKind::Modal);
        true
    }

    fn app_icon_next(&mut self) {
        if self.st.apps.is_empty() {
            return;
        }
        let current = self.st.apps.iter().position(|app| app.id == self.st.app_icon_id).unwrap_or(0);
        let app = &self.st.apps[(current + 1) % self.st.apps.len()];
        self.st.app_icon_id.clone_from(&app.id);
        self.st.app_icon_field.set(&app.icon);
        self.st.app_icon_note.clear();
    }

    fn app_icon_apply(&mut self) {
        let Some(app) = self.st.apps.iter().find(|app| app.id == self.st.app_icon_id) else {
            self.st.app_icon_note = crate::tf!("приложение не выбрано", "no app selected", "nenhum app selecionado").to_string();
            return;
        };
        let id = app.id.clone();
        let entered = self.st.app_icon_field.text.trim().to_string();
        if entered.is_empty() {
            self.st.app_icon_note = crate::tf!("введи имя значка или выбери файл SVG/PNG", "enter an icon name or choose an SVG/PNG file", "informe um nome de ícone ou escolha um arquivo SVG/PNG").to_string();
            return;
        }
        let path = if Path::new(&entered).is_absolute() {
            std::fs::canonicalize(&entered).ok()
        } else if !entered.contains('/') && !entered.contains("..") {
            self.res.icons.find(&entered, 48)
        } else {
            None
        };
        let Some(path) = path.filter(|path| aspire_px::icons::load_file(path, 48).is_some()) else {
            self.st.app_icon_note = crate::tf!("значок не найден: укажи установленное имя или файл SVG/PNG", "invalid icon: use an installed name or a valid SVG/PNG file", "ícone inválido: use um nome instalado ou arquivo SVG/PNG válido").to_string();
            return;
        };
        let icon = if Path::new(&entered).is_absolute() { path.to_string_lossy().into_owned() } else { entered };
        self.st.set.app_icons.insert(id, icon);
        self.app_icons_updated();
        self.st.app_icon_note = crate::tf!("значок сохранён для приложения", "icon saved for this app", "ícone salvo para este app").to_string();
    }

    fn app_icon_reset(&mut self) {
        let id = self.st.app_icon_id.clone();
        if id.is_empty() {
            self.st.app_icon_note = crate::tf!("приложение не выбрано", "no app selected", "nenhum app selecionado").to_string();
            return;
        }
        self.st.set.app_icons.remove(&id);
        self.app_icons_updated();
        if let Some(app) = self.st.apps.iter().find(|app| app.id == id) {
            self.st.app_icon_field.set(&app.icon);
        }
        self.st.app_icon_note = crate::tf!("исходный значок восстановлен", "original icon restored", "ícone original restaurado").to_string();
    }

    fn app_icons_updated(&mut self) {
        self.st.set.sanitize();
        self.st.apps = crate::appicons::load(&self.st.set);
        self.st.launcher.refresh(&self.st.apps, &self.st.wm.wins);
        self.settings_changed();
        self.save_now();
    }

    fn app_icon_pick(&mut self) {
        self.close_modal();
        let tx = self.tx.clone();
        let home = aspire_px::paths::home();
        let title = crate::tf!("Выбрать значок SVG/PNG", "Choose an SVG/PNG icon", "Escolher ícone SVG/PNG");
        std::thread::spawn(move || {
            let path = crate::proc::files_pick("open", &home, &["--title", &title, "--filter", "Iconos SVG/PNG|*.svg;*.png"]);
            let _ = tx.send(crate::app::Msg::AppIconPicked(path));
        });
    }

    pub fn app_icon_picked(&mut self, path: Option<String>) {
        if let Some(path) = path {
            self.st.app_icon_field.set(&path);
            self.st.app_icon_note.clear();
            self.st.field_focus = Some("app_icon");
        }
        self.open_settings_tab("launcher");
        self.dirty(&SKind::Modal);
    }

    pub(crate) fn apply_hex(&mut self) {
        let mut h = self.st.hex.text.trim().to_string();
        if !h.starts_with('#') {
            h.insert(0, '#');
        }
        if parse_hex(&h).is_some() {
            self.st.set.accent = h.to_lowercase();
            self.st.set.wall_accent = false;
            self.st.field_focus = None;
            self.leave_yaml(true);
            self.settings_changed();
        }
    }
}
