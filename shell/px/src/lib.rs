// aspire-px: componentes del aspecto pixelado: lienzo (píxeles enteros, biseles y patrón Bayer),
// fuentes, tema derivado de un acento, iconos e interfaz inmediata. Lo comparten la shell y sus
// aplicaciones (archivos y selector de archivos) para que tengan una apariencia coherente.

pub mod digits;
pub mod face;
pub mod faillock;
pub mod font;
mod ft;
pub mod gfx;
pub mod i18n;
pub mod icons;
pub mod pixel;
pub mod install;
pub mod look;
pub mod paths;
pub mod photo;
pub mod style;
pub mod theme;
pub mod time;
pub mod trash;
pub mod ui;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Formatea el tiempo como «1:05» o «1:02:03» (reproductores de la shell y aspire-play).
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// FNV-1a: hash estable y corto para nombres de caché y huellas (no es criptográfico); inicia con FNV0
/// y continúa a partir del valor anterior de `h`.
pub const FNV0: u64 = 0xcbf2_9ce4_8422_2325;
pub fn fnv(mut h: u64, d: &[u8]) -> u64 {
    for b in d {
        h = (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Devuelve al sistema memoria del heap liberada tras una decodificación grande. Solo para glibc: musl (Alpine) no ofrece
/// esta llamada y libera las páginas por su cuenta.
pub fn trim_heap() {
    #[cfg(target_env = "gnu")]
    unsafe {
        libc::malloc_trim(0);
    }
}

/// Descarta de memoria el código que el proceso no está ejecutando. Al inicio, el kernel lee el binario de forma anticipada
/// (lectura predictiva y páginas adyacentes en cada fallo de página); el portal de archivos puede mantener 5 MB de código
/// de un total de 6,6 MB aunque solo use una parte. Una vez iniciado, devuelve al kernel las páginas de solo lectura y ejecución
/// del propio binario mediante MADV_PAGEOUT y desactiva su lectura anticipada con MADV_RANDOM. Mantiene residentes las páginas
/// usadas y vuelve a leer las inactivas si hacen falta. El kernel no descarta páginas compartidas con otros procesos.
/// En kernels anteriores a 5.4 no se realiza ningún cambio.
pub fn shed_code() {
    use std::os::unix::fs::MetadataExt;
    // Comprueba inode y ruta: en btrfs el dispositivo de maps difiere del de stat por el número de subvolumen.
    let Ok(me) = std::fs::metadata("/proc/self/exe") else {
        return;
    };
    let ino = me.ino().to_string();
    let exe = paths::self_exe().to_string_lossy().to_string();
    let gone = format!("{exe} (deleted)");
    let Ok(maps) = std::fs::read_to_string("/proc/self/maps") else {
        return;
    };
    for l in maps.lines() {
        // Campos de /proc/self/maps: direcciones, permisos, desplazamiento, dispositivo, inode y ruta.
        let f: Vec<&str> = l.split_whitespace().take(5).collect();
        if f.len() < 5
            || f[4] != ino
            || !(l.ends_with(&exe) || l.ends_with(&gone))
            || f[1].as_bytes().get(1) != Some(&b'-')
        {
            continue;
        }
        let Some((a, b)) = f[0].split_once('-') else {
            continue;
        };
        let (Ok(a), Ok(b)) = (usize::from_str_radix(a, 16), usize::from_str_radix(b, 16)) else {
            continue;
        };
        if b > a {
            unsafe {
                libc::madvise(a as *mut libc::c_void, b - a, libc::MADV_RANDOM);
                libc::madvise(a as *mut libc::c_void, b - a, libc::MADV_PAGEOUT);
            }
        }
    }
}

/// Ejecuta shed_code después de `secs` segundos desde un hilo breve (ventanas de aplicaciones: inicio completado y ventana abierta).
pub fn shed_code_later(secs: u64) {
    let _ = std::thread::Builder::new()
        .name("shed".into())
        .spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(secs));
            shed_code();
        });
}
