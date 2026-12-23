// Картинки: список в папке, декодирование в нити (с соседями наперёд), правка (поворот,
// отражение, кадр), сохранение, корзина.

use crate::gfx::Img;
use image::{AnimationDecoder, ImageDecoder, RgbaImage};
use std::path::{Path, PathBuf};

// только то, что умеет декодер (фичи image в Cargo.toml): файл из списка, который не открыть, — хуже его отсутствия
pub const EXTS: &[&str] = &["png", "jpg", "jpeg", "jpe", "gif", "webp", "bmp", "ico", "tga", "pnm", "pbm", "pgm", "ppm"];

pub fn is_image(p: &Path) -> bool {
    p.extension().map(|e| EXTS.contains(&e.to_string_lossy().to_lowercase().as_str())).unwrap_or(false)
}

/// картинки папки по имени («естественный» порядок)
pub fn siblings(p: &Path) -> Vec<PathBuf> {
    let dir = if p.is_dir() { p.to_path_buf() } else { p.parent().map(|d| d.to_path_buf()).unwrap_or_default() };
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_file() && is_image(p)).collect()).unwrap_or_default();
    v.sort_by(|a, b| aspire_px::paths::natural(&a.file_name().unwrap_or_default().to_string_lossy(), &b.file_name().unwrap_or_default().to_string_lossy()));
    v
}

pub struct Pic {
    pub path: PathBuf,
    /// кадры (у gif/webp может быть много) и их длительность, мс
    pub frames: Vec<(RgbaImage, u32)>,
    pub bytes: u64,
    pub format: String,
    pub edited: bool,
}

impl Pic {
    pub fn w(&self) -> u32 {
        self.frames.first().map(|f| f.0.width()).unwrap_or(0)
    }
    pub fn h(&self) -> u32 {
        self.frames.first().map(|f| f.0.height()).unwrap_or(0)
    }
    pub fn has_alpha(&self) -> bool {
        self.frames.first().map(|f| f.0.pixels().step_by(97).any(|p| p.0[3] < 250)).unwrap_or(false)
    }
}

/// кадры анимации с потолком: не больше 600 и 1 ГБ вместе (GIF 4000×4000 на тысячу кадров
/// иначе съел бы всю память раньше, чем мы их обрежем)
const ANIM_MAX_BYTES: u64 = 1 << 30;

fn animation_limits(dec: &impl ImageDecoder) -> image::ImageResult<image::Limits> {
    let mut limits = image::Limits::default();
    // Декодеру нужны буферы текущего кадра, холста и предыдущего состояния.
    limits.max_alloc = Some(ANIM_MAX_BYTES / 4);
    let (w, h) = dec.dimensions();
    limits.reserve(u64::from(w).saturating_mul(u64::from(h)).saturating_mul(4))?;
    limits.max_alloc = Some(ANIM_MAX_BYTES);
    Ok(limits)
}

fn capped(fr: image::Frames<'_>) -> Result<Vec<image::Frame>, image::ImageError> {
    let mut out = vec![];
    let mut total = 0u64;
    for f in fr.take(600) {
        let f = f?;
        total += f.buffer().len() as u64;
        if total > ANIM_MAX_BYTES {
            break;
        }
        out.push(f);
    }
    Ok(out)
}

pub fn load(p: &Path) -> Result<Pic, String> {
    let bytes = std::fs::metadata(p).map(|m| m.len()).map_err(|e| e.to_string())?;
    let rd = image::ImageReader::open(p).map_err(|e| e.to_string())?.with_guessed_format().map_err(|e| e.to_string())?;
    let fmt = rd.format();
    let format = fmt.map(|f| format!("{f:?}").to_uppercase()).unwrap_or_default();
    // анимация
    let anim = |frames: Vec<image::Frame>| -> Vec<(RgbaImage, u32)> {
        frames.into_iter().take(600).map(|f| {
            let (n, d) = f.delay().numer_denom_ms();
            let ms = if d == 0 { 100 } else { (n / d).max(20) };
            (f.into_buffer(), ms)
        }).collect()
    };
    if fmt == Some(image::ImageFormat::Gif) {
        let f = std::io::BufReader::new(std::fs::File::open(p).map_err(|e| e.to_string())?);
        if let Ok(mut dec) = image::codecs::gif::GifDecoder::new(f) {
            let limits = animation_limits(&dec).map_err(|e| e.to_string())?;
            dec.set_limits(limits).map_err(|e| e.to_string())?;
            if let Ok(fr) = capped(dec.into_frames()) {
                if !fr.is_empty() {
                    return Ok(Pic { path: p.into(), frames: anim(fr), bytes, format, edited: false });
                }
            }
        }
    }
    if fmt == Some(image::ImageFormat::WebP) {
        let f = std::io::BufReader::new(std::fs::File::open(p).map_err(|e| e.to_string())?);
        if let Ok(dec) = image::codecs::webp::WebPDecoder::new(f) {
            if dec.has_animation() {
                animation_limits(&dec).map_err(|e| e.to_string())?;
                if let Ok(fr) = capped(dec.into_frames()) {
                    if !fr.is_empty() {
                        return Ok(Pic { path: p.into(), frames: anim(fr), bytes, format, edited: false });
                    }
                }
            }
        }
    }
    let mut rd = rd;
    let mut lim = image::Limits::default();
    lim.max_alloc = Some(1 << 30);
    rd.limits(lim);
    let img = rd.decode().map_err(|e| e.to_string())?;
    Ok(Pic { path: p.into(), frames: vec![(img.to_rgba8(), 0)], bytes, format, edited: false })
}

/// RGBA → предумноженные ARGB для холста
pub fn to_img(r: &RgbaImage) -> Img {
    crate::icons::from_rgba(r)
}

/// уменьшенная копия (сглаженная) — когда картинка больше окна
pub fn scaled(r: &RgbaImage, w: u32, h: u32) -> Img {
    to_img(&image::imageops::resize(r, w.max(1), h.max(1), image::imageops::FilterType::Triangle))
}

pub fn save(pic: &Pic, to: &Path) -> Result<(), String> {
    use std::io::{BufWriter, ErrorKind, Write};
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let f = &pic.frames.first().ok_or("пусто")?.0;
    let ext = to.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // Имя временного файла не зависит от длины имени снимка. Пишем в открытый файл без повторного открытия по пути.
    let pid = std::process::id();
    for _ in 0..32 {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = to.with_file_name(format!(".aspire-view-{pid}-{seq}.tmp"));
        let file = match std::fs::File::create_new(&tmp) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        };
        let result = (|| {
            let mut out = BufWriter::new(file);
            if ext == "jpg" || ext == "jpeg" {
                // jpeg без альфы, качество 92
                let rgb = image::DynamicImage::ImageRgba8(f.clone()).to_rgb8();
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&rgb)
            } else {
                let fmt = image::ImageFormat::from_extension(&ext).unwrap_or(image::ImageFormat::Png);
                f.write_to(&mut out, fmt)
            }.map_err(|e| e.to_string())?;
            out.flush().map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, to).map_err(|e| e.to_string())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        return result;
    }
    Err(std::io::Error::from(ErrorKind::AlreadyExists).to_string())
}

/// в корзину freedesktop: общая с aspire-files (aspire_px::trash: своя корзина на чужом диске — только
/// настоящая папка 0700, запись о файле создаётся первой и атомарно)
pub fn trash(p: &Path) -> Result<(), String> {
    match aspire_px::trash::put(p) {
        Ok(_) => Ok(()),
        Err(aspire_px::trash::PutErr::NoTrash) => Err(crate::i18n::tr("корзина недоступна").to_string()),
        Err(aspire_px::trash::PutErr::Io(e)) => Err(e.to_string()),
    }
}

pub fn human(n: u64) -> String {
    let u = if crate::i18n::translated() { ["B", "KB", "MB", "GB"] } else { ["Б", "КБ", "МБ", "ГБ"] }; // i18n-ok
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < 3 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{n} {}", u[0]) } else { format!("{v:.1} {}", u[i]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_to_long_name() {
        let dir = aspire_px::paths::private_tmp("aspire-view-save").unwrap();
        let path = dir.join(format!("{}.png", "a".repeat(246)));
        let pixels = RgbaImage::from_pixel(2, 3, image::Rgba([1, 2, 3, 255]));
        let pic = Pic { path: path.clone(), frames: vec![(pixels.clone(), 0)], bytes: 0, format: String::new(), edited: true };
        save(&pic, &path).unwrap();
        assert_eq!(load(&path).unwrap().frames[0].0, pixels);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    // каждое расширение из EXTS открывается: список и фичи image в Cargo.toml не расходятся
    #[test]
    fn every_listed_extension_opens() {
        let dir = aspire_px::paths::private_tmp("aspire-view-ext").unwrap();
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(4, 4, |x, y| image::Rgb([x as u8 * 60, y as u8 * 60, 90])));
        for ext in EXTS {
            let fmt = match *ext {
                "jpe" => image::ImageFormat::Jpeg,
                e => image::ImageFormat::from_extension(e).unwrap_or_else(|| panic!("{e}: unknown to image")),
            };
            let p = dir.join(format!("t.{ext}"));
            // в настоящем ICO PNG всегда с альфой: декодер другого не берёт
            let img = if fmt == image::ImageFormat::Ico { image::DynamicImage::ImageRgba8(img.to_rgba8()) } else { img.clone() };
            img.save_with_format(&p, fmt).unwrap_or_else(|e| panic!("{ext}: {e}"));
            if let Err(e) = load(&p) { panic!("{ext} does not open: {e}") }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
