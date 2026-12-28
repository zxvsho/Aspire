use crate::color::Rgb;
use crate::error::{LoomError, Result};
use image::{metadata::Cicp, DynamicImage, ImageDecoder, ImageReader};
use moxcms::{ColorProfile, Layout};
use std::path::Path;

pub const MAX_IMAGE_SIDE: u32 = 400;
const MAX_IMAGE_PIXELS: usize = 50_000;

pub fn decode_image(path: &Path) -> Result<DynamicImage> {
    const DECODE_LIMIT: u64 = 320 * 1024 * 1024;
    let error = |error| match error {
        image::ImageError::IoError(source) => LoomError::io(path, source),
        other => LoomError::InvalidScheme(format!("no se pudo leer la imagen: {other}")),
    };
    let mut reader = ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|source| LoomError::io(path, source))?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(DECODE_LIMIT);
    limits.max_image_width = Some(24_000);
    limits.max_image_height = Some(24_000);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(error)?;
    if decoder.total_bytes() > DECODE_LIMIT {
        return Err(LoomError::InvalidScheme(
            "la imagen decodificada supera 320 MiB".into(),
        ));
    }
    let orientation = decoder.orientation().map_err(error)?;
    let profile = decoder.icc_profile().ok().flatten();
    let mut image = DynamicImage::from_decoder(decoder).map_err(error)?;
    if let Some(converted) = profile
        .as_deref()
        .and_then(|profile| convert_icc(&image, profile))
    {
        image = converted;
    } else {
        let _ = image.apply_color_space(Cicp::SRGB, Default::default());
    }
    image.apply_orientation(orientation);
    Ok(image)
}

fn convert_icc(image: &DynamicImage, profile: &[u8]) -> Option<DynamicImage> {
    let profile = ColorProfile::new_from_slice(profile).ok()?;
    let transform = profile
        .create_transform_8bit(
            Layout::Rgba,
            &ColorProfile::new_srgb(),
            Layout::Rgba,
            Default::default(),
        )
        .ok()?;
    let mut pixels = image.to_rgba8();
    let mut row = vec![0; pixels.width() as usize * 4];
    for source in pixels.chunks_exact_mut(row.len()) {
        transform.transform(source, &mut row).ok()?;
        source.copy_from_slice(&row);
    }
    Some(DynamicImage::ImageRgba8(pixels))
}

pub(super) fn decode_and_downscale(path: &Path) -> Result<Vec<Rgb>> {
    let image = decode_image(path)?;
    let (width, height) = (image.width(), image.height());
    if width == 0 || height == 0 {
        return Err(LoomError::InvalidScheme(
            "la imagen tiene dimensiones vacías".to_string(),
        ));
    }

    let max_side = width.max(height);
    let (sample_width, sample_height) = if max_side > MAX_IMAGE_SIDE {
        (
            ((u64::from(width) * u64::from(MAX_IMAGE_SIDE) + u64::from(max_side) / 2)
                / u64::from(max_side))
            .max(1) as u32,
            ((u64::from(height) * u64::from(MAX_IMAGE_SIDE) + u64::from(max_side) / 2)
                / u64::from(max_side))
            .max(1) as u32,
        )
    } else {
        (width, height)
    };
    let mut rgba = image.to_rgba8();
    for pixel in rgba.pixels_mut().filter(|pixel| pixel[3] < 128) {
        pixel[0] = 0;
        pixel[1] = 0;
        pixel[2] = 0;
    }
    let sampled = if (sample_width, sample_height) == (width, height) {
        rgba
    } else {
        image::imageops::resize(
            &rgba,
            sample_width,
            sample_height,
            image::imageops::FilterType::CatmullRom,
        )
    };
    let pixel_count = sampled.as_raw().len() / 4;
    let sample_count = pixel_count.min(MAX_IMAGE_PIXELS);
    let mut pixels = Vec::with_capacity(sample_count);
    for sample_index in 0..sample_count {
        let index = sample_index * pixel_count / sample_count;
        let pixel = sampled.get_pixel(
            (index % sample_width as usize) as u32,
            (index / sample_width as usize) as u32,
        );
        if pixel[3] < 128 {
            continue;
        }
        pixels.push(Rgb::new(pixel[0], pixel[1], pixel[2]));
    }
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_image_is_reported_as_io_error() {
        let directory = tempfile::tempdir().expect("directorio temporal");
        let missing = directory.path().join("no-existe.png");
        assert!(matches!(
            decode_and_downscale(&missing),
            Err(LoomError::Io { .. })
        ));
    }

    #[test]
    fn samples_real_colors_and_ignores_transparent_pixels() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("alpha.png");
        let image = image::RgbaImage::from_fn(514, 24, |x, _| match x {
            0..=255 => image::Rgba([255, 0, 0, 0]),
            256..=383 => image::Rgba([0, 255, 0, 255]),
            _ => image::Rgba([0, 0, 255, 255]),
        });
        image.save(&path).unwrap();
        let samples = decode_and_downscale(&path).unwrap();
        assert!(samples.contains(&Rgb::new(0, 255, 0)));
        assert!(samples.contains(&Rgb::new(0, 0, 255)));
        assert!(samples.iter().all(|sample| sample.r == 0));
    }
}
