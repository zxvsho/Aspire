// Aplica hinting a fuentes normales (no pixeladas) mediante FreeType del sistema (libfreetype.so.6, dlopen):
// ab_glyph dibuja el contorno tal cual y, a 13–14 px, los trazos verticales ocupan dos columnas grises,
// mientras la parte superior de las minúsculas queda en una fila semitransparente; el texto se ve borroso. El autohinter de FreeType
// ajusta a píxeles enteros la altura de minúsculas y mayúsculas, la línea base y los trazos. No se necesita un crate propio:
// FreeType está disponible en los sistemas que tienen fontconfig, del que depende.
// Si falta la biblioteca, la fuente se dibuja como antes mediante ab_glyph.

use crate::font::Glyph;
use std::ffi::{c_char, c_int, c_long, c_short, c_uint, c_ulong, c_ushort, c_void};
use std::sync::{Mutex, OnceLock};

type P = *mut c_void;

// Prefijos de estructuras de freetype.h (la ABI de FreeType 2 no ha cambiado desde 2.0): no se declaran los campos posteriores
// a los que necesitamos; las estructuras solo se leen mediante punteros de FreeType y nunca se crean aquí.
#[repr(C)]
struct Generic {
    data: P,
    finalizer: P,
}

#[repr(C)]
struct FaceRec {
    num_faces: c_long,
    face_index: c_long,
    face_flags: c_long,
    style_flags: c_long,
    num_glyphs: c_long,
    family_name: *mut c_char,
    style_name: *mut c_char,
    num_fixed_sizes: c_int,
    available_sizes: P,
    num_charmaps: c_int,
    charmaps: P,
    generic: Generic,
    bbox: [c_long; 4],
    units_per_em: c_ushort,
    ascender: c_short,
    descender: c_short,
    height: c_short,
    max_advance_width: c_short,
    max_advance_height: c_short,
    underline_position: c_short,
    underline_thickness: c_short,
    glyph: *mut SlotRec,
    size: *mut SizeRec,
}

#[repr(C)]
struct SizeMetrics {
    x_ppem: c_ushort,
    y_ppem: c_ushort,
    x_scale: c_long,
    y_scale: c_long,
    ascender: c_long,
    descender: c_long,
    height: c_long,
    max_advance: c_long,
}

#[repr(C)]
struct SizeRec {
    face: P,
    generic: Generic,
    metrics: SizeMetrics,
}

#[repr(C)]
struct Bitmap {
    rows: c_uint,
    width: c_uint,
    pitch: c_int,
    buffer: *mut u8,
    num_grays: c_ushort,
    pixel_mode: u8,
    palette_mode: u8,
    palette: P,
}

#[repr(C)]
struct SlotRec {
    library: P,
    face: P,
    next: P,
    glyph_index: c_uint,
    generic: Generic,
    metrics: [c_long; 8],
    linear_hori_advance: c_long,
    linear_vert_advance: c_long,
    advance: [c_long; 2],
    format: c_uint,
    bitmap: Bitmap,
    bitmap_left: c_int,
    bitmap_top: c_int,
}

struct Lib {
    lib: P,
    new_memory_face: unsafe extern "C" fn(P, *const u8, c_long, c_long, *mut *mut FaceRec) -> c_int,
    set_char_size: unsafe extern "C" fn(*mut FaceRec, c_long, c_long, c_uint, c_uint) -> c_int,
    get_char_index: unsafe extern "C" fn(*mut FaceRec, c_ulong) -> c_uint,
    load_glyph: unsafe extern "C" fn(*mut FaceRec, c_uint, i32) -> c_int,
}

// SAFETY: todas las llamadas a FreeType se protegen con el mismo Mutex (`LOCK`): la biblioteca y sus objetos Face no
// son seguros entre hilos, pero tampoco están ligados a un hilo concreto.
unsafe impl Send for Lib {}
unsafe impl Sync for Lib {}

static LOCK: Mutex<()> = Mutex::new(());

const LOAD_RENDER: i32 = 1 << 2;
const LOAD_NO_BITMAP: i32 = 1 << 3;
/// FT_LOAD_FORCE_AUTOHINT con objetivo normal: el autohinter ajusta a píxeles tanto las alturas como los trazos verticales
/// (el modo ligero solo ajusta las alturas y deja los trazos en dos columnas grises; FreeType 2.7+ ignora el hinting horizontal de bytecode).
/// Verificado con Noto, Open Sans, Cantarell y DejaVu.
const HINT: i32 = 1 << 5;
const PIXEL_MODE_GRAY: u8 = 2;

fn lib() -> Option<&'static Lib> {
    static L: OnceLock<Option<Lib>> = OnceLock::new();
    L.get_or_init(|| {
        if std::env::var_os("ASPIRE_NO_FREETYPE").or_else(|| std::env::var_os("YAMI_NO_FREETYPE")).is_some() {
            return None;
        }
        let h = ["libfreetype.so.6\0", "libfreetype.so\0"].iter().find_map(|n| {
            // SAFETY: llamada normal a dlopen de una biblioteca del sistema; el nombre termina en NUL.
            let h = unsafe { libc::dlopen(n.as_ptr().cast(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
            (!h.is_null()).then_some(h)
        })?;
        let sym = |name: &str| -> Option<P> {
            // SAFETY: el nombre termina en NUL y `h` es una biblioteca abierta.
            let p = unsafe { libc::dlsym(h, name.as_ptr().cast()) };
            (!p.is_null()).then_some(p)
        };
        let load = || -> Option<Lib> {
            // SAFETY: las firmas de tipos corresponden a estos símbolos en freetype.h.
            unsafe {
                let init: unsafe extern "C" fn(*mut P) -> c_int = std::mem::transmute(sym("FT_Init_FreeType\0")?);
                let l = Lib {
                    lib: std::ptr::null_mut(),
                    new_memory_face: std::mem::transmute::<P, unsafe extern "C" fn(P, *const u8, c_long, c_long, *mut *mut FaceRec) -> c_int>(sym("FT_New_Memory_Face\0")?),
                    set_char_size: std::mem::transmute::<P, unsafe extern "C" fn(*mut FaceRec, c_long, c_long, c_uint, c_uint) -> c_int>(sym("FT_Set_Char_Size\0")?),
                    get_char_index: std::mem::transmute::<P, unsafe extern "C" fn(*mut FaceRec, c_ulong) -> c_uint>(sym("FT_Get_Char_Index\0")?),
                    load_glyph: std::mem::transmute::<P, unsafe extern "C" fn(*mut FaceRec, c_uint, i32) -> c_int>(sym("FT_Load_Glyph\0")?),
                };
                let mut lib: P = std::ptr::null_mut();
                if init(&mut lib) != 0 || lib.is_null() {
                    return None;
                }
                Some(Lib { lib, ..l })
            }
        };
        let res = load();
        if res.is_none() {
            // SAFETY: la biblioteca no está en uso; cierra el descriptor.
            unsafe { libc::dlclose(h) };
        }
        res
    })
    .as_ref()
}

/// Objeto Face de FreeType; los datos proceden del archivo mapeado y permanecen hasta el final del proceso (font.rs `load`).
pub struct Face {
    face: *mut FaceRec,
    /// Tamaño actual en unidades de 1/64 px; solo se actualiza si cambia.
    size: std::sync::atomic::AtomicI64,
}

/// Conserva los objetos Face durante toda la vida del proceso, indexados por archivo e índice, para no duplicarlos al alternar fuentes.
static FACES: Mutex<Vec<(String, u32, &'static Face)>> = Mutex::new(Vec::new());

/// Crea u obtiene el objeto Face para un archivo ya mapeado; None indica que FreeType no está disponible o no puede procesar el archivo.
pub fn face(file: &str, data: &'static [u8], index: u32) -> Option<&'static Face> {
    let mut faces = FACES.lock().ok()?;
    if let Some(f) = faces.iter().find(|(f, i, _)| f == file && *i == index) {
        return Some(f.2);
    }
    let f: &'static Face = Box::leak(Box::new(Face::new(data, index)?));
    faces.push((file.to_string(), index, f));
    Some(f)
}

// SAFETY: el objeto Face solo se usa bajo `LOCK` (véase Lib).
unsafe impl Send for Face {}
unsafe impl Sync for Face {}

impl Face {
    /// `index` usa el formato de fontconfig: índice de la colección y, en los 16 bits superiores, variante con nombre.
    fn new(data: &'static [u8], index: u32) -> Option<Face> {
        let len = c_long::try_from(data.len()).ok()?;
        let idx = (u64::from(index) <= c_long::MAX as u64).then_some(index as c_long)?;
        let l = lib()?;
        let _g = LOCK.lock().ok()?;
        let mut f: *mut FaceRec = std::ptr::null_mut();
        // SAFETY: los datos permanecen inmutables hasta que termina el proceso; FreeType inicializa `f`.
        let e = unsafe { (l.new_memory_face)(l.lib, data.as_ptr(), len, idx, &mut f) };
        (e == 0 && !f.is_null()).then(|| Face { face: f, size: std::sync::atomic::AtomicI64::new(0) })
    }

    /// Establece el tamaño `em` en píxeles; se llama bajo el Mutex.
    fn set(&self, l: &Lib, em: f32) -> bool {
        let s = (em * 64.0).round().max(64.0) as c_long;
        if self.size.load(std::sync::atomic::Ordering::Relaxed) == s as i64 {
            return true;
        }
        // SAFETY: el objeto Face sigue válido y está protegido por el Mutex.
        let ok = unsafe { (l.set_char_size)(self.face, 0, s, 72, 72) } == 0;
        if ok {
            self.size.store(s as i64, std::sync::atomic::Ordering::Relaxed);
        }
        ok
    }

    /// Devuelve las métricas de ascenso y descenso de la línea (en píxeles ajustados a la cuadrícula) para el tamaño `em`.
    pub fn metrics(&self, em: f32) -> Option<(i32, i32)> {
        let l = lib()?;
        let _g = LOCK.lock().ok()?;
        if !self.set(l, em) {
            return None;
        }
        // SAFETY: `size` se inicializa mediante set_char_size; comprueba el puntero antes de desreferenciarlo.
        let sz = unsafe { (*self.face).size };
        if sz.is_null() {
            return None;
        }
        let m = unsafe { &(*sz).metrics };
        let asc = (m.ascender.saturating_add(32) >> 6).clamp(i32::MIN as c_long, i32::MAX as c_long) as i32;
        let desc = (m.descender.saturating_neg().saturating_add(32) >> 6).clamp(i32::MIN as c_long, i32::MAX as c_long) as i32;
        Some((asc, desc))
    }

    /// Devuelve un glifo con hinting: cobertura 0…255 y desplazamientos desde la línea base (el desplazamiento superior es negativo hacia arriba).
    pub fn glyph(&self, em: f32, ch: char) -> Option<Glyph> {
        let l = lib()?;
        let _g = LOCK.lock().ok()?;
        if !self.set(l, em) {
            return None;
        }
        // SAFETY: el objeto Face sigue válido y está protegido por el Mutex; slot y bitmap se leen inmediatamente después de cargar el glifo.
        unsafe {
            let gi = (l.get_char_index)(self.face, ch as c_ulong);
            if gi == 0 || (l.load_glyph)(self.face, gi, LOAD_RENDER | LOAD_NO_BITMAP | HINT) != 0 {
                return None;
            }
            let sp = (*self.face).glyph;
            if sp.is_null() {
                return None;
            }
            let s = &*sp;
            let adv = (s.advance[0].saturating_add(32) >> 6).clamp(i32::MIN as c_long, i32::MAX as c_long) as i32;
            let b = &s.bitmap;
            let (w, h) = (b.width as usize, b.rows as usize);
            if b.pixel_mode == PIXEL_MODE_GRAY && w > 0 && h > 0 {
                if let (Ok(wi), Ok(hi), Some(cov)) = (i32::try_from(w), i32::try_from(h), copy_bitmap(b.buffer, w, h, b.pitch)) {
                    return Some(Glyph { w: wi, h: hi, left: s.bitmap_left, top: s.bitmap_top.saturating_neg(), adv, cov });
                }
            }
            Some(Glyph { w: 0, h: 0, left: 0, top: 0, adv, cov: vec![] })
        }
    }

    /// Devuelve el ancho del carácter en píxeles después del hinting.
    pub fn advance(&self, em: f32, ch: char) -> Option<i32> {
        let l = lib()?;
        let _g = LOCK.lock().ok()?;
        if !self.set(l, em) {
            return None;
        }
        // SAFETY: igual que en glyph, pero sin rasterizar.
        unsafe {
            let gi = (l.get_char_index)(self.face, ch as c_ulong);
            if gi == 0 || (l.load_glyph)(self.face, gi, LOAD_NO_BITMAP | HINT) != 0 {
                return None;
            }
            let sp = (*self.face).glyph;
            if sp.is_null() {
                return None;
            }
            Some((((*sp).advance[0].saturating_add(32) >> 6).clamp(i32::MIN as c_long, i32::MAX as c_long)) as i32)
        }
    }
}

/// Copia el mapa FT_Bitmap a un búfer compacto de arriba hacia abajo. Si `pitch` es negativo, el buffer de FreeType
/// apunta a la fila inferior (dirección menor), no a la superior.
unsafe fn copy_bitmap(buf: *const u8, w: usize, h: usize, pitch: i32) -> Option<Vec<u8>> {
    const MAX_DIM: usize = 4096;
    let stride = pitch.unsigned_abs() as usize;
    if buf.is_null() || w == 0 || h == 0 || w > MAX_DIM || h > MAX_DIM || stride < w || stride > MAX_DIM * 4 {
        return None;
    }
    let span = h.checked_mul(stride)?;
    if span > isize::MAX as usize {
        return None;
    }
    let total = w.checked_mul(h)?;
    let mut cov = vec![0u8; total];
    for y in 0..h {
        let src_row = if pitch >= 0 { y } else { h - 1 - y };
        let row = buf.add(src_row * stride);
        std::ptr::copy_nonoverlapping(row, cov.as_mut_ptr().add(y * w), w);
    }
    Some(cov)
}

#[cfg(test)]
mod tests {
    use super::copy_bitmap;

    #[test]
    fn copy_bitmap_handles_positive_and_negative_pitch() {
        // Matriz 2×2 con paso de 3 bytes (1 byte de alineación).
        let raw = [10u8, 20, 99, 30, 40, 88];
        let top_down = unsafe { copy_bitmap(raw.as_ptr(), 2, 2, 3) }.unwrap();
        assert_eq!(top_down, vec![10, 20, 30, 40]);

        // Con pitch negativo, las filas del búfer se almacenan de abajo hacia arriba desde buffer[0].
        let bottom_up = unsafe { copy_bitmap(raw.as_ptr(), 2, 2, -3) }.unwrap();
        assert_eq!(bottom_up, vec![30, 40, 10, 20]);

        // Paso menor que el ancho, dimensiones nulas o excesivas: devuelve None de forma segura.
        assert!(unsafe { copy_bitmap(raw.as_ptr(), 4, 2, 3) }.is_none());
        assert!(unsafe { copy_bitmap(std::ptr::null(), 2, 2, 2) }.is_none());
        assert!(unsafe { copy_bitmap(raw.as_ptr(), 5000, 2, 5000) }.is_none());
    }
}
