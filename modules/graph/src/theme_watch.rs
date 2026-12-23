//! Vigilante inotify de la paleta del theme-engine.
//!
//! `theme_engine` (aspire-bg) reescribe `~/.config/theme-engine/current/colors.rasi`
//! y re-apunta el symlink `current` a un directorio `.rendered-*` nuevo en cada
//! cambio de tema. Para aplicar los colores en vivo hay que
//! vigilar ambos: el directorio padre (re-apuntado del symlink) y el directorio
//! `current` resuelto (reescrituras atómicas del archivo).
//!
//! Uso típico junto a un `poll(2)` sobre el socket de Wayland:

use std::os::unix::ffi::OsStrExt;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::path::{Path, PathBuf};

const WATCH_MASK: u32 = libc::IN_MODIFY
    | libc::IN_CLOSE_WRITE
    | libc::IN_MOVED_TO
    | libc::IN_MOVED_FROM
    | libc::IN_CREATE
    | libc::IN_DELETE_SELF
    | libc::IN_MOVE_SELF
    | libc::IN_ATTRIB;

/// Vigilante de la paleta: despierta el bucle de eventos ante cualquier
/// cambio y, tras drenarlo, permite decidir si hay que recargar.
pub struct ThemeWatch {
    fd: i32,
    /// Watch del directorio `current` resuelto (cambia a cada tema).
    dir_wd: Option<i32>,
    /// Ruta del watch anterior de `dir_wd`.
    dir_path: Option<PathBuf>,
}

fn add_watch(fd: i32, path: &Path) -> Option<i32> {
    let cstr = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // inotify_add_watch sobre la misma ruta devuelve el mismo wd (no duplica).
    let wd = unsafe { libc::inotify_add_watch(fd, cstr.as_ptr(), WATCH_MASK) };
    (wd >= 0).then_some(wd)
}

impl ThemeWatch {
    /// Configura los watches. Devuelve `None` si no hay theme-engine o si
    /// inotify no está disponible: la app sigue funcionando sin recarga en vivo.
    pub fn setup() -> Option<Self> {
        let home = std::env::var_os("HOME")?;
        let theme_dir = PathBuf::from(&home).join(".config/theme-engine");
        if !theme_dir.is_dir() {
            return None;
        }
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        if fd < 0 {
            return None;
        }

        let mut watched = 0;
        if add_watch(fd, &theme_dir).is_some() {
            watched += 1;
        }
        let mut dir_wd = None;
        let mut dir_path = None;
        if let Ok(target) = std::fs::canonicalize(theme_dir.join("current")) {
            if target.is_dir() {
                if let Some(wd) = add_watch(fd, &target) {
                    watched += 1;
                    dir_wd = Some(wd);
                    dir_path = Some(target);
                }
            }
        }

        if watched == 0 {
            unsafe { libc::close(fd) };
            return None;
        }
        Some(Self { fd, dir_wd, dir_path })
    }

    /// fd para meter en el `poll(2)` del bucle principal.
    pub fn fd(&self) -> i32 {
        self.fd
    }

    /// Drena los eventos pendientes y re-arma los watches contra el estado
    /// actual (`current` puede re-apuntar a otro `.rendered-*`).
    ///
    /// Reutiliza el mismo fd: no se pierden eventos ocurridos entre el drenaje
    /// y el re-armado.
    pub fn drain_and_rearm(&mut self) {
        let mut buf = [0u8; 8192];
        loop {
            let n = unsafe { libc::read(self.fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
            if n <= 0 {
                break; // EAGAIN (no hay más), o EINTR/error: salimos igualmente
            }
        }

        let home = match std::env::var_os("HOME") {
            Some(home) => PathBuf::from(home),
            None => return,
        };
        let theme_dir = home.join(".config/theme-engine");
        // Re-declarar el watch del dir raíz (idempotente; lo rearma si se perdió
        // por la desaparición y reaparición del directorio).
        let _ = add_watch(self.fd, &theme_dir);

        // Resolver `current` de nuevo y vigilar el nuevo directorio si cambió.
        match std::fs::canonicalize(theme_dir.join("current")) {
            Ok(target) if target.is_dir() => {
                if self.dir_path.as_deref() != Some(target.as_path()) {
                    if let Some(old_wd) = self.dir_wd.take() {
                        unsafe { libc::inotify_rm_watch(self.fd, old_wd) };
                    }
                    self.dir_wd = add_watch(self.fd, &target);
                    self.dir_path = Some(target);
                }
            }
            _ => {
                // `current` desapareció o no resuelve: dejar de vigilar el viejo.
                if let Some(old_wd) = self.dir_wd.take() {
                    unsafe { libc::inotify_rm_watch(self.fd, old_wd) };
                }
                self.dir_path = None;
            }
        }
    }
}

impl AsRawFd for ThemeWatch {
    fn as_raw_fd(&self) -> std::os::unix::io::RawFd {
        self.fd
    }
}

impl AsFd for ThemeWatch {
    fn as_fd(&self) -> BorrowedFd<'_> {
        // El descriptor permanece abierto hasta Drop y el préstamo no puede sobrevivir al watch.
        unsafe { BorrowedFd::borrow_raw(self.fd) }
    }
}

impl Drop for ThemeWatch {
    fn drop(&mut self) {
        if self.fd >= 0 {
            unsafe { libc::close(self.fd) };
        }
    }
}
