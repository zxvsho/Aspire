// Notificaciones según el estándar freedesktop; puede mostrarlas cualquier servidor (Aspire Shell, mako, dunst…).

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::Value;

/// Envía una notificación; si hay `open`, incluye un botón y espera hasta `wait` segundos. Devuelve true si se pulsa.
pub fn send(summary: &str, body: &str, icon: &str, open: Option<&str>, wait: u64) -> bool {
    send_ex(summary, body, icon, open, wait, -1)
}

/// Igual que `send`; `expire = 0` mantiene la notificación hasta responder (preguntas con botón) y la marca como urgente.
pub fn send_ex(summary: &str, body: &str, icon: &str, open: Option<&str>, wait: u64, expire: i32) -> bool {
    let Ok(conn) = Connection::session() else { return false };
    let Ok(p) = Proxy::new(&conn, "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications") else { return false };
    let actions: Vec<&str> = open.map(|l| vec!["default", l]).unwrap_or_default();
    let mut hints: HashMap<&str, Value> = HashMap::new();
    if expire == 0 {
        hints.insert("urgency", Value::from(2u8));
    }
    let signals = open.and_then(|_| p.receive_all_signals().ok());
    let Ok(reply) = p.call_method("Notify", &("aspire-agents", 0u32, icon, summary, body, actions, hints, expire)) else { return false };
    let Ok(id) = reply.body().deserialize::<u32>() else { return false };
    let Some(signals) = signals else { return false };
    let (tx, rx) = mpsc::channel();
    let jh = std::thread::spawn(move || {
        for s in signals {
            let Some(name) = s.header().member().map(|m| m.to_string()) else { continue };
            let done = match name.as_str() {
                "ActionInvoked" => s.body().deserialize::<(u32, String)>().ok().filter(|(n, k)| *n == id && k == "default").map(|_| true),
                "NotificationClosed" => s.body().deserialize::<(u32, u32)>().ok().filter(|(n, _)| *n == id).map(|_| false),
                _ => None,
            };
            if let Some(d) = done {
                let _ = tx.send(d);
                return;
            }
        }
    });
    let res = match rx.recv_timeout(Duration::from_secs(wait)) {
        Ok(v) => v,
        Err(_) => {
            // Al agotarse el tiempo, cierra la notificación urgente (`expire = 0`) para que no permanezca indefinidamente.
            let _ = p.call_method("CloseNotification", &(id,));
            false
        }
    };
    // Cierra la conexión D-Bus temporal para que el hilo en segundo plano termine enseguida y no quede activo.
    let _ = zbus::block_on(conn.inner().clone().close());
    let _ = jh.join();
    res
}
