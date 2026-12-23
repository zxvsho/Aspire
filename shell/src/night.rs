// Luz nocturna manual mediante wlsunset (wlr-gamma-control). El proceso pertenece al shell, muere con él
// y el módulo de barra `night` muestra y cambia su estado.

use crate::app::{App, SKind};
use std::process::{Child, Command, Stdio};

#[derive(Default)]
pub struct Night {
    /// estaba encendido en la última comprobación (por esto dibuja el barra, actualiza tick)
    pub on: bool,
    child: Option<Child>,
    args: Vec<String>,
}

impl Night {
    pub fn running(&mut self) -> bool {
        let alive = match &mut self.child {
            Some(c) => matches!(c.try_wait(), Ok(None)),
            None => false,
        };
        if !alive {
            // el PID ya recogido no se guarda, para que stop() no envíe SIGTERM a un proceso ajeno
            self.child = None;
        }
        alive
    }
    fn stop(&mut self) {
        let Some(mut c) = self.child.take() else { return };
        if !matches!(c.try_wait(), Ok(None)) {
            return;
        }
        // wlsunset devuelve la gamma por sí mismo al terminar; espera y fallback SIGKILL en segundo plano, sin congelar la UI
        let pid = c.id() as i32;
        if pid > 0 {
            // SAFETY: pid pertenece al proceso hijo vivo c (try_wait devolvió Ok(None))
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        std::thread::spawn(move || {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
            loop {
                match c.try_wait() {
                    Ok(Some(_)) | Err(_) => return,
                    Ok(None) if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(25)),
                    Ok(None) => {
                        let _ = c.kill();
                        let _ = c.wait();
                        return;
                    }
                }
            }
        });
    }
}

impl Drop for Night {
    fn drop(&mut self) {
        self.stop();
    }
}

/// wlsunset exige que la temperatura alta supere la baja; una diferencia de 1 K y un día de un minuto
/// mantienen casi todo el tiempo la temperatura elegida.
pub fn args(set: &crate::config::Settings) -> Vec<String> {
    let temp = set.num("night_temp");
    vec!["-t".into(), temp.to_string(), "-T".into(), (temp + 1).to_string(), "-S".into(), "23:59".into(), "-s".into(), "00:00".into()]
}

impl App {
    pub fn night_sync(&mut self) {
        let s = &self.st.set;
        if !s.night || !crate::doctor::which("wlsunset") {
            if self.st.night.on {
                self.st.night.stop();
                self.st.night.on = false;
                self.dirty(&SKind::Bar);
            }
            return;
        }
        let a = args(s);
        if self.st.night.running() && self.st.night.args == a {
            return;
        }
        self.st.night.stop();
        let mut cmd = Command::new("wlsunset");
        cmd.args(&a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        self.st.night.child = crate::proc::owned(&mut cmd).spawn().ok();
        self.st.night.on = self.st.night.child.is_some();
        self.st.night.args = a;
        self.dirty(&SKind::Bar);
    }

    pub fn night_toggle(&mut self) {
        if !crate::doctor::which("wlsunset") {
            self.toast_note("luz nocturna", "se necesita wlsunset: instálalo desde tu distribución");
            return;
        }
        self.st.set.night = !self.st.set.night;
        self.settings_changed();
    }

}

#[cfg(test)]
mod tests {
    #[test]
    fn wlsunset_args() {
        let s = crate::config::Settings { night_temp: 6500, ..Default::default() };
        assert_eq!(super::args(&s), ["-t", "6000", "-T", "6001", "-S", "23:59", "-s", "00:00"]);
    }

    #[test]
    fn manual_night_light_ignores_saved_schedules_and_location() {
        let s = crate::config::Settings {
            night: true,
            night_temp: 4000,
            ..Default::default()
        };
        assert_eq!(super::args(&s), ["-t", "4000", "-T", "4001", "-S", "23:59", "-s", "00:00"]);
    }
}
