// Perfil de energía (power-profiles-daemon, también tuned-ppd): ahorro / equilibrio / rendimiento.
// Se lee y cambia con hilos cortos en la línea del sistema; sin el demonio, el panel de la barra se oculta.

use crate::app::{App, Msg, SKind};
use calloop::channel::Sender;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use zbus::blocking::Proxy;
use zbus::zvariant::{OwnedValue, Value};

/// (nombre en la línea, ruta, interfaz): el nombre nuevo y el anterior
const BUS: &[(&str, &str, &str)] = &[
    ("org.freedesktop.UPower.PowerProfiles", "/org/freedesktop/UPower/PowerProfiles", "org.freedesktop.UPower.PowerProfiles"),
    ("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles", "net.hadess.PowerProfiles"),
];

/// orden, icono y etiqueta de los perfiles
pub const KINDS: &[(&str, &str, &str)] = &[("power-saver", "leaf", "экономия"), ("balanced", "gauge", "баланс"), ("performance", "bolt", "производительность")];

static BUSY: AtomicBool = AtomicBool::new(false);
static PENDING: std::sync::Mutex<Option<(Option<String>, Sender<Msg>)>> = std::sync::Mutex::new(None);

#[derive(Default, Clone, PartialEq)]
pub struct Prof {
    pub present: bool,
    pub active: String,
    pub list: Vec<String>,
    /// por qué «rendimiento» se recorta (sobrecalentamiento, portátil en las rodillas); vacío — todo en orden
    pub degraded: String,
}

impl Prof {
    pub fn icon(&self) -> &'static str {
        KINDS.iter().find(|k| k.0 == self.active).map(|k| k.1).unwrap_or("gauge")
    }
}

fn proxy<'a>(c: &'a zbus::blocking::Connection) -> Option<Proxy<'a>> {
    for (name, path, iface) in BUS {
        if let Ok(p) = Proxy::new(c, *name, *path, *iface) {
            if p.get_property::<String>("ActiveProfile").is_ok() {
                return Some(p);
            }
        }
    }
    None
}

fn query() -> Prof {
    let Some(c) = crate::net::system() else { return Prof::default() };
    let Some(p) = proxy(&c) else { return Prof::default() };
    let list = p
        .get_property::<Vec<HashMap<String, OwnedValue>>>("Profiles")
        .unwrap_or_default()
        .iter()
        .filter_map(|m| match m.get("Profile").map(|v| &**v) {
            Some(Value::Str(s)) => Some(s.to_string()),
            _ => None,
        })
        .collect();
    Prof { present: true, active: p.get_property("ActiveProfile").unwrap_or_default(), list, degraded: p.get_property("PerformanceDegraded").unwrap_or_default() }
}

/// volver a leer (y, si se da, primero activar el perfil); el clic de cambio no se pierde, si ya hay una encuesta
pub fn refresh(set: Option<String>, tx: Sender<Msg>) {
    if let Ok(mut p) = PENDING.lock() {
        // guardamos la solicitud de cambio de perfil encima del simple sondeo
        let next_set = match (&*p, set) {
            (_, Some(v)) => Some(v),
            (Some((Some(prev), _)), None) => Some(prev.clone()),
            _ => None,
        };
        *p = Some((next_set, tx));
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || loop {
        let task = PENDING.lock().ok().and_then(|mut p| p.take());
        let Some((set, tx)) = task else {
            BUSY.store(false, Ordering::SeqCst);
            let more = PENDING.lock().is_ok_and(|p| p.is_some());
            if more && !BUSY.swap(true, Ordering::SeqCst) {
                continue;
            }
            return;
        };
        if let (Some(v), Some(c)) = (set, crate::net::system()) {
            if let Some(p) = proxy(&c) {
                let _ = p.set_property("ActiveProfile", v);
            }
        }
        let _ = tx.send(Msg::Prof(query()));
    });
}

impl App {
    pub fn on_prof(&mut self, p: Prof) {
        if p != self.st.prof {
            self.st.prof = p;
            self.dirty(&SKind::Bar);
            self.dirty(&SKind::Popup);
            self.game_sync();
        }
    }

    /// siguiente (o anterior) perfil en el círculo
    pub fn prof_step(&mut self, d: i32) {
        let ps: Vec<&str> = KINDS.iter().map(|k| k.0).filter(|k| self.st.prof.list.iter().any(|l| l == k)).collect();
        if ps.is_empty() {
            return;
        }
        let i = ps.iter().position(|k| *k == self.st.prof.active).unwrap_or(0) as i32;
        let n = ps[(i + d).rem_euclid(ps.len() as i32) as usize].to_string();
        self.prof_set(n);
    }

    pub fn prof_set(&mut self, p: String) {
        // mostrar la elección de inmediato, el demonio lo confirmará
        self.st.prof.active = p.clone();
        self.dirty(&SKind::Bar);
        self.dirty(&SKind::Popup);
        refresh(Some(p), self.tx.clone());
    }
}
