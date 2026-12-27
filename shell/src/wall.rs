// 壁纸: propia imagen o píxeles desde la paleta (aspire-shell recolor escribe wallpaper.png). La propia
// se prepara en un hilo — decod, recorte o ajuste a pantalla, células, coloreado en paleta,
// atenuación — y llega en Msg::Wall ya lista: la pantalla la dibuja sin recálculo. El mismo
// resultado va a la pantalla de inicio de sesión (login.rs → /var/lib/aspire-greet/look/wall.png). Aquí también está la pestaña «fondos».

use crate::app::{App, Msg, SKind, State};
use crate::config::{self, Settings};
use crate::font::PX;
use crate::gfx::{BoxStyle, Img, C, R};
use crate::settings::{opt_btn, title};
use crate::theme::Theme;
use crate::ui::{Act, Tone, Ui};
use image::RgbaImage;
use std::path::{Path, PathBuf};

pub const FITS: &[(&str, &str)] = &[("fill", "llenar"), ("fit", "ajustar")];
pub const TONES: &[(&str, &str)] = &[("", "tal cual"), ("tint", "muro de acento"), ("palette", "tonos de paleta")];
const BAYER4: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// tamaño de celda en píxeles de pantalla para wallPixel 1..8
pub fn cell(p: i32) -> u32 {
    [1, 2, 3, 4, 6, 8, 12, 16][(p.clamp(1, 8) - 1) as usize]
}

/// imágenes que el shell decodifica él mismo: fondos, selección de fondos, frames skwd-wall
pub const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp", "avif", "gif", "bmp", "tif", "tiff"];
const DEFAULT_WALLPAPER: &[u8] = include_bytes!("../assets/aspire-retro-wallpaper.png");

pub fn default_wallpaper_path() -> PathBuf {
    aspire_px::paths::data_dir().join("aspire-shell/wallpapers/aspire-retro.png")
}

/// FNV-1a64 del fondo por defecto anterior (Retro sin icono): una copia materializada
/// intacta con esa huella se renueva al fondo actual; una editada por el usuario, no.
const PREV_DEFAULT_WALLPAPER_FNV: u64 = 0xb4e1_27bd_3536_b196;

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

fn materialize_default_wallpaper(path: &Path) -> Result<(), String> {
    if path != default_wallpaper_path() {
        return Ok(());
    }
    if path.is_file() {
        let outdated = std::fs::read(path)
            .map(|bytes| bytes.len() != DEFAULT_WALLPAPER.len() && fnv1a64(&bytes) == PREV_DEFAULT_WALLPAPER_FNV)
            .unwrap_or(false);
        if !outdated {
            return Ok(());
        }
    }
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().ok_or_else(|| "wallpaper path has no parent directory".to_string())?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = path.with_file_name(format!(".{name}.tmp-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
    let write = (|| {
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(DEFAULT_WALLPAPER)?;
        file.sync_all()?;
        std::fs::rename(&tmp, path)
    })();
    if write.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    write.map_err(|e| e.to_string())
}

pub fn decodable(p: &Path) -> bool {
    p.extension().is_some_and(|e| IMAGES.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
}

/// vídeos que el motor propio anima vía ffmpeg (mp4/webm/mov/mkv/avi)
pub const VIDEOS: &[&str] = &["mp4", "webm", "mov", "mkv", "avi"];

pub fn is_video(p: &Path) -> bool {
    p.extension().is_some_and(|e| VIDEOS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))
}

/// «como portada»: el mayor trozo del centro de la imagen sw×sh con proporciones tw×th — x, y, ancho, alto
pub fn cover_rect(sw: u32, sh: u32, tw: u32, th: u32) -> (u32, u32, u32, u32) {
    let (cw, ch) = if sw as u64 * th as u64 > sh as u64 * tw as u64 { ((sh as u64 * tw as u64 / th as u64) as u32, sh) } else { (sw, (sw as u64 * th as u64 / tw as u64) as u32) };
    let (cw, ch) = (cw.clamp(1, sw.max(1)), ch.clamp(1, sh.max(1)));
    ((sw - cw.min(sw)) / 2, (sh - ch.min(sh)) / 2, cw, ch)
}

fn largest_output_size(sizes: impl IntoIterator<Item = (i32, i32)>) -> Option<(i32, i32)> {
    sizes.into_iter().filter(|(w, h)| *w > 0 && *h > 0).max_by_key(|(w, h)| i64::from(*w) * i64::from(*h))
}

/// propia imagen (con ~ expandido) o None — píxeles desde paleta
pub fn own(s: &Settings) -> Option<PathBuf> {
    let p = s.wallpaper.trim();
    if p.is_empty() {
        return None;
    }
    Some(aspire_px::paths::expand(p))
}

/// qué dibujar: imagen seleccionada en skwd-wall (si está activo y eligió algo), en caso contrario propia
pub fn source(st: &State) -> Option<PathBuf> {
    match (&st.skwd.pick, st.set.wall_skwd) {
        (Some((p, _)), true) => Some(p.clone()),
        _ => own(&st.set),
    }
}

/// acento tomado de la imagen: «paleta desde fondos», si paleta no la lleva skwd-wall
fn accent_from_image(s: &Settings) -> bool {
    s.wall_accent && !(s.wall_skwd && s.wall_skwd_colors)
}

pub fn generated() -> PathBuf {
    config::state_dir().join("wallpaper.png")
}

fn name_of(list: &[(&str, &'static str)], id: &str) -> &'static str {
    list.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or(list[0].1)
}

fn next_of(list: &[(&'static str, &str)], id: &str) -> &'static str {
    let i = list.iter().position(|x| x.0 == id).unwrap_or(0);
    list[(i + 1) % list.len()].0
}

/// todo de lo que depende la imagen lista; misma clave — no hay nada que recalcular
#[derive(Clone)]
pub struct Job {
    path: PathBuf,
    own: bool,
    w: u32,
    h: u32,
    cell: u32,
    fit: bool,
    tone: String,
    dim: f32,
    accent: bool,
    /// esquema paleta desde fondos (#31): tonal | vibrant | content | muted | mono
    scheme: String,
    /// modo claro/oscuro: el tono HCT del acento (40 claro / 80 oscuro, como en Material)
    light: bool,
    /// tonos paleta de fondo a texto
    ramp: [u32; 6],
}

impl Job {
    /// src — imagen (wall::source) o None: píxeles desde paleta
    pub fn new(s: &Settings, t: &Theme, w: i32, h: i32, src: Option<PathBuf>) -> Job {
        let own = src;
        Job {
            own: own.is_some(),
            path: own.unwrap_or_else(generated),
            w: w.max(1) as u32,
            h: h.max(1) as u32,
            cell: cell(s.wall_pixel),
            fit: s.wall_fit == "fit",
            tone: s.wall_tone.clone(),
            dim: s.wall_dim.clamp(0.0, 0.8),
            accent: accent_from_image(s),
            scheme: s.wall_scheme.clone(),
            light: t.light,
            ramp: [t.bg.0, t.dim.0, t.blood.0, t.red.0, t.ember.0, t.text.0],
        }
    }

    pub fn key(&self) -> String {
        let m = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        // y «paleta desde fondos»: activada en esa misma imagen — acento hay que recalcular
        format!("{:?}|{m:?}|{}|{}x{}|{}|{}|{}|{}|{:x?}|{}|{}|{}", self.path, self.own, self.w, self.h, self.cell, self.fit, self.tone, self.dim, self.ramp, self.accent, self.scheme, self.light)
    }
}

fn decode(path: &Path) -> Result<image::DynamicImage, String> {
    image::ImageReader::open(path)
        .and_then(image::ImageReader::with_guessed_format)
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(|e| e.to_string())
}

/// cadencia de la animación de vídeo propia (el filtro fps de ffmpeg recorta a esto)
const ANIM_FPS_MS: u64 = 42;

fn gif_delay_ms(frame: &image::Frame) -> u32 {
    let (numerator, denominator) = frame.delay().numer_denom_ms();
    let raw = numerator.checked_div(denominator).unwrap_or(0);
    if raw == 0 {
        // la especificación GIF trata 0 como 100 ms
        100
    } else {
        raw.max(20)
    }
}

/// Primer fotograma de un vídeo vía ffmpeg, ya escalado/recortado a tw×th («llenar»)
fn video_first_frame(path: &Path, tw: u32, th: u32) -> Result<image::DynamicImage, String> {
    use std::io::Read;
    let vf = format!("scale={tw}:{th}:force_original_aspect_ratio=increase,crop={tw}:{th}");
    let mut child = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-vf", &vf, "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("ffmpeg no disponible ({e})"))?;
    let frame_bytes = (tw as usize).saturating_mul(th as usize).saturating_mul(4);
    let mut raw = vec![0u8; frame_bytes];
    let read = child.stdout.take().map(|mut pipe| pipe.read_exact(&mut raw)).transpose();
    let _ = child.wait();
    read.map_err(|e| e.to_string())?;
    image::RgbaImage::from_raw(tw, th, raw)
        .map(image::DynamicImage::ImageRgba8)
        .ok_or_else(|| "ffmpeg no pudo decodificar el vídeo".to_string())
}

/// ¿Cuántos fotogramas tiene el GIF? (pasada de conteo para saber si anima)
fn gif_frame_count(path: &Path) -> usize {
    use image::AnimationDecoder;
    let Ok(reader) = image::ImageReader::open(path).and_then(image::ImageReader::with_guessed_format) else { return 0 };
    let Ok(decoder) = image::codecs::gif::GifDecoder::new(reader.into_inner()) else { return 0 };
    decoder.into_frames().count()
}

/// Resultado de preparar un fondo: un fotograma listo y, si anima, el trabajo
/// para el hilo de animación (que decodifica en streaming, sin guardarlos todos).
pub struct Prepared {
    pub frame: Option<Img>,
    pub accent: Option<u32>,
    pub anim: Option<Job>,
}

impl Prepared {
    fn single(img: Img) -> Prepared {
        Prepared { frame: Some(img), accent: None, anim: None }
    }

    pub fn first(self) -> Option<Img> {
        self.frame
    }
}

/// Hilo de animación propia: decodifica fotograma a fotograma (ffmpeg en bucle o GIF)
/// y los manda por Msg::WallFrame a su cadencia. Memoria constante (un fotograma en
/// vuelo); termina cuando la generación deja de ser la vigente.
fn run_anim(job: Job, gen: u64, counter: std::sync::Arc<std::sync::atomic::AtomicU64>, tx: calloop::channel::Sender<crate::app::Msg>) {
    use std::io::Read;
    use std::time::Duration;
    let bg = C(job.ramp[0]);
    let (tw, th) = ((job.w / job.cell).max(1), (job.h / job.cell).max(1));
    let alive = |counter: &std::sync::atomic::AtomicU64| counter.load(std::sync::atomic::Ordering::SeqCst) == gen;
    'outer: while alive(&counter) {
        if is_video(&job.path) {
            // ffmpeg en bucle continuo: decodifica/escalado ya al tamaño de pantalla (tw×th),
            // no al tamaño original del vídeo. hwaccel auto es best-effort (fallback abajo).
            let vf = format!("fps={:.4},scale={tw}:{th}:force_original_aspect_ratio=increase,crop={tw}:{th}", 1000.0 / ANIM_FPS_MS as f64);
            let frame_bytes = (tw as usize).saturating_mul(th as usize).saturating_mul(4);
            let mut spawned = None;
            for hw in [true, false] {
                let mut cmd = std::process::Command::new("ffmpeg");
                if hw {
                    cmd.args(["-hwaccel", "auto"]);
                }
                cmd.args(["-v", "error", "-stream_loop", "-1", "-i"])
                    .arg(&job.path)
                    .args(["-an", "-sn", "-dn", "-vf", &vf, "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::null());
                let mut child = match cmd.spawn() {
                    Ok(child) => child,
                    Err(_) => continue,
                };
                let mut pipe = match child.stdout.take() {
                    Some(pipe) => pipe,
                    None => { let _ = child.kill(); let _ = child.wait(); continue; }
                };
                // prueba leer el primer frame para confirmar que este modo funciona
                let mut first = vec![0u8; frame_bytes];
                if pipe.read_exact(&mut first).is_err() {
                    let _ = child.kill();
                    let _ = child.wait();
                    continue;
                }
                spawned = Some((child, pipe, first));
                break;
            }
            let Some((mut child, mut pipe, mut raw)) = spawned else { return };
            loop {
                if !alive(&counter) {
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                }
                if let Some(img) = image::RgbaImage::from_raw(tw, th, raw) {
                    let done = process_own(image::DynamicImage::ImageRgba8(img), &job, bg);
                    if tx.send(crate::app::Msg::WallFrame(gen, done)).is_err() {
                        let _ = child.kill();
                        let _ = child.wait();
                        return;
                    }
                }
                std::thread::sleep(Duration::from_millis(ANIM_FPS_MS));
                raw = vec![0u8; frame_bytes];
                if pipe.read_exact(&mut raw).is_err() {
                    break; // EOF o error: se reabre fuera (con -stream_loop no debería pasar)
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            continue 'outer;
        }
        // GIF: iterar los fotogramas y volver a abrir al terminar (bucle)
        let Ok(file) = std::fs::File::open(&job.path) else { return };
        let Ok(decoder) = image::codecs::gif::GifDecoder::new(std::io::BufReader::new(file)) else { return };
        use image::AnimationDecoder;
        for frame in decoder.into_frames() {
            if !alive(&counter) {
                return;
            }
            let Ok(frame) = frame else { continue 'outer };
            let delay = gif_delay_ms(&frame);
            let done = process_own(image::DynamicImage::ImageRgba8(frame.into_buffer()), &job, bg);
            if tx.send(crate::app::Msg::WallFrame(gen, done)).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(u64::from(delay)));
        }
    }
}

/// un fotograma propio listo: ajuste a pantalla, tono, compuesto y atenuación
fn process_own(src: image::DynamicImage, j: &Job, bg: C) -> Img {
    let (sw, sh) = (src.width(), src.height());
    let (tw, th) = ((j.w / j.cell).max(1), (j.h / j.cell).max(1));
    let filt = image::imageops::FilterType::Triangle;
    let mut out = if j.fit {
        let k = (tw as f32 / sw as f32).min(th as f32 / sh as f32);
        let (rw, rh) = (((sw as f32 * k).round() as u32).clamp(1, tw), ((sh as f32 * k).round() as u32).clamp(1, th));
        let resized = src.resize_exact(rw, rh, filt);
        drop(src);
        let mut pic = resized.to_rgba8();
        tone(&mut pic, j);
        let (r, g, b) = bg.rgbf();
        let mut o = RgbaImage::from_pixel(tw, th, image::Rgba([(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255]));
        image::imageops::overlay(&mut o, &pic, ((tw - rw) / 2) as i64, ((th - rh) / 2) as i64);
        o
    } else if sw == tw && sh == th {
        // ya al tamaño destino (p. ej. fotograma de vídeo): sin recorte ni filtrado
        let mut o = src.to_rgba8();
        tone(&mut o, j);
        o
    } else {
        // resize_to_fill recorta y reduce directamente desde el formato decodificado.
        let resized = src.resize_to_fill(tw, th, filt);
        drop(src);
        let mut o = resized.to_rgba8();
        tone(&mut o, j);
        o
    };
    composite_background(&mut out, bg);
    dim(&mut out, bg, j.dim);
    let img = crate::icons::from_rgba(&out);
    drop(out);
    img
}

/// imagen lista y (si se pidió) acento desde ella; si anima (GIF de varios fotogramas
/// o vídeo), el primer fotograma listo + el trabajo para el hilo de animación
pub fn prepare(j: &Job) -> Result<Prepared, String> {
    materialize_default_wallpaper(&j.path)?;
    let bg = C(j.ramp[0]);
    let fail = |error: String| {
        let name = j.path.file_name().unwrap_or_default().to_string_lossy();
        format!("{}: {name} ({error})", crate::tf!("не удалось загрузить фон", "Could not load wallpaper", "Não foi possível carregar o papel de parede"))
    };
    if !j.own {
        // generadas ya en paleta y a cuarto de pantalla: solo atenuación
        let src = decode(&j.path).map_err(fail)?;
        let mut i = src.into_rgba8();
        composite_background(&mut i, bg);
        dim(&mut i, bg, j.dim);
        let img = crate::icons::from_rgba(&i);
        drop(i);
        aspire_px::trim_heap();
        return Ok(Prepared::single(img));
    }
    let (tw, th) = ((j.w / j.cell).max(1), (j.h / j.cell).max(1));
    let (first, anim) = if is_video(&j.path) {
        (video_first_frame(&j.path, tw, th).map_err(fail)?, true)
    } else {
        let src = decode(&j.path).map_err(fail)?;
        let animated = gif_frame_count(&j.path) > 1;
        (src, animated)
    };
    let accent = if j.accent { dominant(&first.thumbnail(64, 64).to_rgba8(), &j.scheme, j.light) } else { None };
    let img = process_own(first, j, bg);
    // devolver al sistema tanto el decodificado como la imagen temporal RGBA
    aspire_px::trim_heap();
    Ok(Prepared { frame: Some(img), accent, anim: anim.then(|| j.clone()) })
}

fn composite_background(img: &mut RgbaImage, bg: C) {
    let base = [((bg.0 >> 16) & 255), ((bg.0 >> 8) & 255), (bg.0 & 255)];
    for p in img.pixels_mut() {
        let a = p.0[3] as u32;
        if a < 255 {
            let inv = 255 - a;
            for (channel, &background) in p.0[..3].iter_mut().zip(&base) {
                *channel = ((*channel as u32 * a + background * inv + 127) / 255) as u8;
            }
            p.0[3] = 255;
        }
    }
}

fn lum(p: &image::Rgba<u8>) -> f32 {
    (0.299 * p.0[0] as f32 + 0.587 * p.0[1] as f32 + 0.114 * p.0[2] as f32) / 255.0
}

/// coloreado: brillo imagen → tonos paleta (estirado entre percentil 2 y 98)
fn tone(i: &mut RgbaImage, j: &Job) {
    if j.tone != "tint" && j.tone != "palette" {
        return;
    }
    let mut hist = [0u32; 256];
    for p in i.pixels() {
        hist[(lum(p) * 255.0) as usize] += 1;
    }
    let n = i.width() * i.height();
    let at = |q: f32| {
        let (mut acc, lim) = (0, (n as f32 * q) as u32);
        hist.iter().position(|c| {
            acc += c;
            acc > lim
        })
        .unwrap_or(0) as f32
            / 255.0
    };
    let (lo, hi) = (at(0.02), at(0.98));
    let span = (hi - lo).max(0.1);
    let r = j.ramp.map(C);
    let w = i.width();
    for (k, p) in i.pixels_mut().enumerate() {
        let l = ((lum(p) - lo) / span).clamp(0.0, 1.0);
        let c = if j.tone == "palette" {
            // celda = píxel imagen: dithering bayer entre tonos vecinos
            let (x, y) = (k as u32 % w, k as u32 / w);
            let d = BAYER4[((y & 3) * 4 + (x & 3)) as usize] as f32 / 16.0 - 0.47;
            r[(l * 5.0 + d).round().clamp(0.0, 5.0) as usize]
        } else if l < 0.6 {
            r[0].lerp(r[3], l / 0.6)
        } else {
            r[3].lerp(r[5], (l - 0.6) / 0.4)
        };
        let (cr, cg, cb) = c.rgbf();
        p.0 = [(cr * 255.0) as u8, (cg * 255.0) as u8, (cb * 255.0) as u8, 255];
    }
}

fn dim(i: &mut RgbaImage, bg: C, k: f32) {
    if k <= 0.0 {
        return;
    }
    let (r, g, b) = bg.rgbf();
    let to = [r * 255.0, g * 255.0, b * 255.0];
    for p in i.pixels_mut() {
        for c in 0..3 {
            p.0[c] = (p.0[c] as f32 + (to[c] - p.0[c] as f32) * k).round() as u8;
        }
    }
}

/// esquemas paleta desde fondos (#31): id y nombre
pub const SCHEMES: [(&str, &str); 5] = [("tonal", "tonal"), ("vibrant", "vibrante"), ("content", "como en imagen"), ("muted", "aturdida"), ("mono", "monocromo")];

/// color principal de la imagen, estilo Matugen (Material Color Utilities):
/// tono de origen elegido en espacio HCT (CAM16) con puntuación √población × croma²
/// (un color vivo minoritario puede mandar, como la preferencia por saturación de
/// Matugen, sin que una mota diminuta tape al fondo), y acento primario del esquema
/// a tono fijo (80 oscuro / 40 claro) con el croma del esquema (tonal = TonalSpot 36,
/// vibrant 200, content = el de la imagen, muted = Neutral 12, mono = 0), recortado
/// a la gamut sRGB bajando el croma. Sin candidatos (imagen gris o casi negra) no hay
/// acento nuevo: None, como antes.
fn dominant(i: &RgbaImage, scheme: &str, light: bool) -> Option<u32> {
    #[derive(Clone, Copy, Default)]
    struct Bin {
        cos: f64,
        sin: f64,
        chroma: f64,
        n: u32,
    }
    let cam = Cam16::new();
    let mut bins = [Bin::default(); 24];
    let mut total: u32 = 0;
    for p in i.pixels() {
        if p.0[3] < 128 {
            continue;
        }
        let (h, c, t) = cam.srgb_to_hct(p.0[0], p.0[1], p.0[2]);
        if c < 10.0 || !(12.0..=92.0).contains(&t) {
            continue;
        }
        let w = c * c;
        let hr = h.to_radians();
        let bin = &mut bins[((h / 15.0) as usize).min(23)];
        bin.n += 1;
        total += 1;
        bin.cos += w * hr.cos();
        bin.sin += w * hr.sin();
        bin.chroma += c;
    }
    if total == 0 {
        return None;
    }
    // cestas vecinas juntas: el tono en frontera no se parte en dos
    let total = total as f64;
    let (_, k) = bins.iter().enumerate().map(|(k, b)| {
        let n = bins[(k + 23) % 24].n as f64 * 0.5 + b.n as f64 + bins[(k + 1) % 24].n as f64 * 0.5;
        let mean_c = if b.n > 0 { b.chroma / b.n as f64 } else { 0.0 };
        ((n / total).sqrt() * mean_c * mean_c, k)
    }).max_by(|a, b| a.0.total_cmp(&b.0))?;
    let best = &bins[k];
    if best.n < 8 {
        return None;
    }
    let hue = best.sin.atan2(best.cos).to_degrees().rem_euclid(360.0);
    let src_chroma = best.chroma / best.n as f64;
    let chroma = match scheme {
        "vibrant" => 200.0,
        "content" => src_chroma.min(200.0),
        "muted" => 12.0,
        "mono" => 0.0,
        _ => 36.0,
    };
    let tone = if light { 40.0 } else { 80.0 };
    Some(cam.hct_to_srgb(hue, chroma, tone))
}

// ── CAM16 / HCT (formulación de Material Color Utilities, sin dependencias) ──
// HCT = tono CAM16 + croma CAM16 + tono L* de CIE XYZ. La inversa busca J para el
// tono pedido y baja el croma hasta entrar en gamut sRGB, como el solver de MCU.

const SRGB2XYZ: [[f64; 3]; 3] = [[0.41233895, 0.35762064, 0.18051042], [0.2126, 0.7152, 0.0722], [0.01932141, 0.11916382, 0.95034411]];
const CAM16_M: [[f64; 3]; 3] = [[0.401288, 0.650173, -0.051461], [-0.250268, 1.204414, 0.045854], [-0.002079, 0.048952, 0.953127]];
const CAM16_WHITE: [f64; 3] = [95.047, 100.0, 108.883];
const CAM16_LA: f64 = 200.0;
const CAM16_CS: f64 = 0.69;
const CAM16_N: f64 = 18.2649 / CAM16_LA;
/// sistema oponente: (11a, 9b, A/Nbb+0.305) en función de (R', G', B')
const CAM16_OPP: [[f64; 3]; 3] = [[11.0, -12.0, 1.0], [1.0, 1.0, -2.0], [2.0, 1.0, 0.05]];

fn mul3(m: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2], m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2], m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2]]
}

fn inv3(m: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let (a, b, c) = (m[0][0], m[0][1], m[0][2]);
    let (d, e, f) = (m[1][0], m[1][1], m[1][2]);
    let (g, h, i) = (m[2][0], m[2][1], m[2][2]);
    let (big_a, big_b, big_c) = (e * i - f * h, -(d * i - f * g), d * h - e * g);
    let det = a * big_a + b * big_b + c * big_c;
    [
        [big_a / det, -(b * i - c * h) / det, (b * f - c * e) / det],
        [big_b / det, (a * i - c * g) / det, -(a * f - c * d) / det],
        [big_c / det, -(a * h - b * g) / det, (a * e - b * d) / det],
    ]
}

fn solve3(m: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    let mut x = [[m[0][0], m[0][1], m[0][2], v[0]], [m[1][0], m[1][1], m[1][2], v[1]], [m[2][0], m[2][1], m[2][2], v[2]]];
    for col in 0..3 {
        let piv = (col..3).max_by(|&r1, &r2| x[r1][col].abs().total_cmp(&x[r2][col].abs())).unwrap_or(col);
        x.swap(col, piv);
        for r in 0..3 {
            if r != col {
                let f = x[r][col] / x[col][col];
                for cc in col..4 {
                    x[r][cc] -= f * x[col][cc];
                }
            }
        }
    }
    [x[0][3] / x[0][0], x[1][3] / x[1][1], x[2][3] / x[2][2]]
}

fn tone_of_y(y: f64) -> f64 {
    let yr = y / 100.0;
    if yr <= 0.008856 { 903.3 * yr } else { 116.0 * yr.cbrt() - 16.0 }
}

struct Cam16 {
    /// adaptación cromática D65 por canal (surround medio, F=1)
    d: [f64; 3],
    fl: f64,
    aw: f64,
    xyz2rgb: [[f64; 3]; 3],
    m_inv: [[f64; 3]; 3],
}

impl Cam16 {
    fn new() -> Cam16 {
        let white_cone = mul3(&CAM16_M, CAM16_WHITE);
        let d = white_cone.map(|w| (100.0 / w).min(1.0));
        let fl = ((CAM16_CS * CAM16_CS * CAM16_LA * CAM16_N.sqrt()) / (100.0 * (CAM16_CS + 1.0)) + 50.0 / (CAM16_CS + 1.0)).powf(0.25);
        let mut cam = Cam16 { d, fl, aw: 0.0, xyz2rgb: inv3(&SRGB2XYZ), m_inv: inv3(&CAM16_M) };
        let rp = [cam.compress(cam.d[0] * white_cone[0]), cam.compress(cam.d[1] * white_cone[1]), cam.compress(cam.d[2] * white_cone[2])];
        cam.aw = (2.0 * rp[0] + rp[1] + rp[2] / 20.0 - 0.305) * Self::nbb();
        cam
    }

    fn nbb() -> f64 {
        0.725 / CAM16_N.powf(0.2)
    }
    fn z() -> f64 {
        1.48 + CAM16_N.sqrt()
    }
    fn chroma_k() -> f64 {
        (1.64 - 0.29f64.powf(CAM16_N)).powf(0.73)
    }

    fn compress(&self, ra: f64) -> f64 {
        let x = self.fl * ra / 100.0;
        let ax = x.abs();
        x.signum() * (400.0 * ax.powf(0.42) / (27.13 + ax.powf(0.42)) + 0.1) * CAM16_LA.powf(0.2)
    }

    fn expand(&self, rp: f64) -> f64 {
        let x = rp / CAM16_LA.powf(0.2);
        let ax = (x.abs() - 0.1).max(0.0);
        x.signum() * (100.0 / self.fl) * (27.13 * ax / (400.0 - ax).max(1e-9)).powf(1.0 / 0.42)
    }

    fn adapted(&self, xyz: [f64; 3]) -> [f64; 3] {
        let rgb = mul3(&CAM16_M, xyz);
        [self.d[0] * rgb[0], self.d[1] * rgb[1], self.d[2] * rgb[2]]
    }

    /// XYZ (blanco Y=100) -> (J, C, h en grados)
    fn forward(&self, xyz: [f64; 3]) -> (f64, f64, f64) {
        let ra = self.adapted(xyz);
        let rp = [self.compress(ra[0]), self.compress(ra[1]), self.compress(ra[2])];
        let a = (2.0 * rp[0] + rp[1] + rp[2] / 20.0 - 0.305) * Self::nbb();
        let j = if a > 0.0 && self.aw > 0.0 { 100.0 * (a / self.aw).powf(CAM16_CS * Self::z()) } else { 0.0 };
        let oa = rp[0] + (-12.0 * rp[1] + rp[2]) / 11.0;
        let ob = (rp[0] + rp[1] - 2.0 * rp[2]) / 9.0;
        let h = ob.atan2(oa).to_degrees().rem_euclid(360.0);
        let et = 0.25 * (h.to_radians() + 2.0).cos() + 0.95;
        let denom = rp[0] + rp[1] + (21.0 / 20.0) * rp[2];
        let t = if denom != 0.0 { (50000.0 / 13.0) * Self::nbb() * et * oa.hypot(ob) / denom } else { 0.0 };
        let c = if t > 0.0 && j > 0.0 { t.powf(0.9) * (j / 100.0).sqrt() * Self::chroma_k() } else { 0.0 };
        (j, c, h)
    }

    /// (J, C, h) -> XYZ: la magnitud oponente sale de igualar el denominador de t
    fn inverse(&self, j: f64, c: f64, h: f64) -> [f64; 3] {
        if j <= 0.0 {
            return [0.0, 0.0, 0.0];
        }
        let hr = h.to_radians();
        let et = 0.25 * (hr + 2.0).cos() + 0.95;
        let a = self.aw * (j / 100.0).powf(1.0 / (CAM16_CS * Self::z()));
        let s = a / Self::nbb() + 0.305;
        let u = solve3(&CAM16_OPP, [0.0, 0.0, s]);
        let rp = if c <= 0.0 {
            u
        } else {
            let v = solve3(&CAM16_OPP, [11.0 * hr.cos(), 9.0 * hr.sin(), 0.0]);
            let t = (c / ((j / 100.0).sqrt() * Self::chroma_k())).powf(1.0 / 0.9);
            let k = (50000.0 / 13.0) * Self::nbb() * et;
            let sum_u = u[0] + u[1] + (21.0 / 20.0) * u[2];
            let sum_v = v[0] + v[1] + (21.0 / 20.0) * v[2];
            let den = k / t - sum_v;
            let m = if den != 0.0 { sum_u / den } else { 0.0 };
            [u[0] + m * v[0], u[1] + m * v[1], u[2] + m * v[2]]
        };
        let ra = [self.expand(rp[0]), self.expand(rp[1]), self.expand(rp[2])];
        let rgb = [ra[0] / self.d[0], ra[1] / self.d[1], ra[2] / self.d[2]];
        mul3(&self.m_inv, rgb)
    }

    fn srgb_to_hct(&self, r: u8, g: u8, b: u8) -> (f64, f64, f64) {
        let lin = |c: u8| {
            let c = c as f64 / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        let xyz0 = mul3(&SRGB2XYZ, [lin(r), lin(g), lin(b)]);
        let xyz = [100.0 * xyz0[0], 100.0 * xyz0[1], 100.0 * xyz0[2]];
        let (_, c, h) = self.forward(xyz);
        (h, c, tone_of_y(xyz[1]))
    }

    fn xyz_for_tone(&self, h: f64, c: f64, tone: f64) -> [f64; 3] {
        let (mut lo, mut hi) = (0.0, 100.0);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if tone_of_y(self.inverse(mid, c, h)[1]) < tone { lo = mid } else { hi = mid }
        }
        self.inverse((lo + hi) / 2.0, c, h)
    }

    fn in_gamut(&self, h: f64, c: f64, tone: f64) -> bool {
        let lin = mul3(&self.xyz2rgb, self.xyz_for_tone(h, c, tone).map(|v| v / 100.0));
        lin.iter().all(|&v| (-0.0001..=1.0001).contains(&v))
    }

    /// HCT -> sRGB 0xRRGGBB, bajando el croma hasta entrar en gamut (como MCU)
    fn hct_to_srgb(&self, h: f64, c: f64, tone: f64) -> u32 {
        if tone <= 0.0 {
            return 0;
        }
        let mut c = if tone >= 100.0 { 0.0 } else { c };
        if !self.in_gamut(h, c, tone) {
            let (mut lo, mut hi) = (0.0, c);
            for _ in 0..16 {
                let mid = (lo + hi) / 2.0;
                if self.in_gamut(h, mid, tone) { lo = mid } else { hi = mid }
            }
            c = lo;
        }
        let lin = mul3(&self.xyz2rgb, self.xyz_for_tone(h, c, tone).map(|v| v / 100.0));
        let ch = |v: f64| {
            let v = v.clamp(0.0, 1.0);
            let s = if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
            (255.0 * s).round().clamp(0.0, 255.0) as u32
        };
        (ch(lin[0]) << 16) | (ch(lin[1]) << 8) | ch(lin[2])
    }
}

/// lado largo copia fondos que se queda en memoria (wall_park)
const PARK: i32 = 128;

/// lado largo de la copia de preview (pestaña fondos y paso del asistente: hasta 424 px en pantalla)
const PV_MAX: i32 = 848;

/// reducción en entero por medio cuadrado k×k
fn shrink(img: &Img, max: i32) -> Img {
    if img.w <= 0 || img.h <= 0 || img.px.len() < (img.w * img.h) as usize {
        return Img { w: 1, h: 1, px: vec![0xff00_0000] };
    }
    let k = ((img.w.max(img.h) + max - 1) / max).max(1);
    // por lado estrecho cuadrado no más ancho que la imagen (franja 4000×3 no sale del buffer)
    let (kx, ky) = (k.min(img.w), k.min(img.h));
    let (w, h) = (img.w / kx, img.h / ky);
    let n = (kx * ky) as u32;
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let [mut a, mut r, mut g, mut b] = [0u32; 4];
            for j in 0..ky {
                let row = ((y * ky + j) * img.w + x * kx) as usize;
                for &p in &img.px[row..row + kx as usize] {
                    a += p >> 24;
                    r += (p >> 16) & 255;
                    g += (p >> 8) & 255;
                    b += p & 255;
                }
            }
            px.push(((a / n) << 24) | ((r / n) << 16) | ((g / n) << 8) | (b / n));
        }
    }
    Img { w, h, px }
}

/// fondos pantalla completa «como portada» (imagen ya en proporciones pantalla — sin recorte)
pub fn cover(ui: &mut Ui, img: &Img, w: i32, h: i32) {
    aspire_px::face::cover(ui, img, w, h);
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    ui.cv.fill(R::new(0, 0, w, h), t.bg);
    if let Some(img) = &st.wall {
        cover(ui, img, w, h);
    }
}

// ── pestaña «fondos» ──────────────────────────────────────────────────────────
/// preview en proporciones pantalla: lo que hay ahora en el escritorio
pub(crate) fn preview(ui: &mut Ui, st: &State, pv: R) {
    let t = ui.t;
    ui.cv.pxbox(pv, &BoxStyle::new(t.code_bg, t.border));
    let inner = pv.inset(3);
    ui.cv.push_clip(inner);
    ui.cv.fill(inner, t.bg);
    // la copia de preview preparada en wall_ready; la aparcada (128 px) al ampliarse se ve borrosa
    if let Some(img) = st.wall_pv.as_ref().or(st.wall.as_ref()) {
        let k = (inner.w as f32 / img.w as f32).max(inner.h as f32 / img.h as f32);
        let (dw, dh) = ((img.w as f32 * k).ceil() as i32, (img.h as f32 * k).ceil() as i32);
        ui.cv.image_scaled(img, R::new(inner.x + (inner.w - dw) / 2, inner.y + (inner.h - dh) / 2, dw, dh), 1.0);
    }
    ui.cv.pop_clip();
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "imagen");
    ui.toggle(R::new(b.x, y, b.w, 40), "motor fondos Aspire", "apagado: fondos animados externos; memoria liberada", s.wall_engine, Act::SBool("wall_engine"));
    y += 46;
    let pv = R::new(b.x, y, 256, 144);
    preview(ui, st, pv);
    let (rx, rw) = (pv.right() + 16, b.right() - pv.right() - 16);
    let mut ry = y + 2;
    let skwd = s.wall_skwd.then_some(st.skwd.pick.as_ref()).flatten();
    match source(st) {
        Some(p) => {
            // nombre archivo — tal cual, sin traducir
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let f = &mut *ui.f;
            ui.cv.push_clip(R::new(rx, ry, rw, 20));
            ui.cv.text(f, PX, rx, ry, &name, t.text);
            ui.cv.pop_clip();
            ry += 20;
            let what = match skwd.map(|k| k.1.as_str()) {
                Some("video") => "skwd-wall: video, aquí — frame",
                Some("we") => "skwd-wall: escena, aquí — frame",
                Some(_) => "seleccionado en skwd-wall",
                None if p.is_file() => "propia imagen",
                None => "archivo no encontrado",
            };
            ui.text_in(PX, R::new(rx, ry, rw, 18), what, if p.is_file() { t.text_faint } else { t.warn });
        }
        None => {
            ui.text_in(PX, R::new(rx, ry, rw, 20), "píxeles desde paleta", t.text);
            ry += 20;
            ui.text_in(PX, R::new(rx, ry, rw, 18), "se dibujan al cambiar color", t.text_faint);
        }
    }
    ry += 30;
    ui.button(R::new(rx, ry, rw, 28), "seleccionar imagen…", "folder", Tone::Primary, false, true, Act::SWall("pick"));
    ry += 34;
    ui.button(R::new(rx, ry, rw, 28), "píxeles desde paleta", "image", Tone::Plain, false, own(s).is_some(), Act::SWall("reset"));
    y = pv.bottom() + 10;
    if let Some(error) = &st.wall_error {
        y += ui.wrap(PX, R::new(b.x, y, b.w, 42), error, t.warn, 2);
        y += 6;
    }
    let focused = st.field_focus == Some("wall");
    ui.field(R::new(b.x, y, b.w - 130, 30), &st.wall_field, "o ruta a archivo o carpeta", focused, false, Act::SField("wall"));
    ui.button(R::new(b.right() - 120, y + 2, 120, 26), "aplicar", "check", Tone::Primary, false, true, Act::SCycle("wall_apply"));
    y += 40;
    // carpeta fondos (wallDir): desde ella grid selección; vacía — se busca sola (walls.rs dir). Ruta — tal cual, sin traducir; elegir se puede por Aspire Files o diálogo sistema
    let auto = s.wall_dir.trim().is_empty();
    ui.cv.icon("folder", b.x + 2, y + 9, 2, t.text_faint);
    let lw = ui.text_in(PX, R::new(b.x + 22, y, 160, 30), "carpeta", t.text_faint);
    // botones — por ancho etiquetas (portugués más largo)
    let (pw, aw) = (ui.w(PX, "elegir carpeta…") + 44, ui.w(PX, "auto") + 44);
    let bw = if auto { pw } else { pw + 8 + aw };
    let px0 = b.x + 22 + lw + 12;
    let pr = R::new(px0, y, b.right() - bw - 12 - px0, 30);
    if auto {
        ui.text_in(PX, pr, "auto: Pictures/Wallpapers", t.text_dim);
    } else {
        ui.cv.push_clip(pr);
        ui.cv.text_in(ui.f, PX, pr, &aspire_px::paths::pretty(&aspire_px::paths::expand(&s.wall_dir)), t.text);
        ui.cv.pop_clip();
    }
    let mut bx = b.right() - bw;
    if !auto {
        ui.button(R::new(bx, y + 2, aw, 26), "auto", "reboot", Tone::Ghost, false, true, Act::SWall("dir_auto"));
        bx += aw + 8;
    }
    ui.button(R::new(bx, y + 2, pw, 26), "elegir carpeta…", "folder", Tone::Plain, false, crate::proc::files_pick_available(), Act::SWall("dir"));
    y += 44;
    y = title(ui, b.x, y, b.w, "cómo mostrar");
    opt_btn(ui, R::new(b.x, y, half, 26), "ajuste", name_of(FITS, &s.wall_fit), Act::SWall("fit"));
    opt_btn(ui, R::new(b.x + half + 20, y, half, 26), "coloreado", name_of(TONES, &s.wall_tone), Act::SWall("tone"));
    y += 38;
    let c = cell(s.wall_pixel);
    let ct = if c == 1 { crate::i18n::tr("tal cual").to_string() } else { format!("{c} px") };
    ui.slider(R::new(b.x, y, half, 40), "células píxeles", (s.wall_pixel as f32 - 1.0) / 7.0, &ct, 7, Act::SSlider("wall_pixel", 1.0, 8.0, 7));
    ui.slider(R::new(b.x + half + 20, y, half, 40), "atenuación", s.wall_dim / 0.8, &format!("{:.0}%", s.wall_dim * 100.0), 16, Act::SSlider("wall_dim", 0.0, 0.8, 16));
    y += 54;
    // skwd-wall: sección visible cuando está (o ya activado)
    let has_skwd = s.wall_skwd || st.skwd_here;
    y = title(ui, b.x, y, b.w, if has_skwd { "colores y skwd-wall" } else { "colores" });
    let (lx, rx2) = (b.x, b.x + half + 20);
    let ph = if s.wall_skwd && s.wall_skwd_colors { "paleta lleva skwd-wall" } else { "acento desde imagen" };
    ui.toggle(R::new(lx, y, half, 40), "paleta desde fondos", ph, s.wall_accent, Act::SWall("accent"));
    y += 46;
    if has_skwd {
        // quién dibuja: skwd-paper (video, escenas, transiciones) o shell (imagen en células y tonos)
        let hint = if !s.wall_skwd {
            "selección y video-fondos — en skwd-wall"
        } else if st.skwd.pick.is_none() {
            "espera selección en skwd-wall"
        } else if st.skwd.drawn.is_empty() {
            "imagen dibuja shell"
        } else {
            "dibuja skwd-paper"
        };
        ui.toggle(R::new(lx, y, half, 40), "fondos desde skwd-wall", hint, s.wall_skwd, Act::SBool("wall_skwd"));
        if s.wall_skwd {
            ui.toggle(R::new(rx2, y, half, 40), "su paleta", "acento y tema claro / oscuro", s.wall_skwd_colors, Act::SBool("wall_skwd_colors"));
        }
    }
}

impl App {
    /// recalcular fondos si cambió de lo que dependen (ajustes, paleta, archivo,
    /// tamaño pantalla). Mientras arrastran deslizador fondos — esperamos, cuando suelten.
    pub fn sync_wall(&mut self) {
        if !self.st.set.wall_engine {
            self.wall_job += 1;
            self.wall_anim.store(self.wall_job, std::sync::atomic::Ordering::SeqCst);
            self.wall_key.clear();
            self.wall_reload = false;
            self.st.wall = None;
            self.st.wall_anim = false;
            self.st.wall_pv = None;
            self.st.wall_parked = false;
            self.st.wall_error = None;
            self.st.wall_stamp += 1;
            self.destroy_kind(&SKind::Wall);
            self.widget_contrast();
            self.dirty(&SKind::Modal);
            aspire_px::trim_heap();
            return;
        }
        if matches!(&self.press, Some(p) if matches!(p.act, Act::SSlider(k, ..) if k.starts_with("wall"))) {
            return;
        }
        let sizes = self.output_names().iter().map(|name| self.output_size(name)).collect::<Vec<_>>();
        let (w, h) = largest_output_size(sizes).unwrap_or((1920, 1080));
        let job = Job::new(&self.st.set, &self.st.t, w, h, source(&self.st));
        let key = job.key();
        // y fondos pantalla inicio: cambiaron su aspecto — recalcular, aunque pantalla misma
        let lmode = crate::login::wall_mode(&self.st.set);
        let full = format!("{key}|{lmode}");
        if full == self.wall_key {
            return;
        }
        self.wall_key = full;
        self.wall_job += 1;
        self.wall_anim.store(self.wall_job, std::sync::atomic::Ordering::SeqCst);
        let (n, tx) = (self.wall_job, self.tx.clone());
        let ljob = (lmode == "pixel").then(|| Job::new(&self.st.set, &self.st.t, w, h, None));
        // un hilo fondo con cola «última tarea»: cambios rápidos no generan hilos decodando 4K
        struct Req {
            n: u64,
            job: Job,
            key: String,
            lmode: String,
            ljob: Option<Job>,
            tx: calloop::channel::Sender<Msg>,
        }
        type Slot = std::sync::Arc<(std::sync::Mutex<Option<Req>>, std::sync::Condvar)>;
        static WORKER: std::sync::OnceLock<Slot> = std::sync::OnceLock::new();
        let slot = WORKER.get_or_init(|| {
            let s: Slot = std::sync::Arc::new((std::sync::Mutex::new(None), std::sync::Condvar::new()));
            let w = s.clone();
            let _ = std::thread::Builder::new().name("wall-prep".into()).spawn(move || loop {
                let req = {
                    let (mu, cv) = &*w;
                    let mut g = mu.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        if let Some(r) = g.take() {
                            break r;
                        }
                        g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                    }
                };
                let prepared = prepare(&req.job);
                // pantalla inicio — misma imagen (o propia: greetWall); PNG se escribe después de enviar
                let login = if req.lmode == "desktop" && crate::login::wanted(&req.key) {
                    match &prepared {
                        Ok(p) => p.frame.clone(),
                        _ => None,
                    }
                } else {
                    None
                };
                let _ = req.tx.send(Msg::Wall(req.n, prepared));
                if let Some(i) = login {
                    crate::login::wall(&i, &req.key);
                } else if req.lmode != "desktop" {
                    crate::login::wall_other(req.ljob);
                }
            });
            s
        });
        let (mu, cv) = &**slot;
        *mu.lock().unwrap_or_else(|e| e.into_inner()) = Some(Req { n, job, key, lmode: lmode.to_string(), ljob, tx });
        cv.notify_one();
    }

    pub fn wall_ready(&mut self, n: u64, prepared: Result<Prepared, String>) {
        if n != self.wall_job {
            return;
        }
        let prepared = match prepared {
            Ok(result) => {
                self.st.wall_error = None;
                result
            }
            Err(error) => {
                self.st.wall_error = Some(error.clone());
                self.wall_key.clear();
                self.wall_reload = false;
                self.st.wall_anim = false;
                self.wall_anim.store(n, std::sync::atomic::Ordering::SeqCst);
                self.toast_note(&crate::tf!("обои", "Wallpaper", "Papel de parede"), &error);
                self.dirty(&SKind::Modal);
                return;
            }
        };
        let Prepared { frame, accent, anim } = prepared;
        // detener animación anterior y fijar la nueva generación
        self.wall_anim.store(n, std::sync::atomic::Ordering::SeqCst);
        self.st.wall_anim = anim.is_some();
        self.st.wall = frame.map(std::rc::Rc::new);
        self.st.wall_pv = self.st.wall.as_ref().map(|i| std::rc::Rc::new(shrink(i, PV_MAX)));
        self.st.wall_parked = false;
        self.wall_reload = false;
        self.wall_at = std::time::Instant::now();
        self.st.wall_stamp += 1;
        for s in self.surfs.values_mut() {
            if matches!(s.kind, SKind::Wall | SKind::Curtain) {
                s.dirty = true;
                s.frame_pending = false;
            }
        }
        for l in self.lock_surfs.iter_mut() {
            l.dirty = true;
        }
        self.dirty(&SKind::Modal);
        // nuevos fondos: widgets en ellos — en tono
        self.widget_contrast();
        if let Some(job) = anim {
            let counter = self.wall_anim.clone();
            let tx = self.tx.clone();
            let gen = n;
            let _ = std::thread::Builder::new().name("wall-anim".into()).spawn(move || {
                run_anim(job, gen, counter, tx);
                aspire_px::trim_heap();
            });
        }
        let s = &mut self.st.set;
        if let (Some(a), true) = (accent, accent_from_image(s)) {
            let hex = format!("#{a:06x}");
            if hex != s.accent {
                s.accent = hex.clone();
                self.st.hex.set(&hex);
                self.settings_changed();
            }
        }
    }

    /// fondos ya en compositor: no hace falta imagen completa (1080p — 8 MB, 4K — 33 MB). Queda copia
    /// no más PARK puntos por lado larga: preview pestaña, medición widgets, primer frame
    /// fotograma siguiente del fondo animado propio (streaming)
    pub fn wall_frame(&mut self, n: u64, frame: crate::gfx::Img) {
        if n != self.wall_job || !self.st.wall_anim {
            return;
        }
        self.st.wall = Some(std::rc::Rc::new(frame));
        self.st.wall_stamp = self.st.wall_stamp.wrapping_add(1);
        // no actualizar wall_pv en cada fotograma: ahorro de trabajo/RAM
        for s in self.surfs.values_mut() {
            if matches!(s.kind, SKind::Wall) {
                s.dirty = true;
            }
        }
    }

    /// bloqueo y cortina. Completa recalcula wall_need, cuando vuelva a hacer falta
    pub fn wall_park(&mut self) {
        // fondo animado: se queda el fotograma actual (aparcado/encogido pelearía con el stream)
        if self.st.wall_anim {
            return;
        }
        // algunos compositores (en particular MangoWM con el fondo superpuesto) no envían frame callback
        // para la capa Background: liberamos el enorme pool de SHM cinco segundos después de enviar el cuadro
        let elapsed = self.wall_at.elapsed().as_secs();
        if elapsed >= 5 {
            let mut freed = false;
            for s in self.surfs.values_mut() {
                if s.kind == SKind::Wall && !s.dirty && s.release_pool {
                    s.release_pool = false;
                    s.frame_pending = false;
                    if s.pool.take().is_some() {
                        freed = true;
                    }
                }
            }
            if freed {
                aspire_px::trim_heap();
            }
        }
        let Some(img) = self.st.wall.as_ref() else { return };
        if self.st.modal != Some(crate::app::Modal::Settings) && self.st.wall_pv.take().is_some() {
            aspire_px::trim_heap();
        }
        if self.st.wall_parked || self.st.locked || self.st.curtain.is_some() || img.w.max(img.h) <= PARK {
            return;
        }
        // mientras fondos no mostrados (buffer todavía propio) o acabados de cambiar — pronto
        if elapsed < 10 || self.surfs.values().any(|s| s.kind == SKind::Wall && (s.dirty || s.pool.is_some())) {
            return;
        }
        let small = shrink(img, PARK);
        self.st.wall = Some(std::rc::Rc::new(small));
        self.st.wall_parked = true;
        aspire_px::trim_heap();
    }

    /// imagen completa de nuevo necesaria (fondos redibujar, bloqueo, cortina): recalcular en hilo.
    /// Pantalla inicio no tocarse — clave misma
    pub fn wall_need(&mut self) {
        if !self.st.wall_parked || self.wall_reload {
            return;
        }
        self.wall_reload = true;
        self.wall_key.clear();
        self.sync_wall();
    }

    /// nuevo ruta (vacía — píxeles desde paleta): desde ajustes, IPC y diálogo selección
    pub fn set_wall(&mut self, p: &str) {
        let p = p.trim();
        let p = if p.is_empty() { String::new() } else { aspire_px::paths::expand(p).to_string_lossy().to_string() };
        self.st.set.wallpaper = p.clone();
        self.st.wall_field.set(&p);
        self.st.field_focus = None;
        self.settings_changed();
    }

    pub fn wall_click(&mut self, a: &Act) -> bool {
        let Act::SWall(k) = a else { return false };
        let s = &mut self.st.set;
        match *k {
            // grid imágenes carpeta fondos (walls.rs); otro archivo y carpeta — por diálogo elección
            "pick" => {
                self.walls_open(true);
                return true;
            }
            // desde panel control: selección fondos sola, sin volver a ajustes
            "browse" => {
                self.close_popup();
                self.walls_open(false);
                return true;
            }
            "reset" => {
                self.set_wall("");
                return true;
            }
            // carpeta fondos: elegir por diálogo o volver «auto»; se guarda sola (flush)
            "dir" => {
                self.wall_dir_ask();
                return true;
            }
            // de la selección de fondos: foto sin celdas
            "cells_off" => {
                s.wall_pixel = 1;
                self.settings_changed();
                self.dirty(&SKind::Modal);
                return true;
            }
            "dir_auto" => {
                s.wall_dir.clear();
                self.dirty(&SKind::Modal);
                return true;
            }
            "fit" => s.wall_fit = next_of(FITS, &s.wall_fit).into(),
            "tone" => s.wall_tone = next_of(TONES, &s.wall_tone).into(),
            "accent" => s.wall_accent = !s.wall_accent,
            "scheme" => s.wall_scheme = next_of(&SCHEMES, &s.wall_scheme).into(),
            _ => return false,
        }
        // paleta/esquema desde fondos: manda la imagen, fuera la paleta .yaml/guardada
        if matches!(a, Act::SWall("accent" | "scheme")) && s.wall_accent {
            self.leave_yaml(true);
        }
        self.settings_changed();
        true
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use aspire_px::gfx::Img;

    #[test]
    fn wallpaper_decoder_uses_file_contents_and_reports_broken_images() {
        let dir = std::env::temp_dir().join(format!("aspire-wall-decode-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mislabeled = dir.join("image.data");
        image::RgbaImage::from_pixel(8, 8, image::Rgba([90, 120, 150, 255])).save_with_format(&mislabeled, image::ImageFormat::Png).unwrap();
        assert_eq!(super::decode(&mislabeled).unwrap().to_rgba8().get_pixel(0, 0).0, [90, 120, 150, 255]);

        let broken = dir.join("broken.png");
        std::fs::write(&broken, b"not an image").unwrap();
        let job = super::Job {
            own: true,
            path: broken,
            w: 8,
            h: 8,
            cell: 1,
            fit: false,
            tone: String::new(),
            dim: 0.0,
            accent: false,
            scheme: String::new(),
            light: false,
            ramp: [0; 6],
        };
        assert!(super::prepare(&job).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bundled_retro_wallpaper_is_full_hd_and_decodable() {
        let image = image::load_from_memory(super::DEFAULT_WALLPAPER).unwrap();
        assert_eq!((image.width(), image.height()), (1920, 1080));
    }

    #[test]
    fn transparent_wallpaper_pixels_are_composited_over_the_shell_background() {
        let dir = std::env::temp_dir().join(format!("aspire-wall-alpha-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("transparent.png");
        image::RgbaImage::from_vec(2, 1, vec![
            255, 0, 0, 0,
            255, 0, 0, 128,
        ])
        .unwrap()
        .save(&path)
        .unwrap();
        let job = super::Job {
            own: true,
            path,
            w: 2,
            h: 1,
            cell: 1,
            fit: false,
            tone: String::new(),
            dim: 0.0,
            accent: false,
            scheme: String::new(),
            light: false,
            ramp: [0xff12_3456; 6],
        };

        let Some(img) = super::prepare(&job).unwrap().first() else { panic!("expected wallpaper image") };
        assert_eq!(img.px[0], 0xff12_3456);
        assert_eq!(img.px[1], 0xff89_1a2b);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn animated_gif_prepares_first_frame_and_anim_job() {
        let dir = std::env::temp_dir().join(format!("aspire-wall-gif-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("anim.gif");
        {
            let file = std::fs::File::create(&path).unwrap();
            let mut encoder = image::codecs::gif::GifEncoder::new(file);
            for color in [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]] {
                let delay = image::Delay::from_saturating_duration(std::time::Duration::from_millis(100));
                let frame = image::Frame::from_parts(image::RgbaImage::from_pixel(8, 8, image::Rgba(color)), 0, 0, delay);
                encoder.encode_frame(frame).unwrap();
            }
        }
        let job = super::Job {
            own: true,
            path: path.clone(),
            w: 8,
            h: 8,
            cell: 1,
            fit: false,
            tone: String::new(),
            dim: 0.0,
            accent: false,
            scheme: String::new(),
            light: false,
            ramp: [0xff000000; 6],
        };
        let prepared = super::prepare(&job).unwrap();
        assert!(prepared.anim.is_some(), "animated gif should request streaming anim");
        let img = prepared.frame.expect("first frame");
        assert_eq!((img.w, img.h), (8, 8));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn animated_video_prepares_first_frame_and_anim_job() {
        let dir = std::env::temp_dir().join(format!("aspire-wall-video-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("anim.mp4");
        let made = std::process::Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "lavfi", "-i", "color=c=red:s=64x64:d=1:r=24", "-c:v", "libx264", "-pix_fmt", "yuv420p"])
            .arg(&path)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !made || !path.is_file() {
            let _ = std::fs::remove_dir_all(&dir);
            return; // sin ffmpeg no hay nada que comprobar
        }
        assert!(super::is_video(&path));
        let job = super::Job {
            own: true,
            path: path.clone(),
            w: 16,
            h: 16,
            cell: 1,
            fit: false,
            tone: String::new(),
            dim: 0.0,
            accent: false,
            scheme: String::new(),
            light: false,
            ramp: [0xff000000; 6],
        };
        let prepared = super::prepare(&job).unwrap();
        assert!(prepared.anim.is_some(), "animated video should request streaming anim");
        let img = prepared.frame.expect("first frame");
        assert_eq!((img.w, img.h), (16, 16));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wallpaper_master_uses_the_largest_active_output_size() {
        assert_eq!(super::largest_output_size([(1680, 1050), (1920, 1080)]), Some((1920, 1080)));
        assert_eq!(super::largest_output_size([(0, 1080), (1920, 0)]), None);
    }

    #[test]
    fn wallpaper_picker_extensions_cover_common_formats() {
        for ext in ["png", "jpg", "jpeg", "webp", "avif", "gif", "bmp", "tif", "tiff"] {
            assert!(super::decodable(Path::new(&format!("wallpaper.{ext}"))), "{ext}");
        }
    }

    #[test]
    fn shrink_odd_sizes() {
        for (w, h) in [(4000, 3), (3, 4000), (1, 1), (1920, 1080), (641, 2)] {
            let img = Img { w, h, px: vec![0xff10_2030; (w * h) as usize] };
            let s = super::shrink(&img, 640);
            assert!(s.w >= 1 && s.h >= 1 && s.w <= 640 && s.h <= 640 && s.px.len() == (s.w * s.h) as usize);
            assert_eq!(s.px[0], 0xff10_2030);
        }
    }

    fn solid(rgb: u32) -> image::RgbaImage {
        image::RgbaImage::from_pixel(16, 16, image::Rgba([(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255]))
    }

    fn close(rgb: u32, want: u32, tol: i32) {
        for sh in [16, 8, 0] {
            let (got, exp) = (((rgb >> sh) & 255) as i32, ((want >> sh) & 255) as i32);
            assert!((got - exp).abs() <= tol, "{rgb:06x} vs {want:06x} (tol {tol})");
        }
    }

    #[test]
    fn hct_roundtrip_keeps_srgb_colors() {
        let cam = super::Cam16::new();
        for rgb in [0xff0000u32, 0x00ff00, 0x0000ff, 0x3a6fd8, 0xe86a10, 0xf2c214, 0x808080] {
            let (h, c, t) = cam.srgb_to_hct((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
            close(cam.hct_to_srgb(h, c, t), rgb, 1);
        }
    }

    #[test]
    fn wallpaper_schemes_match_matugen_primaries() {
        // oráculo: matugen 4.2 (color/image, --prefer saturation); tolerancia porque
        // el CAM16 de aquí sigue la especificación y el de matugen puede variar ±unos puntos
        let cases = [
            (0x3a6fd8, "tonal", false, 0xb0c6ff),
            (0x3a6fd8, "tonal", true, 0x475d92),
            (0x3a6fd8, "vibrant", true, 0x0058cc),
            (0x3a6fd8, "muted", false, 0xc2c6d6),
            (0xe86a10, "tonal", false, 0xffb690),
            (0xf2c214, "vibrant", false, 0xf1c100),
            (0xff0000, "tonal", false, 0xffb4a8),
        ];
        for (rgb, scheme, light, want) in cases {
            let got = super::dominant(&solid(rgb), scheme, light).unwrap_or_else(|| panic!("no accent for {rgb:06x}"));
            close(got, want, 12);
        }
    }

    #[test]
    fn wallpaper_accent_prefers_vivid_over_majority_grey_and_skips_grey_images() {
        // 70 % gris azulado apagado + 30 % naranja vivo: manda el naranja (como matugen)
        let mut img = image::RgbaImage::from_pixel(20, 20, image::Rgba([0x6b, 0x7c, 0x8d, 255]));
        for y in 0..20 {
            for x in 14..20 {
                img.put_pixel(x, y, image::Rgba([0xe8, 0x6a, 0x10, 255]));
            }
        }
        let got = super::dominant(&img, "tonal", false).unwrap_or_else(|| panic!("no accent"));
        close(got, 0xffb690, 16);
        // fondo apagado mayoritario + franja viva minoritaria: manda la franja
        // (oráculo matugen --prefer saturation sobre la misma idea: #e3c46d)
        let mut img = image::RgbaImage::from_pixel(20, 20, image::Rgba([0x2e, 0x5a, 0x66, 255]));
        for y in 0..20 {
            for x in 17..20 {
                img.put_pixel(x, y, image::Rgba([0xf2, 0xc2, 0x14, 255]));
            }
        }
        let got = super::dominant(&img, "tonal", false).unwrap_or_else(|| panic!("no accent"));
        close(got, 0xe3c46d, 16);
        assert_eq!(super::dominant(&solid(0x808080), "tonal", false), None);
        // mono: gris claro sin tono (el matiz residual del blanco D65 es pequeño)
        let mono = super::dominant(&solid(0x3a6fd8), "mono", false).unwrap_or_else(|| panic!("no mono accent"));
        let (r, g, b) = (((mono >> 16) & 255) as i32, ((mono >> 8) & 255) as i32, (mono & 255) as i32);
        assert!(r.max(g).max(b) - r.min(g).min(b) <= 16, "mono not grey: {mono:06x}");
    }
}
