// Envía archivos a la papelera según la especificación freedesktop: ~/.local/share/Trash para el disco personal y
// <punto de montaje>/.Trash-<uid> para los demás (compartida con Dolphin, Nautilus y gio trash). La usan aspire-files
// (que también lista, restaura y vacía archivos) y aspire-view. Como el disco puede proceder de otra persona, su papelera
// debe ser un directorio real, propio y con permisos 0700; la ficha del archivo se crea primero y de forma atómica.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub fn uid() -> u32 {
    // SAFETY: getuid no falla ni modifica el estado.
    unsafe { libc::getuid() }
}

pub fn home_trash() -> PathBuf {
    crate::paths::data_dir().join("Trash")
}

/// Obtiene el punto de montaje de `p`; canonicaliza el directorio padre para que los enlaces de la ruta no alteren el dispositivo.
pub fn topdir(p: &Path) -> Option<PathBuf> {
    let abs = abs_path(p)?;
    let dev = std::fs::symlink_metadata(&abs).ok()?.dev();
    let parent_real = abs.parent().and_then(|d| std::fs::canonicalize(d).ok())?;
    let mut cur = match abs.file_name() {
        Some(n) => parent_real.join(n),
        None => parent_real,
    };
    loop {
        let parent = cur.parent()?.to_path_buf();
        if std::fs::metadata(&parent).ok()?.dev() != dev {
            return Some(cur);
        }
        if parent == Path::new("/") {
            return Some(parent);
        }
        cur = parent;
    }
}

/// Obtiene una ruta absoluta sin resolver el enlace simbólico final; si `p` es un enlace, envía ese enlace a la papelera.
fn abs_path(p: &Path) -> Option<PathBuf> {
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().ok()?.join(p)
    };
    let parent = abs.parent().and_then(|d| std::fs::canonicalize(d).ok());
    match (parent, abs.file_name()) {
        (Some(d), Some(n)) => Some(d.join(n)),
        _ => Some(abs),
    }
}

/// Comprueba que sea un directorio real (no un enlace) y que pertenezca al usuario actual.
pub fn own_dir(d: &Path) -> bool {
    std::fs::symlink_metadata(d).is_ok_and(|m| m.is_dir() && m.uid() == uid())
}

/// Comprueba que sea un directorio real del usuario actual, sin permisos para grupo ni otros (0700).
fn private_own_dir(d: &Path) -> bool {
    std::fs::symlink_metadata(d)
        .is_ok_and(|m| m.is_dir() && m.uid() == uid() && (m.mode() & 0o077 == 0))
}

/// Comprueba que la papelera de un disco externo sea real: .Trash-<uid> y su subdirectorio files deben ser directorios propios,
/// no enlaces; lo mismo se aplica a info si existe. Si files fuera un enlace a /home, mostraría directorios personales como
/// «archivos en la papelera» y «vaciar papelera» los eliminaría de verdad. glib realiza una comprobación equivalente.
pub fn real_trash(t: &Path) -> bool {
    let info = t.join("info");
    own_dir(t)
        && own_dir(&t.join("files"))
        && (std::fs::symlink_metadata(&info).is_err() || own_dir(&info))
}

/// Crea un subdirectorio de la papelera sin seguir enlaces simbólicos existentes.
fn ensure_sub(d: &Path) -> bool {
    use std::os::unix::fs::DirBuilderExt;
    match std::fs::symlink_metadata(d) {
        Ok(_) => own_dir(d),
        Err(_) => std::fs::DirBuilder::new().mode(0o700).create(d).is_ok() && own_dir(d),
    }
}

/// Devuelve la papelera correspondiente a `p` y la raíz de su disco (None si es el disco personal); `ht` es la papelera personal y `data` su directorio de datos.
fn trash_for(p: &Path, ht: &Path, data: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
    use std::os::unix::fs::DirBuilderExt;
    let ht = ht.to_path_buf();
    let _ = std::fs::create_dir_all(data);
    if std::fs::symlink_metadata(&ht).is_err() {
        let _ = std::fs::DirBuilder::new().mode(0o700).create(&ht);
    }
    let hdev = std::fs::metadata(&ht)
        .or_else(|_| std::fs::metadata(data))
        .ok()?
        .dev();
    let pdev = std::fs::symlink_metadata(p).ok()?.dev();
    if hdev == pdev {
        // Si la cuenta todavía no tiene papelera, crea aquí files e info con permisos 0700 y sin seguir enlaces.
        if ensure_sub(&ht)
            && ensure_sub(&ht.join("files"))
            && ensure_sub(&ht.join("info"))
            && real_trash(&ht)
        {
            return Some((ht, None));
        }
        return None;
    }
    let top = topdir(p)?;
    let t = top.join(format!(".Trash-{}", uid()));
    // Si este nombre ya pertenece a otro usuario o es accesible para todos (enlace, directorio ajeno o 0777), no lo uses.
    match std::fs::symlink_metadata(&t) {
        Ok(_) => {
            if !private_own_dir(&t) {
                return None;
            }
        }
        Err(_) => {
            use std::os::unix::fs::DirBuilderExt;
            if std::fs::DirBuilder::new().mode(0o700).create(&t).is_err() || !private_own_dir(&t) {
                return None;
            }
        }
    }
    if ensure_sub(&t.join("files")) && ensure_sub(&t.join("info")) && real_trash(&t) {
        return Some((t, Some(top)));
    }
    None
}

/// Codifica los bytes de la ruta para Path= en .trashinfo sin alterar nombres que no sean UTF-8.
pub fn enc_bytes(bytes: &[u8]) -> String {
    let mut o = String::new();
    for &b in bytes {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// Codifica la ruta para Path= en .trashinfo; conserva los bytes seguros y representa los demás como %XX.
pub fn enc(s: &str) -> String {
    enc_bytes(s.as_bytes())
}

fn stamp() -> String {
    let t = crate::time::local_now();
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        t.year, t.mon, t.day, t.hour, t.min, t.sec
    )
}

pub enum PutErr {
    /// No hay papelera disponible para este disco (el nombre pertenece a otro usuario o el disco es de solo lectura).
    NoTrash,
    Io(std::io::Error),
}

/// Mueve el archivo a la papelera y devuelve su ruta. Si el nombre está ocupado, usa «nombre (2)».
pub fn put(p: &Path) -> Result<PathBuf, PutErr> {
    put_in(p, &home_trash(), &crate::paths::data_dir())
}

fn put_in(p: &Path, ht: &Path, data: &Path) -> Result<PathBuf, PutErr> {
    use std::ffi::OsString;
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let abs = abs_path(p).ok_or(PutErr::NoTrash)?;
    let (t, top) = trash_for(&abs, ht, data).ok_or(PutErr::NoTrash)?;
    let files = t.join("files");
    let info = t.join("info");
    let name_os = abs
        .file_name()
        .filter(|n| !n.is_empty())
        .ok_or(PutErr::NoTrash)?
        .to_os_string();
    let name_bytes = name_os.as_bytes();
    // Crea primero .trashinfo de forma atómica (O_EXCL): no sigue un enlace simbólico existente y otro proceso con el mismo nombre
    // probará con el siguiente.
    let mut target = files.join(&name_os);
    let mut n = 1;
    let infofile = loop {
        let mut tn = target.file_name().unwrap_or_default().to_os_string();
        tn.push(".trashinfo");
        let ip = info.join(&tn);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&ip)
        {
            // Ya existe un archivo con ese nombre en files pero no tiene ficha; no lo sobrescribe y prueba el siguiente nombre.
            Ok(_) if std::fs::symlink_metadata(&target).is_ok() => {
                let _ = std::fs::remove_file(&ip);
            }
            Ok(mut f) => {
                use std::io::Write;
                let shown = match &top {
                    Some(top) => abs.strip_prefix(top).unwrap_or(&abs).as_os_str().as_bytes(),
                    None => abs.as_os_str().as_bytes(),
                };
                if let Err(e) = write!(
                    f,
                    "[Trash Info]\nPath={}\nDeletionDate={}\n",
                    enc_bytes(shown),
                    stamp()
                ) {
                    drop(f);
                    let _ = std::fs::remove_file(&ip);
                    return Err(PutErr::Io(e));
                }
                break ip;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(PutErr::Io(e)),
        }
        n += 1;
        if n > 10_000 {
            return Err(PutErr::Io(std::io::Error::from(
                std::io::ErrorKind::AlreadyExists,
            )));
        }
        let dot = name_bytes
            .iter()
            .rposition(|&b| b == b'.')
            .filter(|&i| i > 0);
        let mut next = Vec::with_capacity(name_bytes.len() + 16);
        match dot {
            Some(i) => {
                next.extend_from_slice(&name_bytes[..i]);
                next.extend_from_slice(format!(" ({n})").as_bytes());
                next.extend_from_slice(&name_bytes[i..]);
            }
            None => {
                next.extend_from_slice(name_bytes);
                next.extend_from_slice(format!(" ({n})").as_bytes());
            }
        }
        target = files.join(OsString::from_vec(next));
    };
    if let Err(e) = std::fs::rename(&abs, &target) {
        let _ = std::fs::remove_file(&infofile);
        return Err(PutErr::Io(e));
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::{put_in, real_trash};

    /// Si una cuenta nueva aún no tiene papelera, la primera eliminación la crea; los nombres repetidos no se sobrescriben
    /// y cada ficha de archivo se guarda junto a su contenido.
    #[test]
    fn the_first_file_makes_the_home_trash() {
        let d = crate::paths::private_tmp("trash-home").unwrap();
        let data = d.join("share");
        std::fs::create_dir_all(&data).unwrap();
        let ht = data.join("Trash");
        let a = d.join("note.txt");
        std::fs::write(&a, b"one").unwrap();
        let got = put_in(&a, &ht, &data)
            .ok()
            .expect("into a trash that did not exist");
        assert_eq!(got, ht.join("files/note.txt"));
        assert!(!a.exists() && std::fs::read(&got).unwrap() == b"one");
        let info = std::fs::read_to_string(ht.join("info/note.txt.trashinfo")).unwrap();
        assert!(
            info.starts_with("[Trash Info]\nPath=") && info.contains("DeletionDate="),
            "{info}"
        );
        std::fs::write(&a, b"two").unwrap();
        assert_eq!(
            put_in(&a, &ht, &data).ok(),
            Some(ht.join("files/note (2).txt"))
        );
        assert!(
            ht.join("info/note (2).txt.trashinfo").is_file()
                && std::fs::read(&got).unwrap() == b"one"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Una papelera de un disco externo construida con enlaces no es válida: sus destinos no deben mostrarse como
    /// «archivos en la papelera» ni eliminarse al vaciarla.
    #[test]
    fn a_trash_made_of_links_is_not_a_trash() {
        let d = crate::paths::private_tmp("trash-test").unwrap();
        let home = d.join("home");
        std::fs::create_dir_all(home.join("alice/Documents")).unwrap();
        let mk = |disk: &str| {
            let t = d.join(disk).join(".Trash-1000");
            std::fs::create_dir_all(&t).unwrap();
            t
        };
        // Estructura creada por un gestor de archivos normal.
        let good = mk("good");
        std::fs::create_dir_all(good.join("files")).unwrap();
        std::fs::create_dir_all(good.join("info")).unwrap();
        assert!(real_trash(&good));
        // También es válida sin info si todavía no se ha eliminado nada.
        let fresh = mk("fresh");
        std::fs::create_dir_all(fresh.join("files")).unwrap();
        assert!(real_trash(&fresh));
        // Si files enlazara a /home, los directorios personales aparecerían «en la papelera».
        let bait = mk("bait");
        std::fs::create_dir_all(bait.join("info")).unwrap();
        std::os::unix::fs::symlink(&home, bait.join("files")).unwrap();
        assert!(
            bait.join("files/alice").is_dir(),
            "the link does lead to the home folders"
        );
        assert!(!real_trash(&bait));
        // El propio directorio .Trash-<uid> es un enlace.
        std::fs::create_dir_all(d.join("linked")).unwrap();
        std::os::unix::fs::symlink(&good, d.join("linked/.Trash-1000")).unwrap();
        assert!(!real_trash(&d.join("linked/.Trash-1000")));
        // El subdirectorio info es un enlace.
        let info = mk("info");
        std::fs::create_dir_all(info.join("files")).unwrap();
        std::os::unix::fs::symlink(&home, info.join("info")).unwrap();
        assert!(!real_trash(&info));
        // Un archivo en lugar de un directorio, o una ruta inexistente, no es una papelera.
        let file = mk("file");
        std::fs::write(file.join("files"), b"").unwrap();
        assert!(!real_trash(&file) && !real_trash(&d.join("nothing/.Trash-1000")));
        assert!(home.join("alice/Documents").is_dir());
        let _ = std::fs::remove_dir_all(&d);
    }
}
