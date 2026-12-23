// Montaje automático, como en GNOME y KDE: memorias USB, discos externos y tarjetas de memoria, unidades
// CD/DVD, imágenes de disco, teléfonos (Android mediante MTP), cámaras y teléfonos en modo PTP (gphoto2),
// e iPhone y iPad (AFC). La shell escucha eventos udev por netlink, sin sondeo: un filtro del kernel
// deja pasar solo las subclases «block» y «usb», así que la batería y la red no despiertan la shell.
// Tras un evento (y dos comprobaciones posteriores: el teléfono necesita tiempo y el iPhone espera la confirmación de confianza), consulta
// a gio los volúmenes disponibles y monta los nuevos que solicitan automontaje
// (`should_automount`: sí para discos extraíbles, imágenes y teléfonos; no para particiones de discos internos).
// Cada volumen se procesa una vez por conexión; uno desmontado manualmente no se vuelve a montar automáticamente.
// Se omiten los volúmenes cifrados (LUKS, BitLocker): aspire-files solicita la contraseña mediante `--unlock`.

use crate::app::{App, Msg};
use crate::notify;
use std::collections::{HashMap, HashSet};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Subclases cuyos eventos requieren revisar los volúmenes: hashes MurmurHash2 de sus nombres, calculados por
/// libudev y almacenados en la cabecera de cada mensaje (verificados con eventos reales).
const BLOCK: u32 = 0xf003_1db7;
const USB: u32 = 0x0577_c5e5;
/// «libudev» y valor mágico de la cabecera (en la red está en big-endian; BPF lo lee del mismo modo).
const MAGIC: u32 = 0xfeed_cafe;
const NETLINK_KOBJECT_UEVENT: i32 = 15;
const SO_ATTACH_FILTER: i32 = 26;
/// Comprobaciones posteriores al evento: gvfs necesita tiempo para detectar teléfonos e iPhone.
const AGAIN: [u64; 2] = [5, 12];
/// Un teléfono bloqueado no expone su almacenamiento; vuelve a intentarlo cada `RETRY` segundos, hasta `TRIES` veces.
const RETRY: u64 = 6;
const TRIES: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Disk,
    Disc,
    Phone,
    Camera,
}

#[derive(Clone, Debug, Default)]
pub struct Vol {
    pub name: String,
    monitor: String,
    /// /dev/sdb1, /dev/bus/usb/003/007
    pub dev: String,
    uuid: String,
    /// mtp://…, afc://…, cdda://…
    root: String,
    auto: bool,
    can_mount: bool,
    /// URI de montaje (file:///run/media/…, mtp://…); vacío si no está montado.
    mount: String,
}

impl Vol {
    pub(crate) fn key(&self) -> String {
        [&self.uuid, &self.dev, &self.root, &self.name].iter().find(|s| !s.is_empty()).map(|s| s.to_string()).unwrap_or_default()
    }
    pub fn kind(&self) -> Kind {
        let m = self.monitor.to_ascii_lowercase();
        let scheme = self.root.split("://").next().unwrap_or("");
        if m.contains("mtp") || m.contains("afc") || scheme == "mtp" || scheme == "afc" {
            Kind::Phone
        } else if m.contains("gphoto2") || scheme == "gphoto2" {
            Kind::Camera
        } else if self.dev.starts_with("/dev/sr") || scheme == "cdda" {
            Kind::Disc
        } else {
            Kind::Disk
        }
    }
    /// Teléfonos y cámaras se montan siempre cuando están disponibles; los discos, solo si el volumen solicita automontaje.
    fn wanted(&self) -> bool {
        self.mount.is_empty() && self.can_mount && (self.auto || self.kind() == Kind::Phone || self.kind() == Kind::Camera)
    }
}

#[derive(Default)]
pub struct Am {
    /// Momento de la próxima consulta de volúmenes y número de reintentos pendientes.
    due: Option<Instant>,
    again: usize,
    /// Volúmenes vistos en la consulta anterior; `None` indica que todavía no se ha hecho la primera consulta.
    seen: Option<HashSet<String>>,
    /// Indica que la consulta se está ejecutando en otro hilo.
    busy: bool,
    /// Reintentos fallidos por volumen (por ejemplo, un teléfono bloqueado), hasta agotar el límite.
    tries: HashMap<String, u8>,
    /// Indica que el temporizador de consulta ya está activo.
    armed: bool,
}

/// Abre el socket de eventos udev con filtro en el kernel; `None` indica que netlink no está disponible (por ejemplo, en un contenedor) o que hubo un error.
fn open() -> Option<OwnedFd> {
    // SAFETY: son llamadas de socket normales; las estructuras están en nuestra pila y viven durante la llamada.
    unsafe {
        let fd = libc::socket(libc::AF_NETLINK, libc::SOCK_RAW | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK, NETLINK_KOBJECT_UEVENT);
        if fd < 0 {
            return None;
        }
        let fd = OwnedFd::from_raw_fd(fd);
        let mut sa: libc::sockaddr_nl = std::mem::zeroed();
        sa.nl_family = libc::AF_NETLINK as u16;
        // El grupo 2 contiene eventos posteriores a udev, cuando ya están listos los permisos de dispositivos y volúmenes de gvfs.
        sa.nl_groups = 2;
        if libc::bind(fd.as_raw_fd(), &sa as *const _ as *const libc::sockaddr, std::mem::size_of::<libc::sockaddr_nl>() as u32) < 0 {
            return None;
        }
        let f = |code: u16, jt: u8, jf: u8, k: u32| libc::sock_filter { code, jt, jf, k };
        // BPF: descarta mensajes ajenos a libudev, deja pasar block o usb y descarta las demás subclases.
        let (ld, jeq, ret) = (0x20, 0x15, 0x06);
        let prog = [f(ld, 0, 0, 8), f(jeq, 1, 0, MAGIC), f(ret, 0, 0, 0), f(ld, 0, 0, 24), f(jeq, 2, 0, BLOCK), f(jeq, 1, 0, USB), f(ret, 0, 0, 0), f(ret, 0, 0, 0xffff_ffff)];
        let fp = libc::sock_fprog { len: prog.len() as u16, filter: prog.as_ptr() as *mut _ };
        // También funciona sin filtro, pero despierta el proceso con más frecuencia.
        let _ = libc::setsockopt(fd.as_raw_fd(), libc::SOL_SOCKET, SO_ATTACH_FILTER, &fp as *const _ as *const libc::c_void, std::mem::size_of::<libc::sock_fprog>() as u32);
        Some(fd)
    }
}

/// Vacía el socket; el contenido no se necesita, el evento solo indica que hay que revisar los volúmenes.
fn drain(fd: &OwnedFd) {
    let mut b = [0u8; 8192];
    for _ in 0..256 {
        // SAFETY: lee en nuestro búfer, cuya longitud se proporciona a la llamada.
        if unsafe { libc::recv(fd.as_raw_fd(), b.as_mut_ptr() as *mut libc::c_void, b.len(), libc::MSG_DONTWAIT) } <= 0 {
            break;
        }
    }
}

/// Comprueba que la ruta identifica un dispositivo de bloques real en /dev y no intenta escapar del directorio.
fn valid_dev(dev: &str) -> bool {
    use std::os::unix::fs::FileTypeExt;
    dev.starts_with("/dev/")
        && !dev.contains("..")
        && !dev.chars().any(char::is_control)
        && std::fs::metadata(dev).is_ok_and(|m| m.file_type().is_block_device())
}

/// Comprueba que el URI de activación pertenece a un volumen extraíble y descarta esquemas como file:// o smb://.
fn valid_root(root: &str) -> bool {
    !root.chars().any(char::is_control)
        && ["mtp://", "afc://", "gphoto2://", "cdda://"].iter().any(|p| root.starts_with(p))
}

/// Obtiene de la base de datos udev el tipo de sistema de archivos de la partición, sin `lsblk` (por ejemplo, «crypto_LUKS» o «vfat»).
fn fs_type(dev: &str) -> String {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let Ok(m) = std::fs::metadata(dev) else { return String::new() };
    if !m.file_type().is_block_device() {
        return String::new();
    }
    let rdev = m.rdev();
    let (maj, min) = (libc::major(rdev), libc::minor(rdev));
    let db = std::fs::read_to_string(format!("/run/udev/data/b{maj}:{min}")).unwrap_or_default();
    db.lines().find_map(|l| l.strip_prefix("E:ID_FS_TYPE=")).unwrap_or("").to_string()
}

fn locked(v: &Vol) -> bool {
    v.kind() == Kind::Disk && valid_dev(&v.dev) && matches!(fs_type(&v.dev).as_str(), "crypto_LUKS" | "BitLocker")
}

fn gio() -> Command {
    let mut c = Command::new("gio");
    c.env("LC_ALL", "C").stdin(Stdio::null()).stderr(Stdio::piped()).stdout(Stdio::piped());
    c
}

/// Lee los volúmenes de gio mediante `gio mount -li`; los volúmenes de los discos aparecen anidados según la sangría.
pub fn scan() -> Vec<Vol> {
    let Ok(o) = gio().args(["mount", "-li"]).output() else { return vec![] };
    parse(&String::from_utf8_lossy(&o.stdout))
}

fn parse(text: &str) -> Vec<Vol> {
    let mut out: Vec<Vol> = vec![];
    // Sangría de la línea del volumen y de su montaje (dentro de este aparecen sus propiedades).
    let (mut vi, mut mi): (Option<usize>, Option<usize>) = (None, None);
    for l in text.lines() {
        let ind = l.len() - l.trim_start().len();
        let s = l.trim();
        if mi.is_some_and(|m| ind <= m) {
            mi = None;
        }
        if vi.is_some_and(|v| ind <= v) {
            vi = None;
            mi = None;
        }
        if let Some(name) = s.strip_prefix("Volume(").and_then(|r| r.split_once("): ")).map(|x| x.1) {
            out.push(Vol { name: name.to_string(), ..Default::default() });
            vi = Some(ind);
            continue;
        }
        let (Some(_), Some(v)) = (vi, out.last_mut()) else { continue };
        if let Some(rest) = s.strip_prefix("Mount(").and_then(|r| r.split_once("): ")).map(|x| x.1) {
            v.mount = rest.split_once(" -> ").map(|x| x.1.trim().to_string()).unwrap_or_default();
            mi = Some(ind);
            continue;
        }
        if mi.is_some() {
            continue;
        }
        let q = |x: &str| x.trim().trim_matches('\'').to_string();
        if let Some(t) = s.strip_prefix("Type: ") {
            v.monitor = t.to_string();
        } else if let Some(d) = s.strip_prefix("unix-device: ") {
            v.dev = q(d);
        } else if let Some(u) = s.strip_prefix("uuid: ").or_else(|| s.strip_prefix("uuid=")) {
            v.uuid = q(u);
        } else if let Some(r) = s.strip_prefix("activation_root=") {
            v.root = r.trim().to_string();
        } else if let Some(x) = s.strip_prefix("can_mount=") {
            v.can_mount = x.trim() == "1";
        } else if let Some(x) = s.strip_prefix("should_automount=") {
            v.auto = x.trim() == "1";
        }
    }
    out
}

/// Obtiene la ruta local del montaje: file:// contiene la ruta directamente; gvfs usa su punto de montaje FUSE.
fn local(uri: &str) -> Option<String> {
    if uri.starts_with("file://") {
        return Some(aspire_px::icons::uri_path(uri)?.to_string_lossy().into_owned());
    }
    let o = gio().args(["info", "-a", "standard::type", "--", uri]).output().ok()?;
    String::from_utf8_lossy(&o.stdout).lines().find_map(|l| l.strip_prefix("local path: ").map(|p| p.trim().to_string()))
}

/// Monta el volumen mediante su URI (teléfonos, cámaras, iPhone y CD de audio) o partición; espera como máximo 40 segundos
/// (un teléfono puede esperar a que se desbloquee). `Ok` contiene la ruta local, si está disponible.
fn mount(v: &Vol) -> Result<Option<String>, String> {
    let mut c = gio();
    c.arg("mount");
    if v.root.is_empty() {
        if !valid_dev(&v.dev) {
            return Err("invalid block device".into());
        }
        c.args(["-d", &v.dev]);
    } else {
        if !valid_root(&v.root) {
            return Err("unsupported mount scheme".into());
        }
        c.args(["--", &v.root]);
    }
    c.stdout(Stdio::null());
    let mut ch = owned(&mut c).spawn().map_err(|_| crate::i18n::tr("нет gio (пакет glib2)").to_string())?;
    // Lee stderr en segundo plano para que una salida extensa no llene la tubería antes de `try_wait`.
    let err_t = ch.stderr.take().map(|e| {
        std::thread::spawn(move || {
            use std::io::Read;
            let mut s = String::new();
            let _ = e.take(64 * 1024).read_to_string(&mut s);
            s
        })
    });
    let t = Instant::now();
    let ok = loop {
        match ch.try_wait() {
            Ok(Some(s)) => break s.success(),
            Ok(None) if t.elapsed() < Duration::from_secs(40) => std::thread::sleep(Duration::from_millis(150)),
            _ => {
                let _ = ch.kill();
                let _ = ch.wait();
                break false;
            }
        }
    };
    let err = err_t.and_then(|h| h.join().ok()).unwrap_or_default();
    if !ok && !err.contains("already mounted") {
        let l = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
        let l = l.strip_prefix("gio: ").unwrap_or(l);
        return Err(l.rsplit_once(": ").map(|x| x.1).unwrap_or(l).to_string());
    }
    let k = v.key();
    let uri = scan().into_iter().find(|x| x.key() == k).map(|x| x.mount).filter(|m| !m.is_empty());
    Ok(uri.as_deref().and_then(local))
}

/// El proceso hijo termina junto con el hilo que lo espera, incluso si se reemplaza el binario en ejecución.
fn owned(c: &mut Command) -> &mut Command {
    use std::os::unix::process::CommandExt;
    // SAFETY: `prctl` es seguro entre fork y exec.
    unsafe {
        c.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        })
    }
}

/// Comprueba si la pantalla está bloqueada: Aspire Shell crea una marca; con otros compositores consulta a logind por D-Bus
/// (también funciona desde un servicio systemd de usuario sin XDG_SESSION_ID y evita iniciar `loginctl` en cada consulta).
pub(crate) fn session_locked() -> bool {
    if let Some(d) = aspire_px::paths::runtime_dir() {
        // The signature prevents a lock marker from a previous MangoWM session from being reused.
        if let Ok(s) = std::fs::read_to_string(d.join("aspire-locked")) {
            let s = s.trim();
            let key = std::env::var("MANGO_INSTANCE_SIGNATURE").ok().filter(|v| !v.is_empty()).unwrap_or_default();
            if s.is_empty() || key.is_empty() || key == s {
                return true;
            }
        }
    }
    logind_locked().unwrap_or(false)
}

fn logind_locked() -> Option<bool> {
    use zbus::blocking::proxy::Builder;
    use zbus::proxy::CacheProperties;
    static SYS: std::sync::Mutex<Option<zbus::blocking::Connection>> = std::sync::Mutex::new(None);
    let mut guard = SYS.lock().unwrap_or_else(|e| e.into_inner());
    let query = |c: &zbus::blocking::Connection| -> Option<bool> {
        let user_display = || -> Option<zbus::zvariant::OwnedObjectPath> {
            let u = Builder::<zbus::blocking::Proxy>::new(c)
                .destination("org.freedesktop.login1").ok()?
                .path("/org/freedesktop/login1/user/self").ok()?
                .interface("org.freedesktop.login1.User").ok()?
                .cache_properties(CacheProperties::No)
                .build().ok()?;
            Some(u.get_property::<(String, zbus::zvariant::OwnedObjectPath)>("Display").ok()?.1)
        };
        let path: zbus::zvariant::OwnedObjectPath = match std::env::var("XDG_SESSION_ID").ok() {
            Some(id) if !id.trim().is_empty() && !id.trim().starts_with('-') => {
                let mgr = Builder::<zbus::blocking::Proxy>::new(c)
                    .destination("org.freedesktop.login1").ok()?
                    .path("/org/freedesktop/login1").ok()?
                    .interface("org.freedesktop.login1.Manager").ok()?
                    .cache_properties(CacheProperties::No)
                    .build().ok()?;
                mgr.call("GetSession", &(id.trim(),)).ok()?
            }
            _ => user_display()?,
        };
        let s = Builder::<zbus::blocking::Proxy>::new(c)
            .destination("org.freedesktop.login1").ok()?
            .path(path).ok()?
            .interface("org.freedesktop.login1.Session").ok()?
            .cache_properties(CacheProperties::No)
            .build().ok()?;
        s.get_property::<bool>("LockedHint").ok()
    };
    if let Some(c) = guard.as_ref() {
        if let Some(res) = query(c) {
            return Some(res);
        }
        *guard = None;
    }
    let c = zbus::blocking::Connection::system().ok()?;
    let res = query(&c);
    if res.is_some() {
        *guard = Some(c);
    }
    res
}

/// Si hay un juego a pantalla completa, no abre otra ventana encima.
fn fullscreen_in_front() -> bool {
    let json = |prog: &str, args: &[&str]| Command::new(prog).args(args).stderr(Stdio::null()).output().ok().and_then(|o| serde_json::from_slice::<serde_json::Value>(&o.stdout).ok());
    let Some(v) = json("mmsg", &["get", "focusing-client"]) else { return false };
    let c = ["focusing_client", "client", "focusing-client"].iter().find_map(|k| v.get(*k)).unwrap_or(&v);
    c["is_fullscreen"].as_bool().unwrap_or(false)
}

fn open_path(p: &str) {
    let _ = Command::new("xdg-open").arg("--").arg(p).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|mut c| std::thread::spawn(move || c.wait()));
}

/// Decodifica las secuencias de escape de `/proc/self/mounts`: espacio, tabulación, salto de línea y barra invertida se representan como \040, \011, \012 y \134.
fn unoctal(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && (b'0'..=b'3').contains(&b[i + 1]) && b[i + 2..i + 4].iter().all(|c| (b'0'..=b'7').contains(c)) {
            out.push((b[i + 1] - b'0') * 64 + (b[i + 2] - b'0') * 8 + (b[i + 3] - b'0'));
            i += 4;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Obtiene el punto de montaje del dispositivo según la tabla de montajes del kernel.
fn mount_point(dev: &str) -> Option<String> {
    let want = std::fs::canonicalize(dev).unwrap_or_else(|_| std::path::PathBuf::from(dev));
    let text = std::fs::read_to_string("/proc/self/mounts").ok()?;
    text.lines().find_map(|l| {
        let mut f = l.split(' ');
        let (src, at) = (f.next()?, f.next()?);
        let src_p = std::path::PathBuf::from(unoctal(src));
        (std::fs::canonicalize(&src_p).unwrap_or(src_p) == want).then(|| unoctal(at))
    })
}

/// Desbloquea y monta un disco cifrado. Envía la contraseña a udisksctl por stdin, nunca en argv ni al disco.
/// `Ok` contiene el punto de montaje; `Err`, el motivo del fallo.
pub fn unlock(dev: &str, pass: &str) -> Result<String, String> {
    use std::io::Write;
    if !dev.starts_with("/dev/") || dev.contains("..") || dev.starts_with("/dev/-") || dev.chars().any(char::is_control) {
        return Err(crate::tf!("неверное устройство", "invalid device", "dispositivo inválido"));
    }
    let mut ch = Command::new("udisksctl").args(["unlock", "--no-user-interaction", "-b", dev, "--key-file", "/dev/stdin"]).env("LC_ALL", "C").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|_| crate::i18n::tr("нет udisksctl (пакет udisks2)").to_string())?;
    if let Some(mut i) = ch.stdin.take() {
        let _ = i.write_all(pass.as_bytes());
    }
    let out = ch.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("").to_string());
    }
    // Ejemplo de salida: «Unlocked /dev/sdb1 as /dev/dm-3.»
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let mapped = text.split_once(" as ").map(|(_, s)| s.trim().trim_end_matches('.').to_string()).ok_or_else(|| text.clone())?;
    if !mapped.starts_with("/dev/") || mapped.contains("..") || mapped.starts_with("/dev/-") || mapped.chars().any(char::is_control) {
        return Err(crate::tf!("неверное устройство", "invalid device", "dispositivo inválido"));
    }
    let m = Command::new("udisksctl").args(["mount", "--no-user-interaction", "-b", &mapped]).env("LC_ALL", "C").stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if !m.status.success() {
        return Err(String::from_utf8_lossy(&m.stderr).lines().last().unwrap_or("").to_string());
    }
    // Ejemplo de salida: «Mounted /dev/dm-3 at /run/media/user/disk»; la etiqueta puede contener « at » o terminar en punto.
    let t = String::from_utf8_lossy(&m.stdout).to_string();
    let mp = mount_point(&mapped).unwrap_or_else(|| {
        let x = t.trim().strip_prefix(&format!("Mounted {mapped} at ")).or_else(|| t.split_once(" at ").map(|(_, s)| s.trim())).unwrap_or("");
        if std::path::Path::new(x).exists() { x.to_string() } else { x.strip_suffix('.').unwrap_or(x).to_string() }
    });
    Ok(mp)
}

impl App {
    /// Inicia la supervisión si está activada.
    pub fn automount_sync(&mut self) {
        if !self.cfg.automount {
            return;
        }
        let Some(fd) = open() else { return };
        let src = calloop::generic::Generic::new(fd, calloop::Interest::READ, calloop::Mode::Level);
        let _ = self.handle.insert_source(src, |_, fd, app: &mut App| {
            drain(fd);
            app.automount_poke();
            Ok(calloop::PostAction::Continue)
        });
        // Retrasa la primera consulta hasta después del inicio para registrar los dispositivos que ya estaban conectados.
        self.automount_at(Instant::now() + Duration::from_secs(5));
    }

    /// Cuando llega el momento, consulta gio en otro hilo. El temporizador solo permanece activo mientras haya algo pendiente.
    fn automount_at(&mut self, t: Instant) {
        self.am.due = Some(self.am.due.map_or(t, |d| d.min(t)));
        if !std::mem::replace(&mut self.am.armed, true) {
            self.arm(Duration::from_millis(300), |app| {
                app.automount_tick();
                let go_on = app.am.due.is_some();
                app.am.armed = go_on;
                go_on
            });
        }
    }

    /// Tras un evento udev, consulta los volúmenes al cabo de un segundo; agrupa los eventos y realiza dos comprobaciones adicionales.
    fn automount_poke(&mut self) {
        self.am.due = None;
        self.am.again = AGAIN.len();
        self.automount_at(Instant::now() + Duration::from_millis(1200));
    }

    fn automount_tick(&mut self) {
        let am = &mut self.am;
        if am.busy || !am.due.is_some_and(|d| Instant::now() >= d) {
            return;
        }
        am.due = None;
        if am.again > 0 {
            let i = AGAIN.len() - am.again;
            am.again -= 1;
            am.due = Some(Instant::now() + Duration::from_secs(AGAIN[i]));
        }
        am.busy = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let locked = session_locked();
            let _ = tx.send(Msg::Volumes(scan(), locked));
        });
    }

    /// Procesa los volúmenes detectados: monta los nuevos. La primera consulta de la sesión también monta los que ya estaban conectados
    /// (como GNOME); después de reiniciar el servicio, solo los registra.
    pub(crate) fn automount_volumes(&mut self, vols: Vec<Vol>, screen_locked: bool) {
        let restarted = self.restarted;
        let am = &mut self.am;
        am.busy = false;
        let first = am.seen.is_none();
        let seen = am.seen.take().unwrap_or_default();
        // Con la pantalla bloqueada no monta medios ajenos sin supervisión (un sistema de archivos puede ser vulnerable a una imagen
        // malformada, como contempla GNOME). No registra los volúmenes nuevos para que se monten tras desbloquear; mientras tanto,
        // vuelve a comprobar cada cinco segundos.
        if screen_locked && !(first && restarted) {
            am.seen = Some(if first { vols.iter().filter(|v| !v.mount.is_empty()).map(Vol::key).collect() } else { seen.into_iter().filter(|k| vols.iter().any(|v| v.key() == *k)).collect() });
            self.automount_at(Instant::now() + Duration::from_secs(5));
            return;
        }
        am.seen = Some(vols.iter().map(Vol::key).collect());
        // Olvida los volúmenes desconectados y sus reintentos.
        am.tries.retain(|k, _| vols.iter().any(|v| v.key() == *k));
        if first && restarted {
            return;
        }
        for v in vols.into_iter().filter(|v| !seen.contains(&v.key())) {
            if locked(&v) && v.mount.is_empty() {
                let title = crate::tf!("зашифрованный диск: {}", "encrypted drive: {}", "disco criptografado: {}", v.name);
                self.note(title, crate::i18n::tr("нажми, чтобы ввести пароль").to_string(), "drive-removable-media", format!("unlock:{} {}", v.dev, v.name));
                continue;
            }
            if !v.wanted() {
                continue;
            }
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let _busy = crate::reload::Busy::take();
                let res = mount(&v);
                let _ = tx.send(Msg::AutoMounted(v, res));
            });
        }
    }

    /// Tras el intento de montaje, abre el volumen en el gestor de archivos o muestra una notificación.
    pub(crate) fn automount_done(&mut self, v: Vol, res: Result<Option<String>, String>) {
        let icon = match v.kind() {
            Kind::Phone => "phone",
            Kind::Camera => "camera-photo",
            Kind::Disc => "media-optical",
            Kind::Disk => "drive-removable-media",
        };
        match res {
            Ok(path) => {
                self.am.tries.remove(&v.key());
                let path = path.unwrap_or_default();
                if self.cfg.automount_open && !path.is_empty() && !fullscreen_in_front() {
                    open_path(&path);
                    return;
                }
                let body = if path.is_empty() { String::new() } else { aspire_px::paths::pretty(std::path::Path::new(&path)) };
                let summary = match v.kind() {
                    Kind::Phone => crate::tf!("телефон подключён: {}", "phone connected: {}", "telefone conectado: {}", v.name),
                    Kind::Camera => crate::tf!("камера подключена: {}", "camera connected: {}", "câmera conectada: {}", v.name),
                    _ => crate::tf!("подключено: {}", "mounted: {}", "montado: {}", v.name),
                };
                self.note(summary, body, icon, path);
            }
            Err(e) => {
                // Si el teléfono o la cámara están bloqueados, olvida el volumen para volver a intentarlo en la siguiente consulta;
                // solo muestra una notificación cuando se agotan los reintentos.
                let am = &mut self.am;
                let k = v.key();
                let n = am.tries.entry(k.clone()).or_insert(0);
                *n += 1;
                if matches!(v.kind(), Kind::Phone | Kind::Camera) && *n < TRIES {
                    if let Some(s) = am.seen.as_mut() {
                        s.remove(&k);
                    }
                    self.automount_at(Instant::now() + Duration::from_secs(RETRY));
                    return;
                }
                // Si el teléfono está en modo «solo carga» o sigue bloqueado, muestra una sugerencia en vez del error de gvfs.
                let body = if v.kind() == Kind::Phone { format!("{e} · {}", crate::i18n::tr("разблокируй телефон и выбери «передача файлов»")) } else { e };
                self.note(crate::tf!("не подключается: {}", "could not mount: {}", "não foi possível montar: {}", v.name), body, icon, String::new());
            }
        }
    }

    /// Envía una notificación; `open` indica qué abrir con el botón (una ruta o `unlock:…`).
    fn note(&mut self, summary: String, body: String, icon: &'static str, open: String) {
        let tx = self.tx.clone();
        let label = crate::i18n::tr("открыть").to_string();
        std::thread::spawn(move || {
            let has = !open.is_empty();
            if notify::send(&summary, &body, icon, has.then_some(label.as_str()), 120) && has {
                let _ = tx.send(Msg::Open(open));
            }
        });
    }

    /// Gestiona el botón de la notificación: abre una carpeta o solicita la contraseña del disco.
    pub(crate) fn note_open(&mut self, what: String) {
        let Some(rest) = what.strip_prefix("unlock:") else { return open_path(&what) };
        let (dev, name) = rest.split_once(' ').unwrap_or((rest, rest));
        let cookie = format!("unlock-{dev}");
        if self.auth.iter().any(|r| r.cookie == cookie) {
            return;
        }
        self.auth.push(crate::polkit::Req { cookie, message: crate::tf!("зашифрованный диск: {}", "encrypted drive: {}", "disco criptografado: {}", name), action: dev.to_string(), user: String::new(), prompt: String::new(), echo: false, info: String::new(), fails: 0, busy: false, field: Default::default(), shake: None, unlock: Some(dev.to_string()), _guard: crate::reload::Busy::take() });
        self.sync_panel();
        self.dirty();
    }

    /// Procesa la respuesta de udisks sobre el disco cifrado.
    pub(crate) fn on_unlocked(&mut self, cookie: String, res: Result<String, String>) {
        let Some(i) = self.auth.iter().position(|r| r.cookie == cookie && r.unlock.is_some()) else { return };
        match res {
            Ok(path) => {
                let req = self.auth.remove(i);
                self.sync_panel();
                if self.cfg.automount_open && !path.is_empty() && !fullscreen_in_front() {
                    open_path(&path);
                } else {
                    let label = req.message.split_once(": ").map(|(_, n)| n).unwrap_or(&req.message);
                    let body = aspire_px::paths::pretty(std::path::Path::new(&path));
                    self.note(crate::tf!("подключено: {}", "mounted: {}", "montado: {}", label), body, "drive-removable-media", path);
                }
            }
            Err(e) => {
                let r = &mut self.auth[i];
                r.busy = false;
                r.fails += 1;
                r.info = e;
                r.shake = Some(Instant::now());
            }
        }
        self.dirty();
    }
}

#[cfg(test)]
mod t {
    use super::*;

    fn murmur2(b: &[u8]) -> u32 {
        let m = 0x5bd1_e995u32;
        let mut h = b.len() as u32;
        let (chunks, r) = b.as_chunks::<4>();
        for k in chunks {
            let mut k = u32::from_le_bytes(*k).wrapping_mul(m);
            k ^= k >> 24;
            h = h.wrapping_mul(m) ^ k.wrapping_mul(m);
        }
        if !r.is_empty() {
            for (i, x) in r.iter().enumerate() {
                h ^= (*x as u32) << (8 * i);
            }
            h = h.wrapping_mul(m);
        }
        h ^= h >> 13;
        h = h.wrapping_mul(m);
        h ^ (h >> 15)
    }

    #[test]
    fn hashes() {
        assert_eq!(murmur2(b"block"), BLOCK);
        assert_eq!(murmur2(b"usb"), USB);
        // Verificado con las cabeceras de eventos udev reales.
        assert_eq!(murmur2(b"misc"), 0x4b1a_4e75);
        assert_eq!(murmur2(b"bdi"), 0x2a18_84a1);
    }

    #[test]
    fn volumes() {
        let t = "Drive(0): SAMSUNG\n  Type: GProxyDrive (GProxyVolumeMonitorUDisks2)\n  Volume(0): root\n    Type: GProxyVolume (GProxyVolumeMonitorUDisks2)\n    ids:\n     unix-device: '/dev/nvme0n1p2'\n    can_mount=1\n    should_automount=0\n    Mount(0): root -> file:///\n      Type: GProxyMount (GProxyVolumeMonitorUDisks2)\nVolume(0): YAMITEST\n  Type: GProxyVolume (GProxyVolumeMonitorUDisks2)\n  ids:\n   unix-device: '/dev/loop0'\n   uuid: 'C397-BAE0'\n  can_mount=1\n  should_automount=1\nVolume(1): Pixel 8\n  Type: GProxyVolume (GProxyVolumeMonitorMTP)\n  ids:\n   unix-device: '/dev/bus/usb/003/007'\n  activation_root=mtp://Google_Pixel_8_3A1/\n  can_mount=1\n  should_automount=1\n";
        let v = parse(t);
        assert_eq!(v.len(), 3);
        assert_eq!((v[0].dev.as_str(), v[0].mount.as_str(), v[0].wanted()), ("/dev/nvme0n1p2", "file:///", false));
        assert_eq!((v[1].key().as_str(), v[1].kind(), v[1].wanted()), ("C397-BAE0", Kind::Disk, true));
        assert_eq!((v[2].root.as_str(), v[2].kind(), v[2].wanted()), ("mtp://Google_Pixel_8_3A1/", Kind::Phone, true));
    }
}
