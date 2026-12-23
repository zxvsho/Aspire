// La pantalla se bloquea antes de cualquier suspensión: tapa del portátil, `systemctl suspend`, suspensión por temporizador del sistema, y
// no solo desde el menú de energía (lockSleep; idea del fork aspire-lite). El shell mantiene en logind una «diferida»
// bloqueo de suspensión (Inhibit "sleep" "delay"): al irse a dormir, logind envía PrepareForSleep(true) y espera,
// hasta que se suelte (no más de InhibitDelayMaxSec, por defecto 5 s). El hilo pide a la principal bloquear
// la pantalla y suelta el bloqueo cuando el compositor confirmó el bloqueo (ext-session-lock «locked»), o de inmediato,
// si lockSleep está desactivado; después de despertar (PrepareForSleep(false)) lo retoma.
// No hay logind (elogind también tiene ese nombre en el bus) — el hilo simplemente sale.

use crate::app::{App, Msg};
use calloop::channel::Sender;
use std::sync::mpsc;
use std::time::Duration;
use zbus::blocking::{Connection, MessageIterator, Proxy};

/// esperar la confirmación de bloqueo; luego el sueño se libera de todos modos
const WAIT: Duration = Duration::from_secs(3);

fn inhibit(c: &Connection) -> Option<zbus::zvariant::OwnedFd> {
    let p = Proxy::new(c, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager").ok()?;
    let m = p.call_method("Inhibit", &("sleep", "aspire", crate::i18n::tr("запереть экран перед сном"), "delay")).ok()?;
    m.body().deserialize::<zbus::zvariant::OwnedFd>().ok()
}

/// hilo de sueño; devuelve, a dónde lo dirá la principal «bloqueado» (o «bloquear no es necesario»)
pub fn spawn(tx: Sender<Msg>) -> mpsc::Sender<()> {
    let (ack_tx, ack_rx) = mpsc::channel::<()>();
    std::thread::Builder::new()
        .name("sleep".into())
        .spawn(move || {
            let Some(c) = crate::net::system() else { return };
            // solo escuchamos el verdadero logind en la línea del sistema: otro proceso local no fingirá el sueño
            let rule = zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .sender("org.freedesktop.login1")
                .and_then(|b| b.path("/org/freedesktop/login1"))
                .and_then(|b| b.interface("org.freedesktop.login1.Manager"))
                .and_then(|b| b.member("PrepareForSleep"))
                .map(|b| b.build());
            let Ok(rule) = rule else { return };
            let Ok(it) = MessageIterator::for_match_rule(rule, &c, Some(8)) else { return };
            let mut fd = inhibit(&c);
            if fd.is_none() {
                return;
            }
            for m in it {
                let Ok(m) = m else { continue };
                let Ok(start) = m.body().deserialize::<bool>() else { continue };
                if start {
                    // las confirmaciones de repeticiones anteriores — no importan
                    while ack_rx.try_recv().is_ok() {}
                    if tx.send(Msg::PrepareSleep).is_err() {
                        return;
                    }
                    let _ = ack_rx.recv_timeout(WAIT);
                    // liberar: logind continuará durmiendo
                    fd = None;
                } else if fd.is_none() {
                    fd = inhibit(&c);
                }
            }
            drop(fd);
        })
        .ok();
    ack_tx
}

impl App {
    /// el sistema duerme: bloquear la pantalla (si está configurado); ya bloqueada — liberar el sueño de inmediato
    pub fn prepare_sleep(&mut self) {
        if !self.st.set.lock_sleep || self.st.locked {
            self.sleep_locked();
            return;
        }
        self.lock_now();
        // bloquear no fue posible (otra pantalla de bloqueo ya mantiene la sesión) — no molestar el sueño
        if !self.st.locked {
            self.sleep_locked();
        }
    }

    /// pantalla bloqueada (el compositor lo confirmó) o no habrá bloqueo: el hilo de sueño libera la bloqueo
    pub fn sleep_locked(&mut self) {
        if let Some(a) = &self.sleep_ack {
            let _ = a.send(());
        }
    }
}
