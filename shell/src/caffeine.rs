// Inhibición de inactividad en logind mientras el modo «no suspender» está activo.
// El descriptor vive en este hilo y se cierra al apagar el modo o terminar la shell.

use crate::app::Msg;
use calloop::channel::Sender;
use std::sync::mpsc;
use zbus::blocking::{Connection, Proxy};

fn inhibit(c: &Connection) -> Option<zbus::zvariant::OwnedFd> {
    let p = Proxy::new(
        c,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .ok()?;
    let m = p
        .call_method(
            "Inhibit",
            &("idle", "aspire-shell", crate::i18n::tr("не спать"), "block"),
        )
        .ok()?;
    m.body().deserialize::<zbus::zvariant::OwnedFd>().ok()
}

pub fn spawn(tx: Sender<Msg>) -> mpsc::Sender<bool> {
    let (toggle, rx) = mpsc::channel::<bool>();
    let _ = std::thread::Builder::new()
        .name("caffeine".into())
        .spawn(move || {
            let Some(connection) = crate::net::system() else {
                return;
            };
            let mut fd = None;
            while let Ok(enabled) = rx.recv() {
                if enabled {
                    if fd.is_none() {
                        fd = inhibit(&connection);
                    }
                } else {
                    fd = None;
                }
                if tx.send(Msg::Caffeine(fd.is_some())).is_err() {
                    break;
                }
            }
        });
    toggle
}

