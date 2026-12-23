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

fn materialize_default_wallpaper(path: &Path) -> Result<(), String> {
    if path != default_wallpaper_path() || path.is_file() {
        return Ok(());
    }
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let parent = path.parent().ok_or_else(|| "wallpaper path has no parent directory".to_string())?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    if path.is_file() {
        return Ok(());
    }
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
            ramp: [t.bg.0, t.dim.0, t.blood.0, t.red.0, t.ember.0, t.text.0],
        }
    }

    pub fn key(&self) -> String {
        let m = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        // y «paleta desde fondos»: activada en esa misma imagen — acento hay que recalcular
        format!("{:?}|{m:?}|{}|{}x{}|{}|{}|{}|{}|{:x?}|{}|{}", self.path, self.own, self.w, self.h, self.cell, self.fit, self.tone, self.dim, self.ramp, self.accent, self.scheme)
    }
}

fn decode(path: &Path) -> Result<image::DynamicImage, String> {
    image::ImageReader::open(path)
        .and_then(image::ImageReader::with_guessed_format)
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(|e| e.to_string())
}

/// imagen lista y (si se pidió) acento desde ella
pub fn prepare(j: &Job) -> Result<(Option<Img>, Option<u32>), String> {
    materialize_default_wallpaper(&j.path)?;
    let src = decode(&j.path).map_err(|error| {
        let name = j.path.file_name().unwrap_or_default().to_string_lossy();
        format!("{}: {name} ({error})", crate::tf!("не удалось загрузить фон", "Could not load wallpaper", "Não foi possível carregar o papel de parede"))
    })?;
    let bg = C(j.ramp[0]);
    if !j.own {
        // generadas ya en paleta y a cuarto de pantalla: solo atenuación
        let mut i = src.into_rgba8();
        composite_background(&mut i, bg);
        dim(&mut i, bg, j.dim);
        let img = crate::icons::from_rgba(&i);
        drop(i);
        aspire_px::trim_heap();
        return Ok((Some(img), None));
    }
    let (sw, sh) = (src.width(), src.height());
    let accent = if j.accent { dominant(&src.thumbnail(64, 64).to_rgba8(), &j.scheme) } else { None };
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
    // devolver al sistema tanto el decodificado como la imagen temporal RGBA
    aspire_px::trim_heap();
    Ok((Some(img), accent))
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

/// color principal imagen: tono más importante entre saturados y no oscuros,
/// llevado a brillo en el que el acento se lee en paneles oscuros. Esquema decide qué tono pesa
/// (vibrante — el más saturado) y hasta dónde llevarlo
fn dominant(i: &RgbaImage, scheme: &str) -> Option<u32> {
    let mut bins = [(0f32, [0f32; 3]); 24];
    for p in i.pixels() {
        let [r, g, b] = [p.0[0] as f32 / 255.0, p.0[1] as f32 / 255.0, p.0[2] as f32 / 255.0];
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let s = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
        if mx < 0.15 || s < 0.2 {
            continue;
        }
        let h = hue(r, g, b, mx, mn);
        let wt = if scheme == "vibrant" { s * s * s * s * mx } else { s * s * mx };
        let bin = &mut bins[((h / 15.0) as usize).min(23)];
        bin.0 += wt;
        for (c, v) in bin.1.iter_mut().zip([r, g, b]) {
            *c += v * wt;
        }
    }
    let (wt, sum) = bins.iter().enumerate().map(|(k, _)| {
        // cestas vecinas juntas: tono en frontera no se divide a la mitad
        let (a, b, c) = (bins[(k + 23) % 24], bins[k], bins[(k + 1) % 24]);
        (a.0 * 0.5 + b.0 + c.0 * 0.5, b)
    }).max_by(|a, b| a.0.total_cmp(&b.0))?;
    let total: f32 = bins.iter().map(|b| b.0).sum();
    if wt < 0.5 || total < 1.0 || sum.0 <= 0.0 {
        return None;
    }
    let [r, g, b] = sum.1.map(|v| v / sum.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let h = hue(r, g, b, mx, mn);
    let s0 = (mx - mn) / mx.max(1e-3);
    let (s, v) = match scheme {
        "vibrant" => (s0.clamp(0.8, 1.0), mx.clamp(0.85, 0.96)),
        "content" => (s0.clamp(0.3, 0.95), mx.clamp(0.6, 0.95)),
        "muted" => (s0.clamp(0.22, 0.38), mx.clamp(0.66, 0.82)),
        "mono" => (0.06, mx.clamp(0.7, 0.85)),
        _ => (s0.clamp(0.55, 0.9), mx.clamp(0.7, 0.92)),
    };
    Some(hsv(h, s, v))
}

fn hue(r: f32, g: f32, b: f32, mx: f32, mn: f32) -> f32 {
    let d = (mx - mn).max(1e-6);
    let h = if mx == r { (g - b) / d } else if mx == g { 2.0 + (b - r) / d } else { 4.0 + (r - g) / d };
    (h * 60.0).rem_euclid(360.0)
}

fn hsv(h: f32, s: f32, v: f32) -> u32 {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    C::from_f(r + v - c, g + v - c, b + v - c).0 & 0xffffff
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
            self.wall_key.clear();
            self.wall_reload = false;
            self.st.wall = None;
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
                        Ok((Some(img), _)) => Some(img.clone()),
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

    pub fn wall_ready(&mut self, n: u64, prepared: Result<(Option<Img>, Option<u32>), String>) {
        if n != self.wall_job {
            return;
        }
        let (img, accent) = match prepared {
            Ok(result) => {
                self.st.wall_error = None;
                result
            }
            Err(error) => {
                self.st.wall_error = Some(error.clone());
                self.wall_key.clear();
                self.wall_reload = false;
                self.toast_note(&crate::tf!("обои", "Wallpaper", "Papel de parede"), &error);
                self.dirty(&SKind::Modal);
                return;
            }
        };
        self.st.wall = img.map(std::rc::Rc::new);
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
    /// bloqueo y cortina. Completa recalcula wall_need, cuando vuelva a hacer falta
    pub fn wall_park(&mut self) {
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
            ramp: [0xff12_3456; 6],
        };

        let (Some(img), _) = super::prepare(&job).unwrap() else { panic!("expected wallpaper image") };
        assert_eq!(img.px[0], 0xff12_3456);
        assert_eq!(img.px[1], 0xff89_1a2b);
        let _ = std::fs::remove_dir_all(dir);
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
}
