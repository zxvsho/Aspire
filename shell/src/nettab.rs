// Settings → network: connection, scanning and saved networks through the selected Wi-Fi backend.

use crate::app::State;
use crate::font::PX;
use crate::gfx::R;
use crate::settings::{opt_btn, title};
use crate::ui::{Act, Tone, Ui};

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.sys;
    let mut y = title(ui, b.x, b.y, b.w, &crate::tf!("сейчас", "current", "agora"));

    // resumen de red: dirección y velocidad en vivo
    let sr = R::new(b.x, y, b.w, 34);
    ui.cv.fill(sr, t.surface);
    ui.cv.fill(R::new(sr.x + 10, sr.cy() - 3, 6, 6), if s.online { t.ok } else { t.border });
    let addr = if s.online { s.ip.clone() } else { crate::i18n::tr("нет сети").to_string() };
    ui.text_in(PX, R::new(sr.x + 24, sr.y, 200, sr.h), &addr, if s.online { t.text_hi } else { t.text_faint });
    let rate = crate::tf!("↓ {}/с  ↑ {}/с", "↓ {}/s  ↑ {}/s", "↓ {}/s  ↑ {}/s", crate::sys::rate(s.rx), crate::sys::rate(s.tx));
    ui.text_right(PX, R::new(sr.x, sr.y, sr.w - 10, sr.h), &rate, t.text_dim);
    y += 40;

    if st.net.active.is_empty() {
        let state = if !st.net.loaded { crate::tf!("смотрю…", "checking…", "verificando…") } else if s.online { crate::tf!("сеть через другой интерфейс", "network via another interface", "rede por outra interface") } else { crate::tf!("не подключено", "not connected", "desconectado") };
        ui.text_in(PX, R::new(b.x, y, b.w, 20), &state, t.text_faint);
        y += 26;
    } else {
        for (name, kind, dev) in &st.net.active {
            let r = R::new(b.x, y, b.w, 28);
            ui.cv.fill(r, t.surface_hi);
            ui.cv.fill(R::new(r.x + 10, r.cy() - 3, 6, 6), t.ok);
            ui.text_in(PX, R::new(r.x + 24, r.y, r.w - 160, r.h), name, t.text_hi);
            ui.text_right(PX, R::new(r.x, r.y, r.w - 10, r.h), &format!("{} · {dev}", crate::i18n::tr(kind)), t.text_faint);
            y += 32;
        }
        y += 6;
    }

    // Wi-Fi: conmutador, búsqueda, redes cercanas y entrada de contraseña
    y = title(ui, b.x, y, b.w, &crate::tf!("wi-fi", "Wi-Fi", "Wi-Fi"));
    let backend = match st.set.network_backend.as_str() {
        "iwd" => crate::tf!("iwd · приоритет", "iwd · preferred", "iwd · preferido"),
        "networkmanager" => crate::tf!("NetworkManager · приоритет", "NetworkManager · preferred", "NetworkManager · preferido"),
        _ => crate::tf!("авто · доступный", "automatic · available", "automático · disponível"),
    };
    opt_btn(ui, R::new(b.x, y, b.w - 106, 28), &crate::tf!("служба сети", "network service", "serviço de rede"), &backend, Act::SCycle("network_backend"));
    ui.button(R::new(b.right() - 98, y + 2, 94, 24), "aplicar", "check", Tone::Primary, false, true, Act::SCycle("network_apply"));
    y += 34;
    if st.net.wifi_present {
        let half = (b.w - 20) / 2;
        ui.toggle(R::new(b.x, y, half, 40), "wi-fi", "", st.net.wifi_on, Act::Wifi(!st.net.wifi_on));
        if st.net.wifi_on {
            let x = b.x + half + 20;
            let available = (b.right() - 4 - x).max(0);
            let qr_w = (available / 3).clamp(72, 112).min(available);
            let gap = if available > qr_w { 8 } else { 0 };
            let scan_w = (available - qr_w - gap).max(0);
            ui.button(R::new(x, y + 4, scan_w, 28), "искать сети", "search", Tone::Plain, false, !st.net.busy, Act::WifiRescan);
            ui.button(R::new(x + scan_w + gap, y + 4, qr_w, 28), &crate::tf!("generar QR", "Generate QR", "Gerar QR"), "", Tone::Plain, false, !st.wifi_qr_busy, Act::WifiShare);
        }
        y += 46;
        ui.button(R::new(b.x, y, b.w, 24), &crate::tf!("leer QR de la pantalla…", "Read a QR from the screen…", "Ler QR da tela…"), "camera", Tone::Ghost, false, !st.net.busy, Act::WifiQr);
        y += 30;
        if st.wifi_qr_busy || st.wifi_qr.is_some() || !st.wifi_qr_note.is_empty() {
            if let Some(image) = st.wifi_qr.as_deref() {
                let size = image.w.min(image.h).min(b.w).max(1);
                let rect = R::new(b.x + (b.w - size) / 2, y, size, size);
                ui.cv.pxbox(rect, &crate::gfx::BoxStyle::new(t.code_bg, t.border));
                ui.cv.image(image, rect.x + (size - image.w) / 2, rect.y + (size - image.h) / 2, 1.0);
                y += size + 8;
            }
            if !st.wifi_qr_note.is_empty() {
                ui.text_in(PX, R::new(b.x, y, b.w, 22), &st.wifi_qr_note, if st.wifi_qr_busy { t.text_dim } else if st.wifi_qr.is_some() { t.ok } else { t.warn });
                y += 24;
            }
            if st.wifi_qr.is_some() {
                ui.button(R::new(b.x, y, b.w, 24), &crate::tf!("ocultar QR", "Hide QR", "Ocultar QR"), "close", Tone::Ghost, false, true, Act::WifiQrHide);
                y += 30;
            }
        }
        if !st.net.msg.is_empty() {
            let c = if st.net.busy { t.text_dim } else { t.warn };
            ui.text_in(PX, R::new(b.x, y, b.w, 20), &st.net.msg, c);
            y += 24;
        }
        if st.net.wifi_on {
            if st.net.nets.is_empty() {
                ui.text_in(PX, R::new(b.x, y, b.w, 20), "сетей рядом не видно", t.text_faint);
            } else {
                for n in &st.net.nets {
                    let r = R::new(b.x, y, b.w, 34);
                    ui.cv.fill(r, if n.active { t.surface_hi } else { t.surface });
                    for k in 0..4 {
                        let on = n.signal as i32 > k * 25;
                        ui.cv.fill(R::new(r.x + 10 + k * 4, r.y + 22 - k * 3, 3, 3 + k * 3), if on { if n.active { t.ember } else { t.red } } else { t.border });
                    }
                    let label = if n.active { "отключить" } else { "подключить" };
                    let bw = (ui.w(PX, label) + 20).max(116);
                    let right = r.right() - bw - 14;
                    ui.text_in(PX, R::new(r.x + 34, r.y, (right - r.x - 112).max(80), r.h), &n.ssid, if n.active { t.text_hi } else { t.text });
                    if n.secure {
                        ui.cv.icon("lock", right - 64, r.cy() - 7, 2, if n.known { t.text_dim } else { t.text_faint });
                    }
                    ui.text_right(PX, R::new(r.x, r.y, right - r.x - 10, r.h), &format!("{}%", n.signal), t.text_faint);
                    ui.button(R::new(r.right() - bw - 6, r.y + 4, bw, r.h - 8), label, "", if n.active { Tone::Ghost } else { Tone::Plain }, false, !st.net.busy, Act::WifiNet(n.ssid.clone()));
                    y += 38;
                    if st.wifi_target == n.ssid {
                        let focused = st.field_focus == Some("wifi");
                        ui.field(R::new(b.x + 34, y, b.w - 142, 30), &st.wifi_pass, "пароль", focused, true, Act::SField("wifi"));
                        ui.button(R::new(b.right() - 100, y + 2, 100, 26), "войти", "check", Tone::Primary, false, !st.net.busy, Act::WifiNet(n.ssid.clone()));
                        y += 42;
                    }
                }
            }
        }
    } else {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), &crate::tf!("Wi-Fi адаптер недоступен", "Wi-Fi device is unavailable", "dispositivo Wi-Fi indisponível"), t.text_faint);
    }

}
