// Una instancia por sesión, reemplazada en el mismo proceso: `--reload` envía SIGHUP y el proceso ejecuta su propio
// binario nuevo cuando está libre (sin diálogos de contraseña ni sesiones de pantalla compartida). No se puede terminar
// la compartición a la fuerza: xdg-desktop-portal mantiene las fuentes asociadas al backend activo.

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::os::unix::io::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Número de solicitudes y sesiones de pantalla compartida durante las que no se debe reiniciar.
pub static BUSY: AtomicUsize = AtomicUsize::new(0);

pub struct Busy;
impl Busy {
    pub fn take() -> Busy {
        BUSY.fetch_add(1, Ordering::SeqCst);
        Busy
    }
}
impl Drop for Busy {
    fn drop(&mut self) {
        // Terminó la última operación ocupada (la compartición finalizó en el hilo de zbus); el --reload pendiente ya puede continuar.
        if BUSY.fetch_sub(1, Ordering::SeqCst) == 1 {
            if let Some(w) = WAKE.lock().ok().as_ref().and_then(|w| w.as_ref()) {
                w();
            }
        }
    }
}

/// Despierta el ciclo principal cuando no quede ninguna operación ocupada; este decide si debe ejecutar el nuevo binario.
static WAKE: std::sync::Mutex<Option<Box<dyn Fn() + Send>>> = std::sync::Mutex::new(None);
pub fn on_idle(f: impl Fn() + Send + 'static) {
    if let Ok(mut w) = WAKE.lock() {
        *w = Some(Box::new(f));
    }
}

fn lock_path() -> Option<PathBuf> {
    Some(aspire_px::paths::runtime_dir()?.join("aspire-agents.lock"))
}

/// Bloqueo de instancia; `None` indica que ya hay otra instancia activa.
pub fn single_instance() -> Option<Option<File>> {
    let Some(p) = lock_path() else { return Some(None) };
    let Ok(mut f) = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(p) else { return Some(None) };
    // SAFETY: flock se aplica a nuestro archivo abierto y se libera al cerrarlo.
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return None;
    }
    let _ = f.set_len(0);
    let _ = f.rewind();
    let _ = write!(f, "{}", std::process::id());
    let _ = f.flush();
    Some(Some(f))
}

/// PID de la instancia activa; el archivo de bloqueo está ocupado.
pub fn running_pid() -> Option<i32> {
    let mut f = OpenOptions::new().read(true).write(true).open(lock_path()?).ok()?;
    // SAFETY: la comprobación se realiza sobre nuestro archivo abierto.
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        return None;
    }
    // Si la consulta ocurre entre el flock y la escritura del PID de la nueva instancia, espera un momento.
    for _ in 0..5 {
        let mut s = String::new();
        let _ = f.rewind();
        if f.read_to_string(&mut s).is_ok() {
            if let Some(pid) = parse_pid(&s) {
                return Some(pid);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    None
}

fn parse_pid(s: &str) -> Option<i32> {
    s.trim().parse::<i32>().ok().filter(|&p| p > 0)
}

pub fn signal() -> i32 {
    match running_pid() {
        Some(pid) if pid > 0 => {
            // SAFETY: se comprobó que el PID sea mayor que cero; la señal se envía al proceso indicado en el archivo de bloqueo.
            unsafe { libc::kill(pid, libc::SIGHUP) };
            0
        }
        // Si no está en ejecución, iniciarla equivale a recargarla. El servicio debe vivir más que quien lo invoca:
        // no debe conservar los flujos del proceso llamante, o el instalador que espera su salida se quedaría bloqueado.
        _ => match std::process::Command::new(aspire_px::paths::self_exe()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn() {
            Ok(_) => 0,
            Err(_) => 1,
        },
    }
}

fn hangup_set() -> libc::sigset_t {
    // SAFETY: `sigset_t` es una estructura simple y `sigemptyset` la inicializa por completo.
    unsafe {
        let mut s: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut s);
        libc::sigaddset(&mut s, libc::SIGHUP);
        s
    }
}

pub fn block_hangup() {
    let s = hangup_set();
    // SAFETY: la máscara se hereda en los hilos que se creen después.
    unsafe { libc::pthread_sigmask(libc::SIG_BLOCK, &s, std::ptr::null_mut()) };
}

/// Un hilo independiente espera SIGHUP y, al recibirlo, llama a `f`.
pub fn watch(f: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let s = hangup_set();
        loop {
            let mut sig = 0;
            // SAFETY: `s` y `sig` permanecen válidos durante la llamada.
            if unsafe { libc::sigwait(&s, &mut sig) } == 0 && sig == libc::SIGHUP {
                f();
            }
        }
    });
}

/// Reemplaza el proceso por el binario nuevo. SIGHUP permanece bloqueada hasta que el nuevo proceso llame a
/// `main::block_hangup`, para que una recarga simultánea o un error de `exec()` no termine el proceso por defecto.
pub fn exec_self() {
    use std::os::unix::process::CommandExt;
    let e = std::process::Command::new(aspire_px::paths::self_exe()).exec();
    eprintln!("aspire-agents: reload: {e}");
}

#[cfg(test)]
mod tests {
    use super::parse_pid;

    #[test]
    fn rejects_non_positive_pids() {
        assert_eq!(parse_pid("0"), None);
        assert_eq!(parse_pid("-1"), None);
        assert_eq!(parse_pid("-42"), None);
        assert_eq!(parse_pid(""), None);
        assert_eq!(parse_pid("1234\n"), Some(1234));
    }
}
