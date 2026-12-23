// Identifica qué procesos usan la cámara para el indicador de privacidad (privacy.rs): inotify sobre /dev/video* despierta el hilo
// al abrirse o cerrarse un dispositivo, sin sondeo, y entonces comprueba qué procesos mantienen abiertos esos archivos. Detecta
// las cámaras conectadas más tarde al volver a revisar /dev cada 30 s. El hilo solo vive mientras el indicador de cámara está en la barra;
// al quitarlo, termina en el siguiente despertar. La idea procede del fork aspire-lite.

use crate::app::Msg;
use calloop::channel::Sender;
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

static WANT: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
static WAKE_FD: AtomicI32 = AtomicI32::new(-1);

fn wake_watch() {
    let fd = WAKE_FD.load(Ordering::Acquire);
    if fd >= 0 {
        let one: u64 = 1;
        // SAFETY: eventfd permanece abierto hasta que termina el proceso.
        unsafe { libc::write(fd, &one as *const u64 as *const libc::c_void, 8) };
    }
}

fn ensure_wake() -> i32 {
    let fd = WAKE_FD.load(Ordering::Acquire);
    if fd >= 0 {
        return fd;
    }
    // SAFETY: eventfd despierta inmediatamente a poll cuando cambia WANT.
    let n = unsafe { libc::eventfd(0, libc::EFD_CLOEXEC | libc::EFD_NONBLOCK) };
    if n >= 0 && WAKE_FD.compare_exchange(-1, n, Ordering::AcqRel, Ordering::Acquire).is_err() {
        unsafe { libc::close(n) };
    }
    WAKE_FD.load(Ordering::Acquire)
}

fn devices() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir("/dev").into_iter().flatten().flatten().map(|e| e.path().to_string_lossy().into_owned()).filter(|p| p.starts_with("/dev/video")).collect();
    v.sort();
    v
}

/// Nombres de los procesos que tienen abierta la cámara; /proc solo muestra los procesos del mismo usuario.
/// Si la cámara se abre mediante el portal Camera de PipeWire, el nombre del proceso será «pipewire».
fn users() -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
        let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else { continue };
        if fds.flatten().any(|f| std::fs::read_link(f.path()).is_ok_and(|t| t.as_os_str().as_encoded_bytes().starts_with(b"/dev/video"))) {
            let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default().trim().to_string();
            if !comm.is_empty() && !out.contains(&comm) {
                out.push(comm);
            }
        }
    }
    out
}

/// Indica si se muestra el indicador de cámara en la barra; inicia el hilo cuando se solicita por primera vez.
pub fn want(on: bool, tx: &Sender<Msg>) {
    WANT.store(on, Ordering::SeqCst);
    wake_watch();
    if !on || RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let tx = tx.clone();
    let ok = std::thread::Builder::new().name("camera".into()).spawn(move || {
        // Si want(true) ocurre entre el final de watch y el reinicio de RUNNING, el hilo recoge la solicitud pendiente.
        // Apaga el indicador antes de liberar RUNNING para que el hilo nuevo no envíe su estado antes que este.
        while watch(&tx) {
            let _ = tx.send(Msg::Camera(vec![]));
            RUNNING.store(false, Ordering::SeqCst);
            if !WANT.load(Ordering::SeqCst) || RUNNING.swap(true, Ordering::SeqCst) {
                return;
            }
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
    if ok.is_err() {
        RUNNING.store(false, Ordering::SeqCst);
    }
}

/// Devuelve true si terminó porque ya no se necesita; false si inotify no está disponible o la shell está cerrándose.
fn watch(tx: &Sender<Msg>) -> bool {
    // SAFETY: IN_NONBLOCK evita que vaciar la cola se quede leyendo indefinidamente; el descriptor se cierra aquí mismo.
    let mut fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
    if fd < 0 {
        return false;
    }
    let wfd = ensure_wake();
    let mut watched: Vec<String> = vec![];
    let mut last: Option<Vec<String>> = None;
    let mut buf = [0u8; 4096];
    while WANT.load(Ordering::Relaxed) {
        let now = devices();
        if now != watched {
            for d in &now {
                if let Ok(c) = CString::new(d.as_str()) {
                    unsafe { libc::inotify_add_watch(fd, c.as_ptr(), libc::IN_OPEN | libc::IN_CLOSE_WRITE | libc::IN_CLOSE_NOWRITE) };
                }
            }
            watched = now;
        }
        let u = if watched.is_empty() { vec![] } else { users() };
        if last.as_ref() != Some(&u) {
            if tx.send(Msg::Camera(u.clone())).is_err() {
                unsafe { libc::close(fd) };
                return false;
            }
            last = Some(u);
        }
        // Espera eventos de cámara como máximo 30 s; eventfd permite despertar inmediatamente si cambia WANT.
        let mut pfds = [
            libc::pollfd { fd, events: libc::POLLIN, revents: 0 },
            libc::pollfd { fd: wfd, events: libc::POLLIN, revents: 0 },
        ];
        let nfds = if wfd >= 0 { 2 } else { 1 };
        let r = unsafe { libc::poll(pfds.as_mut_ptr(), nfds, 30_000) };
        if r > 0 {
            if nfds == 2 && (pfds[1].revents & libc::POLLIN) != 0 {
                let mut v = 0u64;
                unsafe { libc::read(wfd, &mut v as *mut u64 as *mut libc::c_void, 8) };
            }
            if (pfds[0].revents & (libc::POLLERR | libc::POLLNVAL | libc::POLLHUP)) != 0 {
                // Recrea inotify si el descriptor falla, para evitar un bucle que use el 100 % de CPU.
                unsafe { libc::close(fd) };
                fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
                if fd < 0 {
                    return false;
                }
                watched.clear();
                std::thread::sleep(std::time::Duration::from_millis(250));
                continue;
            }
            if (pfds[0].revents & libc::POLLIN) != 0 {
                while unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) } > 0 {}
                // Los eventos de apertura y cierre suelen llegar en grupo; espera a que la aplicación termine de abrir o cerrar.
                std::thread::sleep(std::time::Duration::from_millis(150));
                while unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) } > 0 {}
            }
        }
    }
    unsafe { libc::close(fd) };
    true
}
