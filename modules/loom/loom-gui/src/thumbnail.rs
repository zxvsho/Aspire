use fast_image_resize::{images::Image, FilterType, PixelType, ResizeAlg, ResizeOptions, Resizer};
use loom_core::extract::decode_image;
use loom_core::store::Paths;
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::{
    cell::RefCell,
    collections::VecDeque,
    fs::{self, File, OpenOptions},
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

type Preview = (SharedPixelBuffer<Rgba8Pixel>, String);
type FileVersion = (PathBuf, SystemTime, u64, u64, u64, i64, i64, u32);
const THUMB_SIZE: u32 = 256;
const PREVIEW_SIZE: u32 = 1200;
const RECENT_CACHE_CAPACITY: usize = 2;
const THUMB_DISK_LIMIT: u64 = 32 * 1024 * 1024;
const PREVIEW_DISK_LIMIT: u64 = 64 * 1024 * 1024;
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

#[derive(Clone)]
struct Rendered {
    image: SharedPixelBuffer<Rgba8Pixel>,
    original: (u32, u32),
}

impl Rendered {
    fn into_preview(self, path: &Path) -> Preview {
        let (width, height) = self.original;
        (
            self.image,
            format!("{width} × {height} · {}", path.display()),
        )
    }
}

thread_local! {
    static RECENT: RefCell<VecDeque<(FileVersion, Rendered)>> =
        const { RefCell::new(VecDeque::new()) };
}

/// Miniatura rápida para las cuadrículas (Local y Wallhaven). Usa una caché
/// en disco independiente de la vista previa grande.
pub fn load(path: &Path) -> Result<SharedPixelBuffer<Rgba8Pixel>, String> {
    decode_cached(
        path,
        THUMB_SIZE,
        "thumbs-v2",
        FilterType::Bilinear,
        THUMB_DISK_LIMIT,
    )
    .map(|preview| preview.image)
}

/// Vista previa grande del editor. Se guarda en caché para que volver a una
/// imagen ya abierta sea instantáneo.
pub fn preview(path: &Path) -> Result<Preview, String> {
    decode_cached(
        path,
        PREVIEW_SIZE,
        "previews-v2",
        FilterType::Lanczos3,
        PREVIEW_DISK_LIMIT,
    )
    .map(|rendered| rendered.into_preview(path))
}

/// La caché de vista previa se escribe en el hilo de trabajo.
pub fn flush_preview_cache() {}

fn decode_cached(
    path: &Path,
    max_side: u32,
    folder: &str,
    filter: FilterType,
    disk_limit: u64,
) -> Result<Rendered, String> {
    let Some(version) = file_version(path, max_side) else {
        return decode(path, max_side, filter);
    };
    RECENT.with_borrow_mut(|cache| {
        if let Some(index) = cache.iter().position(|(key, _)| *key == version) {
            let entry = cache.remove(index).unwrap();
            let rendered = entry.1.clone();
            cache.push_front(entry);
            return Ok(rendered);
        }
        let disk_path = Paths::from_env().ok().map(|paths| {
            let mut key = DefaultHasher::new();
            version.hash(&mut key);
            paths
                .cache
                .join(folder)
                .join(format!("{:016x}.rgba", key.finish()))
        });
        let rendered = match disk_path.as_deref().and_then(read_cached) {
            Some(rendered) => rendered,
            None => {
                let rendered = decode(path, max_side, filter)?;
                if let Some(destination) = disk_path {
                    let _ = write_cached(&destination, &rendered, disk_limit);
                }
                rendered
            }
        };
        cache.retain(|(key, _)| key.0 != path);
        cache.push_front((version, rendered.clone()));
        cache.truncate(RECENT_CACHE_CAPACITY);
        Ok(rendered)
    })
}

fn file_version(path: &Path, max_side: u32) -> Option<FileVersion> {
    let metadata = fs::metadata(path).ok()?;
    Some((
        path.to_owned(),
        metadata.modified().ok()?,
        metadata.len(),
        metadata.dev(),
        metadata.ino(),
        metadata.ctime(),
        metadata.ctime_nsec(),
        max_side,
    ))
}

fn read_cached(path: &Path) -> Option<Rendered> {
    let mut file = File::open(path).ok()?;
    let mut header = [0; 16];
    file.read_exact(&mut header).ok()?;
    let dimension = |index| u32::from_le_bytes(header[index..index + 4].try_into().unwrap());
    let (width, height) = (dimension(0), dimension(4));
    let original = (dimension(8), dimension(12));
    if !(1..=PREVIEW_SIZE).contains(&width)
        || !(1..=PREVIEW_SIZE).contains(&height)
        || original.0 < width
        || original.1 < height
        || original.0 > 24_000
        || original.1 > 24_000
    {
        return None;
    }
    let pixel_bytes = u64::from(width) * u64::from(height) * 4;
    if file.metadata().ok()?.len() != 16 + pixel_bytes {
        return None;
    }
    let mut image = SharedPixelBuffer::<Rgba8Pixel>::new(width, height);
    file.read_exact(image.make_mut_bytes()).ok()?;
    // Renovar el mtime mantiene vivas las miniaturas que se usan a menudo.
    let _ = file.set_modified(SystemTime::now());
    Some(Rendered { image, original })
}

fn write_cached(path: &Path, preview: &Rendered, disk_limit: u64) -> io::Result<()> {
    let directory = path.parent().expect("preview cache directory");
    fs::create_dir_all(directory)?;
    let temporary = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?;
    let result = (|| {
        for dimension in [
            preview.image.width(),
            preview.image.height(),
            preview.original.0,
            preview.original.1,
        ] {
            file.write_all(&dimension.to_le_bytes())?;
        }
        file.write_all(preview.image.as_bytes())?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    } else {
        trim_cache(directory, path, disk_limit);
    }
    result
}

fn trim_cache(directory: &Path, keep: &Path, disk_limit: u64) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()?.to_str()? != "rgba" {
                return None;
            }
            let metadata = entry.metadata().ok()?;
            Some((metadata.modified().ok()?, metadata.len(), path))
        })
        .collect();
    let mut bytes: u64 = files.iter().map(|(_, size, _)| size).sum();
    if bytes <= disk_limit {
        return;
    }
    files.sort_unstable();
    for (_, size, path) in files {
        if bytes <= disk_limit {
            break;
        }
        if path != keep && fs::remove_file(path).is_ok() {
            bytes -= size;
        }
    }
}

fn decode(path: &Path, max_side: u32, filter: FilterType) -> Result<Rendered, String> {
    let image = decode_image(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let (width, height) = (image.width(), image.height());
    let pixels = if width.max(height) > max_side {
        let scale = f64::from(max_side) / f64::from(width.max(height));
        let fit = |side| (f64::from(side) * scale).round().max(1.0) as u32;
        let (pixels, pixel_type) = match image {
            image::DynamicImage::ImageRgb8(rgb) => (rgb.into_raw(), PixelType::U8x3),
            other => (other.into_rgba8().into_raw(), PixelType::U8x4),
        };
        let source = Image::from_vec_u8(width, height, pixels, pixel_type)
            .map_err(|error| error.to_string())?;
        let mut resized = Image::new(fit(width), fit(height), pixel_type);
        // Una sola pasada de convolución es nítida y bastante más rápida que
        // el supermuestreo, que duplicaba el coste de cada miniatura.
        let options = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(filter));
        Resizer::new()
            .resize(&source, &mut resized, &options)
            .map_err(|error| error.to_string())?;
        let (width, height) = (resized.width(), resized.height());
        if pixel_type == PixelType::U8x3 {
            image::DynamicImage::ImageRgb8(
                image::RgbImage::from_raw(width, height, resized.into_vec())
                    .expect("RGB resize output has the correct size"),
            )
            .into_rgba8()
        } else {
            image::RgbaImage::from_raw(width, height, resized.into_vec())
                .expect("RGBA resize output has the correct size")
        }
    } else {
        image.into_rgba8()
    };
    Ok(Rendered {
        image: SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            pixels.as_raw(),
            pixels.width(),
            pixels.height(),
        ),
        original: (width, height),
    })
}
