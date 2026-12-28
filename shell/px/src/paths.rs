// Directorios XDG y escritura atómica.

use std::path::{Path, PathBuf};

/// Variable XDG: un valor vacío o relativo se trata como no definido, según la especificación.
fn xdg(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// Lee de forma segura entre hilos la entrada passwd de un UID (getpwuid_r): (nombre, directorio personal).
fn passwd_entry(uid: u32) -> Option<(String, PathBuf)> {
    let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
    let mut res: *mut libc::passwd = std::ptr::null_mut();
    let mut buf = vec![0u8; 4096];
    loop {
        // SAFETY: pwd, buf y res son válidos y pertenecen a este hilo.
        let rc = unsafe {
            libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr().cast(), buf.len(), &mut res)
        };
        if rc == libc::ERANGE && buf.len() < 65536 {
            buf.resize(buf.len() * 2, 0);
            continue;
        }
        if rc != 0 || res.is_null() {
            return None;
        }
        let name = if pwd.pw_name.is_null() {
            String::new()
        } else {
            unsafe { std::ffi::CStr::from_ptr(pwd.pw_name) }
                .to_string_lossy()
                .into_owned()
        };
        let dir = if pwd.pw_dir.is_null() {
            PathBuf::new()
        } else {
            use std::os::unix::ffi::OsStrExt;
            PathBuf::from(std::ffi::OsStr::from_bytes(
                unsafe { std::ffi::CStr::from_ptr(pwd.pw_dir) }.to_bytes(),
            ))
        };
        return Some((name, dir));
    }
}

/// Obtiene el nombre de usuario por UID de forma segura entre hilos, sin el búfer estático de getpwuid.
pub fn passwd_name(uid: u32) -> Option<String> {
    passwd_entry(uid).map(|(n, _)| n).filter(|n| !n.is_empty())
}

/// Devuelve XDG_RUNTIME_DIR si está definido y es absoluto; ignora valores vacíos o relativos.
pub fn runtime_dir() -> Option<PathBuf> {
    xdg("XDG_RUNTIME_DIR")
}

pub fn home() -> PathBuf {
    if let Some(h) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(h);
    }
    let uid = unsafe { libc::getuid() };
    if let Some((_, dir)) = passwd_entry(uid) {
        if dir.is_absolute() {
            return dir;
        }
    }
    xdg("XDG_RUNTIME_DIR").unwrap_or_else(|| PathBuf::from("/nonexistent"))
}
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
}
pub fn state_dir() -> PathBuf {
    let d = xdg("XDG_STATE_HOME")
        .unwrap_or_else(|| home().join(".local/state"))
        .join("aspire-shell");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"))
}
/// Directorios de datos del sistema: XDG_DATA_DIRS (en NixOS incluye /run/current-system/sw/share y los directorios share
/// de cada paquete); si no está definida, usa /usr/local/share y /usr/share.
pub fn data_dirs() -> Vec<PathBuf> {
    let v = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::env::split_paths(&v)
        .filter(|p| p.is_absolute())
        .collect()
}

/// Busca un ejecutable en PATH.
pub fn find_exe(name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| {
            std::fs::metadata(p)
                .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
        })
}

pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME").unwrap_or_else(|| home().join(".cache"))
}
/// Obtiene un directorio XDG de ~/.config/user-dirs.dirs (PICTURES, DOWNLOAD, etc.); si coincide con el directorio personal, lo considera no definido.
pub fn xdg_dir(key: &str) -> Option<PathBuf> {
    let t = std::fs::read_to_string(config_dir().join("user-dirs.dirs")).ok()?;
    let home = home();
    for l in t.lines() {
        if let Some(v) = l.strip_prefix(&format!("XDG_{key}_DIR=")) {
            let v = v
                .trim()
                .trim_matches('"')
                .replace("$HOME", &home.to_string_lossy());
            let p = PathBuf::from(&v);
            if !v.is_empty() && p.is_absolute() && p != home {
                return Some(p);
            }
        }
    }
    None
}

/// Devuelve «Imágenes» (XDG_PICTURES_DIR) o, en su defecto, ~/Pictures.
pub fn pictures() -> PathBuf {
    xdg_dir("PICTURES").unwrap_or_else(|| home().join("Pictures"))
}

/// Expande una ruta de Ajustes o un campo: «~» y «~/…» se resuelven desde el directorio personal.
pub fn expand(p: &str) -> PathBuf {
    let p = p.trim();
    if p == "~" {
        return home();
    }
    p.strip_prefix("~/")
        .map(|r| home().join(r))
        .unwrap_or_else(|| PathBuf::from(p))
}

/// Formatea una ruta para mostrarla; representa el directorio personal como «~».
pub fn pretty(p: &Path) -> String {
    let h = home();
    if p == h {
        return "~".into();
    }
    match p.strip_prefix(&h) {
        Ok(r) => format!("~/{}", r.display()),
        Err(_) => p.display().to_string(),
    }
}

/// Compara nombres de forma «natural» (file2 < file10), sin distinguir mayúsculas de minúsculas.
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    // La ordenación de directorios llama a esta función miles de veces: compara segmentos de dígitos ASCII sin asignaciones.
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let (mut i, mut j) = (0, 0);
    loop {
        match (a[i..].chars().next(), b[j..].chars().next()) {
            (None, None) => return a.cmp(b),
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let (ei, ej) = (i + digits(&a[i..]), j + digits(&b[j..]));
                let (ta, tb) = (
                    a[i..ei].trim_start_matches('0'),
                    b[j..ej].trim_start_matches('0'),
                );
                let o = ta.len().cmp(&tb.len()).then(ta.cmp(tb));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
                (i, j) = (ei, ej);
            }
            (Some(x), Some(y)) => {
                let (lx, ly) = (
                    x.to_lowercase().next().unwrap_or(x),
                    y.to_lowercase().next().unwrap_or(y),
                );
                if lx != ly {
                    return lx.cmp(&ly);
                }
                (i, j) = (i + x.len_utf8(), j + y.len_utf8());
            }
        }
    }
}

/// Crea un directorio temporal privado nuevo en $XDG_RUNTIME_DIR (de uso propio) o en /tmp, con permisos 0700.
/// Reutilizar uno preparado por otro usuario en /tmp permitiría que sus enlaces redirigieran nuestras escrituras a archivos ajenos;
/// además, una captura guardada directamente en /tmp podría ser leída por cualquiera.
pub fn private_tmp(name: &str) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let base = xdg("XDG_RUNTIME_DIR")
        .filter(|p| p.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let pid = std::process::id();
    for _ in 0..32 {
        let n = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let s = SEQ.fetch_add(1, Ordering::Relaxed);
        let d = base.join(format!("{name}-{pid}-{n:08x}-{s}"));
        match std::fs::DirBuilder::new().mode(0o700).create(&d) {
            Ok(()) => return Ok(d),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists))
}

/// Aspire Shell and its integrated apps keep their configuration under ~/.config/aspire-shell.
pub fn aspire_dir() -> PathBuf {
    config_dir().join("aspire-shell")
}

/// Ajustes de la shell, de donde las aplicaciones obtienen la paleta, el idioma y las animaciones. Antes de 3.0 el archivo estaba en
/// ~/.config/aspire-shell.json; se sigue leyendo la ruta antigua hasta que la shell lo migre.
pub fn shell_settings() -> PathBuf {
    let new = aspire_dir().join("shell.json");
    let old = config_dir().join("aspire-shell.json");
    if new.exists() || !old.exists() {
        new
    } else {
        old
    }
}

/// Module settings live inside ~/.config/aspire-shell; old Yami module settings are copied, not moved.
pub fn module_settings(name: &str) -> PathBuf {
    let new = aspire_dir().join(format!("{name}.json"));
    let old = config_dir().join(format!("yami-{name}.json"));
    if !new.exists() && old.exists() {
        let _ = std::fs::create_dir_all(aspire_dir());
        if std::fs::copy(&old, &new).is_err() {
            return old;
        }
    }
    new
}

fn style_path(override_path: Option<PathBuf>) -> PathBuf {
    override_path
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| aspire_dir().join("style.json"))
}

/// Shared Aspire style; ASPIRE_STYLE is an optional override for checks and one-shot runs.
pub fn style_file() -> PathBuf {
    style_path(std::env::var_os("ASPIRE_STYLE").map(PathBuf::from))
}

/// Apariencia de un módulo individual sobre la compartida; solo contiene las claves diferentes.
pub fn style_app_file(app: &str) -> PathBuf {
    aspire_dir().join(format!("style.{app}.json"))
}

/// Obtiene el binario propio; después de una actualización, si el archivo antiguo fue eliminado («… (deleted)»), usa la nueva ruta.
pub fn self_exe() -> PathBuf {
    let Some(p) = std::fs::read_link("/proc/self/exe")
        .ok()
        .or_else(|| std::env::current_exe().ok())
    else {
        return PathBuf::from("aspire-shell");
    };
    let s = p.to_string_lossy();
    PathBuf::from(s.strip_suffix(" (deleted)").unwrap_or(&s))
}

/// Busca procesos del usuario actual por nombre de programa (último segmento de argv[0]) y, opcionalmente, por argumento.
/// Excluye procesos de otros usuarios y procesos zombi (cmdline vacío).
pub fn pids(exe: &str, arg: &str) -> Vec<u32> {
    use std::os::unix::fs::MetadataExt;
    let Ok(rd) = std::fs::read_dir("/proc") else {
        return vec![];
    };
    let me = unsafe { libc::getuid() };
    rd.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        // cmdline de otros procesos es legible por todos; el propietario de /proc/PID indica su UID.
        .filter(|pid| std::fs::metadata(format!("/proc/{pid}")).is_ok_and(|m| m.uid() == me))
        .filter(|pid| {
            let c = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            let mut parts = c.split(|b| *b == 0);
            let first = parts.next().unwrap_or_default();
            first.rsplit(|b| *b == b'/').next() == Some(exe.as_bytes())
                && (arg.is_empty() || parts.any(|p| p == arg.as_bytes()))
        })
        .collect()
}

/// Abre un archivo normal sin bloquearse con FIFO o dispositivos y verifica sus metadatos mediante fstat.
pub fn open_regular(p: &Path, max: u64) -> Option<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(p)
        .ok()?;
    let m = f.metadata().ok()?;
    if !m.is_file() || m.len() > max {
        return None;
    }
    Some(f)
}

/// Lee con un límite un archivo cuya ruta procede de otro proceso (notificación o reproductor): /dev/zero, FIFO o un archivo enorme
/// no agotarán memoria ni bloquearán el hilo. Devuelve None si no es un archivo normal.
pub fn read_capped(p: &Path, max: u64) -> Option<Vec<u8>> {
    read_capped_with(p, max, 0)
}

/// Igual que read_capped, pero no sigue enlaces simbólicos (O_NOFOLLOW): así, un archivo de un directorio escrito por otro usuario
/// (por ejemplo, la apariencia de la pantalla de inicio) no puede enlazar a un archivo ajeno y leerse con nuestros permisos.
pub fn read_capped_nofollow(p: &Path, max: u64) -> Option<Vec<u8>> {
    read_capped_with(p, max, libc::O_NOFOLLOW)
}

fn read_capped_with(p: &Path, max: u64, flags: i32) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    // O_NONBLOCK evita bloquear el hilo con FIFO o dispositivos; comprueba el tipo y el tamaño con fstat sobre el descriptor abierto.
    let f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | flags)
        .open(p)
        .ok()?;
    let m = f.metadata().ok()?;
    if !m.is_file() || m.len() > max {
        return None;
    }
    let mut v = Vec::with_capacity(m.len() as usize);
    f.take(max).read_to_end(&mut v).ok()?;
    Some(v)
}

/// Limpia una caché (miniaturas, posiciones del reproductor) como máximo una vez al día, según la marca `.tidy` del directorio.
/// Elimina archivos cuya fecha de modificación supera `days` días y, si el directorio aún excede `max_bytes`, quita los más antiguos
/// hasta alcanzar el límite. No modifica subdirectorios. Se ejecuta desde un hilo.
pub fn tidy(dir: &Path, days: u64, max_bytes: u64) {
    use std::time::{Duration, SystemTime};
    let now = SystemTime::now();
    let stamp = dir.join(".tidy");
    let fresh = std::fs::symlink_metadata(&stamp)
        .and_then(|m| m.modified())
        .map(|t| now.duration_since(t).unwrap_or_default() < Duration::from_secs(86_400))
        .unwrap_or(false);
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    if fresh {
        return;
    }
    // O_NOFOLLOW impide que la marca .tidy siga un enlace simbólico malicioso.
    {
        use std::os::unix::fs::OpenOptionsExt;
        let _ = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&stamp);
    }
    let old = now
        .checked_sub(Duration::from_secs(days.saturating_mul(86_400)))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let mut kept: Vec<(SystemTime, u64, PathBuf)> = vec![];
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if !m.is_file() || e.file_name() == ".tidy" {
            continue;
        }
        let t = m.modified().unwrap_or(now);
        // Un archivo parcial (escritura interrumpida; véase icons::thumb_tmp) no se completará después de un día.
        let part = e.file_name().to_str().is_some_and(|n| n.ends_with(".part"));
        if t < old
            || (part && now.duration_since(t).unwrap_or_default() > Duration::from_secs(86_400))
        {
            let _ = std::fs::remove_file(e.path());
        } else {
            kept.push((t, m.len(), e.path()));
        }
    }
    let mut total: u64 = kept.iter().map(|k| k.1).sum();
    if total <= max_bytes {
        return;
    }
    kept.sort_by_key(|k| k.0);
    for (_, len, p) in kept {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            total -= len;
        }
    }
}

/// Escribe mediante un archivo temporal (O_EXCL | O_NOFOLLOW, modo 0600, sync_all y fsync del directorio padre):
/// los lectores nunca ven un archivo parcial, un enlace malicioso no redirige la escritura y funcionan las rutas sin directorio padre.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    // La ruta rápida solo aplica a archivos normales; FIFO y dispositivos no bloquean la escritura.
    let existing_meta = std::fs::symlink_metadata(path).ok().filter(|m| m.is_file());
    if let Some(ref m) = existing_meta {
        if m.len() == text.len() as u64
            && read_capped_nofollow(path, m.len()).is_some_and(|b| b == text.as_bytes())
        {
            return Ok(());
        }
    }
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(p) = dir {
        std::fs::create_dir_all(p)?;
    }
    let existing_perm = existing_meta.map(|m| m.permissions());
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    let pid = std::process::id();
    let (tmp, mut f) = {
        let mut opened = None;
        for _ in 0..32 {
            let seq = SEQ.fetch_add(1, Ordering::Relaxed);
            let cand = path.with_file_name(format!(".{name}.tmp~{pid}-{seq}"));
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW)
                .open(&cand)
            {
                Ok(f) => {
                    opened = Some((cand, f));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        opened.ok_or_else(|| std::io::Error::from(std::io::ErrorKind::AlreadyExists))?
    };
    let write_res = f.write_all(text.as_bytes()).and_then(|_| {
        if let Some(perm) = existing_perm {
            f.set_permissions(perm)?;
        }
        f.sync_all()
    });
    drop(f);
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Ok(d) = std::fs::File::open(dir.unwrap_or(Path::new("."))) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Analiza ajustes JSON de forma tolerante: si una clave tiene un valor inválido, usa su valor predeterminado sin reiniciar
/// todo el archivo (un error tipográfico al editar una clave no borra el resto). Ignora claves desconocidas. Si el archivo no es JSON,
/// usa todos los valores predeterminados.
pub fn lenient_json<T: serde::de::DeserializeOwned + serde::Serialize + Default>(text: &str) -> T {
    if let Ok(v) = serde_json::from_str::<T>(text) {
        return v;
    }
    let Some(user) = serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v.as_object().cloned())
    else {
        return T::default();
    };
    let mut base = serde_json::to_value(T::default()).unwrap_or_default();
    for (k, x) in user {
        let mut one = base.clone();
        one[&k] = x.clone();
        if serde_json::from_value::<T>(one).is_ok() {
            base[&k] = x;
        } else {
            eprintln!("bad value for {k}, default used");
        }
    }
    serde_json::from_value(base).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{natural, private_tmp, style_path, tidy};
    use std::cmp::Ordering::*;

    #[test]
    fn natural_order() {
        let mut v = [
            "ep10.mkv",
            "Ep2.mkv",
            "ep1.mkv",
            "ep02b.mkv",
            "ёж 3",
            "ёж 20",
            "a",
        ];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(
            v,
            [
                "a",
                "ep1.mkv",
                "Ep2.mkv",
                "ep02b.mkv",
                "ep10.mkv",
                "ёж 3",
                "ёж 20"
            ]
        );
        assert_eq!(natural("file007", "file7"), "file007".cmp("file7"));
        assert_eq!(
            natural("x99999999999999999999999", "x100000000000000000000000"),
            Less
        );
        assert_eq!(natural("A", "a"), Less);
    }

    #[test]
    fn shared_style_defaults_to_aspire_and_allows_aspire_override() {
        let default = style_path(None);
        assert_eq!(
            default.file_name().and_then(|n| n.to_str()),
            Some("style.json")
        );
        assert_eq!(
            default
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str()),
            Some("aspire-shell")
        );
        assert_eq!(
            style_path(Some("/tmp/custom-style.json".into())).to_string_lossy(),
            "/tmp/custom-style.json"
        );
    }

    #[test]
    fn tidy_ages_and_caps() {
        use std::time::{Duration, SystemTime};
        let d = private_tmp("tidy-test").unwrap();
        let put = |name: &str, len: usize, age_days: u64| {
            let p = d.join(name);
            std::fs::write(&p, vec![0u8; len]).unwrap();
            let f = std::fs::File::options().write(true).open(&p).unwrap();
            f.set_modified(SystemTime::now() - Duration::from_secs(age_days * 86_400))
                .unwrap();
        };
        put("old", 10, 200);
        put("mid", 100, 50);
        put("new", 100, 1);
        put("x.123.part", 1, 2);
        std::fs::create_dir(d.join("sub")).unwrap();
        tidy(&d, 120, 150);
        // También elimina los archivos parciales de más de un día.
        assert!(!d.join("x.123.part").exists());
        // Elimina lo que supera 120 días y después los archivos más antiguos hasta quedar en 150 bytes; no toca directorios.
        assert!(!d.join("old").exists());
        assert!(!d.join("mid").exists());
        assert!(d.join("new").exists() && d.join("sub").is_dir());
        // La segunda ejecución dentro del mismo día no hace nada.
        put("again", 10, 300);
        tidy(&d, 120, 150);
        assert!(d.join("again").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn write_atomic_bare_and_mode() {
        use std::os::unix::fs::PermissionsExt;
        let d = private_tmp("atomic-test").unwrap();
        let p = d.join("secret.json");
        super::write_atomic(&p, "{}\n").unwrap();
        assert_eq!(
            std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
        // Conserva los permisos existentes.
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        super::write_atomic(&p, "{\"a\":1}\n").unwrap();
        assert_eq!(
            std::fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o644
        );
        // Una ruta relativa sin directorio padre no debe fallar al llamar a create_dir_all("").
        let prev = std::env::current_dir().unwrap();
        std::env::set_current_dir(&d).unwrap();
        let res = super::write_atomic(std::path::Path::new("bare.txt"), "ok");
        let _ = std::env::set_current_dir(&prev);
        res.unwrap();
        assert_eq!(std::fs::read_to_string(d.join("bare.txt")).unwrap(), "ok");
        let _ = std::fs::remove_dir_all(&d);
    }
}
