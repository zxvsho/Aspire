// Mensajes de hilos (Msg): datos de fuentes (compositor, sonido, red, D-Bus, escaneos) llegan aquí y
// se depositan en State; lo que cambió se marca para redibujar.

use crate::app::*;
use crate::{dbus, wm};
use std::time::Duration;

fn beat_pulse(previous: f32, bass: f32, pulse: f32) -> f32 {
    if bass > 0.42 && bass - previous > 0.16 { 1.0 } else { pulse * 0.84 }
}

impl App {
    // ── mensajes de hilos ─────────────────────────────────────────────────────
    pub(crate) fn on_msg(&mut self, m: Msg) {
        match m {
            Msg::Wm(v) => {
                let layout_only = v.get("WindowLayoutsChanged").is_some();
                // primera lista completa de ventanas: solo ahora se ve lo que ya está abierto
                let full_list = v.get("WindowsChanged").is_some();
                let evs = self.st.wm.handle(v);
                let mut casts = false;
                for e in evs {
                    match e {
                        wm::Ev::KbSwitched => self.show_osd("layout"),
                        wm::Ev::NewWindow(id) => self.on_new_window(id),
                        wm::Ev::Casts => casts = true,
                        wm::Ev::Changed => {}
                    }
                }
                if casts {
                    self.casts_changed();
                }
                if !layout_only {
                    self.st.session.dirty = true;
                }
                if full_list {
                    self.session_restore();
                }
                self.game_sync();
                    if !layout_only {
                    self.sync_dock();
                    // las ventanas y los espacios de trabajo son visibles solo en la barra y el dock: los widgets y las ventanas emergentes no las dibujan,
                    // y los eventos del compositor llegan en cada cambio de foco
                    self.dirty_where(|k| matches!(k, SKind::Bar | SKind::Dock));
                }
            }
            Msg::Ipc(cmd) => self.ipc(&cmd),
            Msg::Caffeine(active) => {
                self.st.caffeine = active;
                if self.st.modal == Some(Modal::Power) {
                    self.dirty(&SKind::Modal);
                }
            }
            Msg::Audio(a) => {
                let touched = self.st.audio.ready && (a.volume != self.st.audio.volume || a.muted != self.st.audio.muted);
                self.st.audio = a;
                if touched && self.st.started.elapsed() > Duration::from_millis(2500) {
                    self.show_osd("volume");
                }
                let tab = self.st.modal == Some(Modal::Settings) && self.st.stab == "sound";
                self.dirty_where(|k| matches!(k, SKind::Bar | SKind::Popup | SKind::Osd) || (tab && *k == SKind::Modal));
            }
            Msg::Viz(v) => {
                // ~60 veces por segundo: redibujar solo lo que tiene ecualizador (ventana emergente con reproductor,
                // widget de música, barra con módulo media), no todos los bares y widgets en todos los monitores
                if v.is_empty() {
                    self.st.viz_peaks.clear();
                    self.st.viz_bass = 0.0;
                    self.st.viz_beat = 0.0;
                } else if self.st.viz_peaks.len() != v.len() {
                    self.st.viz_peaks.clone_from(&v);
                } else {
                    for (peak, level) in self.st.viz_peaks.iter_mut().zip(&v) {
                        *peak = level.max(*peak * 0.985);
                    }
                }
                if !v.is_empty() {
                    let bass = v.iter().take(4).sum::<f32>() / v.len().min(4).max(1) as f32;
                    self.st.viz_beat = beat_pulse(self.st.viz_bass, bass, self.st.viz_beat);
                    self.st.viz_bass = bass;
                }
                self.st.viz = v;
                let (s, pop) = (&self.st.set, crate::popups::shows_viz(&self.st));
                let bar = s.on_bar("media") && s.media_viz != "off";
                let ws: Vec<u32> = s.widgets.iter().filter(|w| w.on && matches!(w.kind.as_str(), "media" | "poster" | "strip" | "viz" | "scene")).map(|w| w.id).collect();
                self.dirty_where(|k| match k {
                    SKind::Popup => pop,
                    SKind::Bar => bar,
                    SKind::Widget(id) => ws.contains(id),
                    _ => false,
                });
            }
            Msg::Media(m) => self.media_got(m),
            Msg::Players(l) => self.media_players(l),
            Msg::Themes(l, note, applied) => self.themes_listed(l, note, applied),
            Msg::Weather(w) => self.weather_got(w),
            Msg::Backups(l, r) => self.bak_got(l, r),
            Msg::Lyrics(l) => {
                // respuesta al tema anterior — no corresponde
                if l.key == self.st.lyrics.key {
                    self.st.lyrics = l;
                    // no hay texto — la ventana emergente muestra la portada, y el ecualizador necesita sonido
                    self.viz_sync();
                    self.dirty(&SKind::Popup);
                }
            }
            Msg::Picked(result) => self.dropped(result),
            Msg::Art(url, img) => {
                self.st.art.insert(url, img.map(aspire_px::photo::Photo::new));
                self.dirty_where(|k| matches!(k, SKind::Popup | SKind::Widget(_)));
            }
            Msg::Notif(n) => self.on_notif(n),
            Msg::Update(i) => self.on_update(i),
            Msg::NotifClose(id) => {
                self.st.notifs.remove(id, false);
                self.sync_notifs();
                // según la especificación: cerrado mediante CloseNotification
                dbus::notif_closed(id, 3);
            }
            Msg::Tray(e) => {
                dbus::apply(&mut self.st.tray, e);
                self.dirty(&SKind::Bar);
                if self.st.popup_is("tray") {
                    self.dirty(&SKind::Popup);
                }
            }
            Msg::TrayMenu(svc, items) => self.open_tray_menu(&svc, items),
            Msg::Net(n) => {
                let tab = self.st.modal == Some(Modal::Settings) && self.st.stab == "net";
                // la red pidió contraseña — el campo debajo de ella, el cursor en él
                if !n.ask.is_empty() && (self.st.popup_is("net") || tab) {
                    self.st.wifi_target = n.ask.clone();
                    self.st.wifi_pass.wipe();
                    self.st.field_focus = Some("wifi");
                }
                self.st.net = n;
                self.dirty_where(|k| matches!(k, SKind::Popup | SKind::Bar) || (tab && *k == SKind::Modal));
            }
            Msg::Bt(mut b) => {
                // las señales de BlueZ no saben si va un emparejamiento: mantenemos su estado hasta la respuesta
                if !b.op {
                    b.msg = std::mem::take(&mut self.st.bt.msg);
                    b.busy = std::mem::take(&mut self.st.bt.busy);
                }
                self.bt_turned_on(&b);
                self.st.bt = b;
                let widget = self.st.set.widgets.iter().any(|w| w.on && w.kind == "bt");
                let tab = self.st.modal == Some(Modal::Settings) && self.st.stab == "bt";
                self.dirty_where(|k| matches!(k, SKind::Popup | SKind::Bar) || (widget && matches!(k, SKind::Widget(_))) || (tab && *k == SKind::Modal));
            }
            Msg::Bright(v, show) => {
                self.st.bright = Some(v);
                self.dirty_where(|k| matches!(k, SKind::Popup | SKind::Bar));
                // en el panel de control y en la ventana emergente de brillo el deslizador ya está a la vista — el OSD encima sobra
                if show && self.st.set.osd_bright && !self.st.popup_is("control") && !self.st.popup_is("bright") {
                    self.show_osd("bright");
                }
            }
            Msg::WifiQr(result) => {
                self.st.wifi_qr_busy = false;
                if self.st.modal != Some(Modal::Settings) || self.st.stab != "net" {
                    return;
                }
                match result {
                    Ok(image) => {
                        self.st.wifi_qr = Some(std::rc::Rc::new(image));
                        self.st.wifi_qr_note = crate::tf!("QR para compartir la red conectada", "Scan this QR to share the connected Wi-Fi", "Escanea este QR para compartir el Wi-Fi conectado").to_string();
                    }
                    Err(error) => {
                        self.st.wifi_qr = None;
                        self.st.wifi_qr_note = error;
                    }
                }
                self.dirty(&SKind::Modal);
            }
            Msg::Ddc(d) => self.ddc_found(d),
            Msg::DdcVal(bus, v) => {
                if let Some(m) = self.st.ddc.mons.iter_mut().find(|m| m.bus == bus) {
                    m.val = v;
                    self.dirty_where(|k| matches!(k, SKind::Popup | SKind::Bar));
                }
            }
            Msg::Mic(v) => {
                // el módulo se retiró mientras el hilo preguntaba — no mostrar
                let v = if crate::audio::WANT_REC.load(std::sync::atomic::Ordering::Relaxed) { v } else { vec![] };
                if v != self.st.mic {
                    self.st.mic = v;
                    self.privacy_dirty();
                }
            }
            Msg::Camera(v) => {
                if v != self.st.camera {
                    self.st.camera = v;
                    self.privacy_dirty();
                }
            }
            Msg::CameraBlock(result) => {
                self.st.camera_block_pending = false;
                let body = match result {
                    Ok(true) => crate::tf!("камера заблокирована", "Camera blocked; software block persists", "Câmera bloqueada; bloqueio por software persistente"),
                    Ok(false) => crate::tf!("камера разблокирована", "Camera unblocked", "Câmera desbloqueada"),
                    Err(error) => error,
                };
                self.toast_note(&crate::tf!("приватность камеры", "Camera privacy", "Privacidade da câmera"), &body);
                self.dirty(&SKind::Modal);
            }
            Msg::CastWho(stream, who) => {
                if let Some(c) = self.st.wm.casts.iter_mut().find(|c| c.stream == stream) {
                    c.who = who;
                    self.privacy_dirty();
                }
            }
            Msg::PrepareSleep => self.prepare_sleep(),
            Msg::Pam(ok) => self.on_pam(ok),
            Msg::Prof(p) => self.on_prof(p),
            Msg::Clip(lines) => {
                self.st.launcher.clip_lines = lines;
                self.st.launcher.refresh(&self.st.apps, &self.st.wm.wins);
                if self.st.modal == Some(Modal::Launcher) {
                    self.st.launcher.thumbs_start(self.tx.clone());
                    self.st.launcher.preview_start(self.tx.clone());
                }
                self.dirty(&SKind::Modal);
            }
            Msg::ClipPreview(key, data) => {
                if self.st.modal == Some(Modal::Launcher) && self.st.launcher.clip && key == self.st.launcher.preview_key {
                    self.st.launcher.preview = data;
                    self.dirty(&SKind::Modal);
                }
            }
            Msg::ClipThumb(k, img) => {
                if self.st.modal == Some(Modal::Launcher) {
                    self.st.launcher.thumbs.insert(k, img);
                    if self.st.launcher.clip {
                        self.dirty(&SKind::Modal);
                    }
                }
            }
            Msg::LauncherBanner(gen, img) => {
                if self.st.modal == Some(Modal::Launcher) && !self.st.launcher.clip && self.st.set.launcher_style == "style5" && gen == self.st.launcher.bgen {
                    self.st.launcher.banner = img;
                    self.dirty(&SKind::Modal);
                }
            }
            Msg::Plugin(id, p) => {
                if self.st.plugins.shown.get(&id) != Some(&p) {
                    self.st.plugins.shown.insert(id, p);
                    self.dirty(&SKind::Bar);
                }
            }
            Msg::LFiles(q, found) => {
                self.st.launcher.files = (q, found);
                if self.st.modal == Some(Modal::Launcher) {
                    self.st.launcher.refresh(&self.st.apps, &self.st.wm.wins);
                    self.dirty(&SKind::Modal);
                }
            }
            Msg::Wall(n, prepared, outputs) => self.wall_ready(n, prepared, outputs),
            Msg::WallFrame(n, frame) => self.wall_frame(n, frame),
            Msg::ThemeWave(n, images) => self.theme_wave_shot(n, images),
            Msg::WallsListed(gen, dir, files, more) => self.walls_listed(gen, dir, files, more),
            Msg::WallThumb(gen, i, carousel, img) => self.walls_thumb(gen, i, carousel, img),
            Msg::WallsAsked(folder, got, back) => self.walls_asked(folder, got, back),
            Msg::WallDir(got) => self.wall_dir_picked(got),
            Msg::ShotDir(got) => self.shot_dir_picked(got),
            Msg::LauncherDir(got) => self.launcher_dir_picked(got),
            Msg::Base16Picked(path) => self.theme_base16_picked(path),
            Msg::AppIconPicked(path) => self.app_icon_picked(path),
            Msg::Theme => {
                self.theme_wave_recolored();
                self.sync_wall();
                self.res.icons.drop_cache();
                self.st.restyle = crate::restyle::load();
                self.dirty(&SKind::Modal);
            }
            Msg::Install(e) => self.on_install(e),
            Msg::Restyled => {
                self.st.restyle = crate::restyle::load();
                self.dirty(&SKind::Modal);
            }
            Msg::Sets(b) => {
                self.st.sets_busy = false;
                // los ajustes ya se cerraron — no hacen falta vistas previas
                if self.st.modal == Some(Modal::Settings) {
                    self.st.sets = Some(*b);
                    self.dirty(&SKind::Modal);
                }
            }
            Msg::SetAdded(r) => self.sets_added(r),
            Msg::FontFiles(result) => self.font_files_done(result),
        }
    }

    pub(crate) fn on_new_window(&mut self, id: u64) {
        // Restore the saved position for an application started by session recovery.
        self.session_place(id);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn beat_pulse_triggers_on_bass_onset_then_fades() {
        assert_eq!(super::beat_pulse(0.1, 0.5, 0.2), 1.0);
        assert!((super::beat_pulse(0.5, 0.51, 1.0) - 0.84).abs() < 0.001);
    }
}

impl App {
    /// bluetooth acaba de encenderse (o el shell lo encontró encendido por primera vez al iniciar sesión): volver a conectar
    /// dispositivos emparejados de confianza, si así está configurado (btReconnect, #36). El reinicio del shell
    /// (msg restart) — también «por primera vez», por lo que una vez por sesión — mediante la marca en XDG_RUNTIME_DIR
    fn bt_turned_on(&mut self, b: &crate::net::BtState) {
        if !self.st.set.bt_reconnect || !b.powered {
            return;
        }
        let was = &self.st.bt;
        let turned_on = was.present && !was.powered;
        let first = !was.present && {
            let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from);
            dir.is_some_and(|d| std::fs::OpenOptions::new().write(true).create_new(true).open(d.join("aspire-bt-reconnected")).is_ok())
        };
        if turned_on || first {
            crate::net::bt_reconnect(b.devices.iter().filter(|d| d.reconnectable()).map(|d| d.path.clone()).collect(), self.tx.clone());
        }
    }
}
