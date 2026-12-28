// Clics y rueda: zona bajo el cursor → acción. Botón izquierdo: acción principal; derecho: menú o secundaria;
// botón central: tercera acción (cerrar o minimizar ventana). La rueda controla volumen, espacios de trabajo y meses.

use crate::app::{App, Modal, SKind};
use crate::gfx::R;
use crate::ui::Act;
use crate::{audio, net};

const LMB: u32 = 0x110;
pub const RMB: u32 = 0x111;
const MMB: u32 = 0x112;

impl App {
    /// Calcula dónde abrir un popup: centro de la zona en coordenadas del monitor.
    fn anchor(&self, sid: u32, zone: R) -> (String, i32, i32) {
        let s = self.surfs.get(&sid);
        let out = s.map(|s| s.output.clone()).unwrap_or_else(|| self.focus_out());
        let (mx, my) = s.map(|s| s.margin).unwrap_or((0, 0));
        (out, mx + zone.x + zone.w / 2, my + zone.bottom())
    }

    /// Calcula dónde colocar el menú de un elemento de la barra (ventana del espacio o icono de bandeja): debajo de una barra superior,
    /// encima de una inferior (open_menu lo ajustará) o al lado de una barra lateral; ax y ay proceden de anchor.
    fn bar_menu_at(&self, out: &str, zone: R, ax: i32, ay: i32) -> (i32, i32) {
        let (_, br, _, bl) = self.bar_reserve(out);
        if bl > 0 {
            (bl + 4, ay - zone.h)
        } else if br > 0 {
            (i32::MAX / 2, ay - zone.h)
        } else if crate::bar::low(&self.st.set) {
            (ax - 20, ay)
        } else {
            (ax - 20, self.bar_bottom(out) + 2)
        }
    }

    pub fn on_click(&mut self, a: Act, button: u32, sid: u32, zone: R, _double: bool) {
        let kind = self.surf_kind(sid);
        // Clic fuera del popup o del menú.
        if kind == Some(SKind::Catcher) {
            self.close_popup();
            self.close_menu();
            return;
        }
        if self.settings_click(&a) {
            return;
        }
        let (out, ax, ay) = self.anchor(sid, zone);
        match a {
            Act::Block => {
                if self.st.field_focus.is_some() && kind != Some(SKind::Modal) {
                    self.st.field_focus = None;
                }
            }
            Act::CloseModal => {
                // La cruz del asistente no lo cierra inmediatamente; un clic accidental no debe hacer perder los ajustes.
                if self.st.welcome.is_some() {
                    self.welcome_ask();
                } else {
                    self.close_modal();
                }
            }
            // ── Selector de fondos ──────────────────────────────────────────
            Act::WallPick(i) => self.walls_pick(i),
            Act::WallsStep(d) => self.walls_step(d),
            Act::WallsBack => self.walls_back(),
            Act::WallsDir => self.walls_ask(true),
            Act::WallsFile => self.walls_ask(false),
            // ── Barra ───────────────────────────────────────────────────────
            Act::Launcher => self.toggle_modal(Modal::Launcher, button == RMB),
            Act::Plug(cmd) => App::sh(&cmd),
            Act::NightToggle => self.night_toggle(),
            Act::ReplySend => self.reply_send(),
            Act::Power => self.toggle_modal(Modal::Power, false),
            Act::Settings => self.toggle_modal(Modal::Settings, false),
            Act::Ws(id) => self.ws_click(Some(id), 0, button, &out),
            Act::WsAt(idx) => self.ws_click(None, idx, button, &out),
            Act::Task(id) => match button {
                RMB => {
                    let (x, y) = if kind == Some(SKind::Bar) { self.bar_menu_at(&out, zone, ax, ay) } else { (ax - 20, ay + 2) };
                    self.open_window_menu(id, &out, x, y)
                }
                MMB => self.st.wm.close_window(id),
                _ => self.st.wm.focus_window(id),
            },
            Act::Tray(svc) => {
                let Some(it) = self.st.tray.iter().find(|t| t.service == svc) else { return };
                let (bus, path, menu, is_menu) = (it.bus.clone(), it.path.clone(), it.menu.clone(), it.is_menu);
                // Menú de la aplicación: debajo del icono de la barra o de su fila en el popup de bandeja.
                let in_popup = kind == Some(SKind::Popup);
                self.tray_anchor = Some(if in_popup {
                    (out.clone(), ax - zone.w / 2 + 8, ay + 2)
                } else {
                    let (x, y) = self.bar_menu_at(&out, zone, ax, ay);
                    (out.clone(), x, y)
                });
                if button == RMB || (button == LMB && is_menu) {
                    if !menu.is_empty() {
                        crate::dbus::tray_menu(&svc, &bus, &menu, self.tx.clone());
                    } else {
                        crate::dbus::tray_call(&bus, &path, "ContextMenu", ax, ay);
                    }
                } else {
                    crate::dbus::tray_call(&bus, &path, if button == MMB { "SecondaryActivate" } else { "Activate" }, ax, ay);
                    // La aplicación abrió su ventana; el popup de bandeja ya cumplió su función.
                    if in_popup {
                        self.close_popup();
                    }
                }
            }
            Act::Kb => self.st.wm.act(serde_json::json!({"SwitchLayout": {"layout": "Next"}})),
            Act::Popup(k) => match (k, button) {
                ("sound", RMB) => audio::toggle_mute(),
                ("sound", MMB) => self.open_settings_tab("sound"),
                // Música: botón derecho pausa/reproduce; botón central pasa a la siguiente pista.
                ("media", RMB) => self.media_ctl("play-pause"),
                ("media", MMB) => self.media_ctl("next"),
                ("net", RMB) => self.open_settings_tab("net"),
                ("bt", RMB) => self.open_settings_tab("bt"),
                ("cal", RMB) => {
                    self.st.set.dnd = !self.st.set.dnd;
                    self.settings_changed();
                }
                ("sys", RMB) => self.open_sysmon(),
                ("profile", RMB) => self.prof_step(1),
                // El botón del centro de control lo cierra desde cualquiera de sus páginas.
                ("control", _) => self.toggle_control(&out, (ax, ay - zone.h / 2)),
                _ => self.open_popup(k, &out, (ax, ay - zone.h / 2)),
            },
            // ── Lanzador y energía ───────────────────────────────────────────
            Act::LRun(i) => {
                if button == RMB {
                    self.launcher_pin(i);
                } else {
                    self.launcher_run(i);
                }
            }
            // Portapapeles: el clic selecciona una fila (vista previa a la derecha); Enter copia el elemento.
            Act::LSelect(i) => {
                let l = &mut self.st.launcher;
                if i < l.items.len() {
                    l.cur = i;
                    l.keep_visible();
                }
                self.st.launcher.preview_start(self.tx.clone());
                self.dirty(&SKind::Modal);
            }
            Act::LPin(i) => self.launcher_pin(i),
            Act::LDel(i) => self.launcher_del(i),
            Act::LWipe => self.launcher_wipe(),
            Act::PowerDo(i) => self.power_do(i),
            // ── Menú ────────────────────────────────────────────────────────
            Act::Menu(i) => self.menu_pick(i),
            Act::MenuBack => self.menu_pick(0),
            // ── Popups ──────────────────────────────────────────────────────
            Act::CalMonth(d) => {
                self.st.cal_month = if d == 0 { 0 } else { self.st.cal_month + d };
            }
            Act::VolSlider | Act::MicSlider | Act::AppVol(_) | Act::CtlVol | Act::CtlBright | Act::Bright(_) => {}
            Act::CtlPage(k) => self.control_page(k),
            Act::CtlBack => self.control_back(),
            Act::BarBg => match button {
                RMB => {
                    // En una barra lateral, coloca el panel frente al punto del clic, no junto al inicio de la barra.
                    let at = match self.ptr {
                        // La zona de fondo cubre toda la barra: punto del clic = esquina de la zona + posición del cursor dentro de ella.
                        Some((p, x, y)) if p == sid => (ax - zone.w / 2 - zone.x + x as i32, ay - zone.bottom() + y as i32),
                        _ => (ax, ay - zone.h / 2),
                    };
                    self.toggle_control(&out, at)
                }
                _ => self.close_popup(),
            },
            Act::LockNow => {
                self.close_popup();
                self.lock_now();
            }
            Act::VolMute => audio::toggle_mute(),
            Act::MicMute => audio::toggle_mic(),
            Act::AppMute(i) => audio::mute_stream(i),
            Act::StreamSink(i) => {
                let sinks = &self.st.audio.sinks;
                if sinks.len() > 1 {
                    let cur = self.st.audio.streams.iter().find(|s| s.idx == i).map(|s| s.sink);
                    let pos = cur.and_then(|c| sinks.iter().position(|d| d.idx == c)).unwrap_or(0);
                    let next = &sinks[(pos + 1) % sinks.len()];
                    audio::move_stream(i, &next.name);
                }
            }
            Act::Sink(name) => audio::set_sink(&name),
            Act::SinkPort(sink, port) => audio::set_port(&sink, &port),
            Act::Source(name) => audio::set_source(&name),
            Act::MediaPlay => self.media_ctl("play-pause"),
            Act::MediaNext => self.media_ctl("next"),
            Act::MediaPrev => self.media_ctl("previous"),
            // Cabecera del popup de música: botón izquierdo selecciona el siguiente reproductor; derecho, el anterior.
            Act::MediaPlayer => self.media_step(if button == RMB { -1 } else { 1 }),
            Act::MediaView => self.media_view_next(),
            Act::Wifi(on) => net::wifi_cmd(on, self.tx.clone(), self.st.net.clone()),
            Act::WifiNet(ssid) => self.wifi_connect(&ssid),
            Act::WifiShare => {
                self.st.wifi_qr = None;
                self.st.wifi_qr_busy = true;
                self.st.wifi_qr_note = crate::tf!("готовлю QR…", "Preparing Wi-Fi QR…", "Preparando QR de Wi-Fi…").to_string();
                net::wifi_share(self.tx.clone(), self.st.net.backend.clone());
            }
            Act::WifiQrHide => {
                self.st.wifi_qr = None;
                self.st.wifi_qr_note.clear();
                self.st.wifi_qr_busy = false;
            }
            Act::WifiQr => net::wifi_qr(self.tx.clone(), self.st.net.clone()),
            Act::WifiRescan => {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(crate::app::Msg::Net(net::query_wifi(true)));
                });
            }
            Act::BtPower(on) => net::bt_power(&self.st.bt.adapter.clone(), on, self.tx.clone()),
            Act::BtDev(path) => {
                let Some(d) = self.st.bt.devices.iter().find(|d| d.path == path).cloned() else { return };
                net::bt_toggle_dev(d, self.tx.clone(), self.st.bt.clone());
            }
            Act::BtScan => net::bt_scan(&self.st.bt.adapter.clone(), self.tx.clone()),
            Act::BtForget(path) => net::bt_forget(&self.st.bt.adapter.clone(), &path, self.tx.clone(), self.st.bt.clone()),
            Act::CastStop(id) => self.st.wm.act(serde_json::json!({"StopCast": {"session_id": id}})),
            Act::CastPick => self.cast_pick(),
            Act::OpenTab(tab) => {
                self.close_popup();
                if tab == "bar" {
                    self.st.bar_ed.page = 1;
                }
                self.open_settings_tab(tab);
            }
            a @ (Act::BakSave | Act::BakOutside | Act::BakSchedule | Act::BakKeep | Act::BakSure(_) | Act::BakRestore(_) | Act::BakExport(_) | Act::BakDelete(_) | Act::BakImport) => self.bak_click(a),
            Act::BtSettings => {
                self.close_popup();
                self.open_settings_tab("bt");
            }
            Act::Dnd => {
                self.st.set.dnd = !self.st.set.dnd;
                // modo no molestar manda el sistema de color del shell, fuera del tema .yaml/guardado
                if self.st.set.use_yaml {
                    self.st.set.use_yaml = false;
                    for k in self.st.set.yaml_colors.keys().cloned().collect::<Vec<String>>() {
                        self.st.set.colors.remove(&k);
                    }
                }
                self.settings_changed();
            }
            Act::NotifClear => {
                for id in self.st.notifs.history.iter().map(|n| n.id).collect::<Vec<_>>() {
                    crate::dbus::notif_closed(id, 2);
                }
                self.st.notifs.history.clear();
                self.st.notifs.popups.clear();
                self.st.notifs.leaving.clear();
                self.sync_notifs();
                self.resize_popup();
            }
            Act::NotifDel(id) => {
                self.st.notifs.remove(id, kind == Some(SKind::Popup));
                crate::dbus::notif_closed(id, 2);
                self.sync_notifs();
            }
            Act::NotifAct(id, key) if key == "inline-reply" => self.reply_open(id),
            Act::NotifAct(id, key) => {
                if !self.update_note_action(id) {
                    crate::dbus::notif_action(id, &key);
                }
                self.st.notifs.remove(id, false);
                crate::dbus::notif_closed(id, 2);
                self.sync_notifs();
            }
            Act::NotifClick(id) => {
                if button == RMB {
                    self.st.notifs.remove(id, false);
                    crate::dbus::notif_closed(id, 2);
                    self.sync_notifs();
                } else {
                    self.notif_click(id, true);
                    if kind == Some(SKind::Popup) {
                        self.close_popup();
                    }
                }
            }
            Act::DockDrag(i) => self.dock_click(i, button, sid, zone),
            Act::DockLauncher => self.toggle_modal(Modal::Launcher, button == RMB),
            Act::DockTrash => App::open_dir("trash:///".into()),
            Act::SysMon => {
                self.close_all();
                self.open_sysmon();
            }
            // ── Widgets ────────────────────────────────────────────────────
            Act::WDrag(id) | Act::WMenu(id) => {
                if button == RMB || matches!(a, Act::WMenu(_)) {
                    self.open_widget_menu(id);
                }
            }
            Act::EditDone => self.set_editing(false),
            Act::LockField => {}
            Act::Prof(p) => self.prof_set(p),
            Act::CameraBlock(block) => self.camera_block_request(block),
            Act::Disp(_) | Act::DispSel(_) | Act::DispDrag(_) => self.disp_click(&a),
            _ => {}
        }
        self.dirty_all();
    }

    pub fn on_wheel(&mut self, a: Act, d: i32) {
        let up = d < 0;
        match a {
            Act::Popup("sound" | "media") | Act::VolSlider | Act::VolMute => audio::step_volume(if up { 1 } else { -1 }),
            Act::WallPick(_) | Act::WallsScroll => self.walls_scroll(if up { -1 } else { 1 }),
            // Controles deslizantes del centro de control: paso del 5 %.
            Act::CtlVol => audio::step_volume(if up { 1 } else { -1 }),
            // Brillo: la rueda sobre el módulo de barra, el control del centro o el popup cambia en pasos del 5 %.
            Act::CtlBright | Act::Popup("bright") => self.bright_cmd(if up { "up" } else { "down" }),
            Act::Bright(-1) => {
                if let Some(v) = self.st.bright {
                    self.control_drag(&Act::CtlBright, (v + if up { 0.05 } else { -0.05 }).clamp(0.0, 1.0));
                }
            }
            Act::Bright(i) => {
                if let Some(v) = self.st.ddc.mons.get(i as usize).map(|m| m.val) {
                    self.ddc_drag(i as usize, v + if up { 0.05 } else { -0.05 });
                }
            }
            Act::MicSlider | Act::MicMute => {
                let v = (self.st.audio.mic + if up { 0.05 } else { -0.05 }).clamp(0.0, 1.0);
                audio::set_mic(v);
            }
            Act::AppVol(i) | Act::AppMute(i) => {
                if let Some(s) = self.st.audio.streams.iter().find(|s| s.idx == i) {
                    audio::set_stream(i, (s.vol + if up { 0.05 } else { -0.05 }).clamp(0.0, 1.0));
                }
            }
            Act::Ws(_) | Act::WsAt(_) => self.ws_wheel(up),
            Act::SWs(k, _) if !matches!(k, "icons" | "scroll" | "rmb_move" | "blink" | "reset" | "labels_apply") => self.ws_set(k, if up { 1 } else { -1 }),
            Act::DockDrag(i) => self.dock_wheel(i, up),
            Act::Popup("profile") | Act::Prof(_) => self.prof_step(if up { -1 } else { 1 }),
            Act::Kb => self.st.wm.act(serde_json::json!({"SwitchLayout": {"layout": if up { "Prev" } else { "Next" }}})),
            Act::CalMonth(_) | Act::Popup("cal") => {
                self.st.cal_month += if up { -1 } else { 1 };
                self.dirty(&SKind::Popup);
            }
            Act::LRun(_) | Act::LSelect(_) => {
                let n = self.st.launcher.items.len();
                if n > 0 {
                    let grid = !self.st.launcher.clip && self.st.launcher.cols > 1;
                    let step = if grid { self.st.launcher.cols.max(1) as i32 } else { 1 };
                    let c = self.st.launcher.cur as i32 + if up { -step } else { step };
                    self.st.launcher.cur = c.clamp(0, n as i32 - 1) as usize;
                    self.st.launcher.keep_visible();
                    self.st.launcher.preview_start(self.tx.clone());
                    self.dirty(&SKind::Modal);
                }
            }
            Act::ClipPrev => {
                // Desplaza el texto de la vista previa del portapapeles; el límite depende de la altura del párrafo.
                let l = &mut self.st.launcher;
                let delta = if up { -48 } else { 48 };
                let max = match &l.preview {
                    Some(crate::launcher::Preview::Text(s)) => {
                        let w = crate::launcher::clip_preview_w(crate::launcher::CLIP_SIZE.0 - 8);
                        let view_h = crate::launcher::CLIP_SIZE.1 - 10 - crate::launcher::CLIP_PAD * 2 - 30;
                        (self.res.fonts.wrap_height(crate::font::PX, s, w, usize::MAX) - view_h).max(0)
                    }
                    _ => 0,
                };
                l.preview_scroll = (l.preview_scroll + delta).clamp(0, max);
                self.dirty(&SKind::Modal);
            }
            Act::Tray(svc) => {
                if let Some(it) = self.st.tray.iter().find(|t| t.service == svc) {
                    crate::dbus::tray_call(&it.bus, &it.path, "Scroll", if up { -120 } else { 120 }, 0);
                }
            }
            Act::SSlider(key, from, to, seg) => {
                let cur = crate::prefs::settings_get_f32(&self.st.set, key);
                let step = (to - from) / seg as f32;
                self.slider_set(key, (cur + if up { step } else { -step }).clamp(from, to));
            }
            Act::SNum(k, _) => {
                self.st.set.step_num(k, if up { 1 } else { -1 });
                self.settings_changed();
            }
            _ => {}
        }
    }

    /// Inicia la primera aplicación gráfica disponible o, en su defecto, una herramienta de terminal. En sistemas nuevos
    /// puede que nm-connection-editor y blueman no estén instalados, mientras que nmtui y bluetoothctl suelen venir con los servicios.
    fn open_tool(gui: &[&str], tui: &[&str]) -> bool {
        if let Some(g) = gui.iter().find(|b| crate::doctor::which(b)) {
            App::spawn(&[g.to_string()]);
            return true;
        }
        let Some(bin) = tui.iter().find(|b| crate::doctor::which(b)) else { return false };
        App::spawn(&crate::proc::in_term(vec![bin.to_string()]));
        true
    }

    fn open_sysmon(&self) {
        let _ = App::open_tool(&[], &["btop", "htop", "top"]);
    }
}

