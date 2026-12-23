use crate::theme_engine::{Palette, Rgb, TintyOptions};
use anyhow::{bail, Context, Result};
use std::path::Path;

pub fn from_image(path: &Path, options: &TintyOptions) -> Result<Palette> {
    options.validate()?;
    let image = image::open(path)
        .with_context(|| format!("no se pudo decodificar la imagen {}", path.display()))?;
    let sampled = image.thumbnail(128, 128).to_rgba8();
    let pixels: Vec<[u8; 3]> = sampled
        .pixels()
        .filter(|pixel| pixel.0[3] >= 128)
        .map(|pixel| [pixel.0[0], pixel.0[1], pixel.0[2]])
        .collect();
    if pixels.is_empty() {
        bail!("la imagen no contiene píxeles opacos para extraer colores");
    }

    let mut buckets = vec![pixels];
    while buckets.len() < 16 {
        let Some(index) = buckets
            .iter()
            .enumerate()
            .filter(|(_, bucket)| bucket.len() > 1)
            .max_by_key(|(_, bucket)| bucket_range(bucket) * bucket.len())
            .map(|(index, _)| index)
        else {
            break;
        };
        let mut bucket = buckets.swap_remove(index);
        let channel = widest_channel(&bucket);
        bucket.sort_unstable_by_key(|pixel| pixel[channel]);
        let right = bucket.split_off(bucket.len() / 2);
        buckets.push(bucket);
        buckets.push(right);
    }

    let mut dominant: Vec<(usize, Rgb)> = buckets
        .into_iter()
        .filter(|bucket| !bucket.is_empty())
        .map(|bucket| {
            let count = bucket.len();
            let mut sum = [0u64; 3];
            for pixel in &bucket {
                for channel in 0..3 {
                    sum[channel] += u64::from(pixel[channel]);
                }
            }
            (
                count,
                Rgb {
                    r: (sum[0] / count as u64) as u8,
                    g: (sum[1] / count as u64) as u8,
                    b: (sum[2] / count as u64) as u8,
                },
            )
        })
        .collect();
    dominant.sort_by(|left, right| right.0.cmp(&left.0));
    let source = dominant
        .first()
        .map(|(_, color)| *color)
        .context("no se pudo obtener un color dominante")?;
    palette_from_source(source, options)
}

fn bucket_range(bucket: &[[u8; 3]]) -> usize {
    let mut min = [u8::MAX; 3];
    let mut max = [u8::MIN; 3];
    for pixel in bucket {
        for channel in 0..3 {
            min[channel] = min[channel].min(pixel[channel]);
            max[channel] = max[channel].max(pixel[channel]);
        }
    }
    max.into_iter()
        .zip(min)
        .map(|(max, min)| usize::from(max - min))
        .max()
        .unwrap_or(0)
}

fn widest_channel(bucket: &[[u8; 3]]) -> usize {
    let mut min = [u8::MAX; 3];
    let mut max = [u8::MIN; 3];
    for pixel in bucket {
        for channel in 0..3 {
            min[channel] = min[channel].min(pixel[channel]);
            max[channel] = max[channel].max(pixel[channel]);
        }
    }
    (0..3)
        .max_by_key(|channel| max[*channel] - min[*channel])
        .unwrap_or(0)
}

pub fn palette_from_source(source: Rgb, options: &TintyOptions) -> Result<Palette> {
    options.validate()?;
    let (source_hue, source_saturation, _) = rgb_to_hsl(source);
    let hue = wrap_hue(source_hue);
    let saturation = (source_saturation * 0.82).clamp(0.12, 0.82);
    let dark = options.variant == "dark";
    let (bg_l, bg_alt_l, fg_l, accent_l, text_on_accent_l) = if dark {
        (0.10, 0.16, 0.91, 0.68, 0.08)
    } else {
        (0.97, 0.92, 0.16, 0.48, 0.98)
    };
    let background = hsl_to_rgb(hue, saturation * 0.14, bg_l);
    let background_alt = hsl_to_rgb(hue, saturation * 0.17, bg_alt_l);
    let foreground = hsl_to_rgb(hue, saturation * 0.12, fg_l);
    let selected = hsl_to_rgb(hue, saturation, accent_l);
    let active = hsl_to_rgb(hue, saturation * 0.86, if dark { 0.76 } else { 0.42 });
    let urgent = hsl_to_rgb(6.0, 0.78, if dark { 0.67 } else { 0.48 });
    let selectedtext = hsl_to_rgb(hue, saturation * 0.08, text_on_accent_l);

    let hues = [0.0, 120.0, 60.0, 240.0, 300.0, 180.0];
    let ansi_colors = hues.map(|offset| {
        hsl_to_rgb(
            wrap_hue(hue + offset),
            saturation.max(0.42),
            if dark { 0.63 } else { 0.47 },
        )
    });
    let bright_colors = hues.map(|offset| {
        hsl_to_rgb(
            wrap_hue(hue + offset),
            (saturation + 0.08).min(1.0),
            if dark { 0.79 } else { 0.34 },
        )
    });
    let mut ansi = [None; 16];
    ansi[0] = Some(background);
    ansi[1..7].copy_from_slice(&ansi_colors.map(Some));
    ansi[7] = Some(foreground);
    ansi[8] = Some(background_alt);
    ansi[9..15].copy_from_slice(&bright_colors.map(Some));
    ansi[15] = Some(if dark {
        hsl_to_rgb(hue, saturation * 0.06, 0.98)
    } else {
        hsl_to_rgb(hue, saturation * 0.08, 0.08)
    });

    Ok(Palette {
        background,
        background_alt,
        foreground,
        selected,
        selectedtext,
        active,
        urgent,
        focus: selected,
        ansi,
    })
}

fn wrap_hue(hue: f64) -> f64 {
    hue.rem_euclid(360.0)
}

fn rgb_to_hsl(color: Rgb) -> (f64, f64, f64) {
    let r = f64::from(color.r) / 255.0;
    let g = f64::from(color.g) / 255.0;
    let b = f64::from(color.b) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let lightness = (max + min) / 2.0;
    if (max - min).abs() < f64::EPSILON {
        return (0.0, 0.0, lightness);
    }
    let delta = max - min;
    let saturation = if lightness > 0.5 {
        delta / (2.0 - max - min)
    } else {
        delta / (max + min)
    };
    let hue = if max == r {
        (g - b) / delta + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    } * 60.0;
    (hue, saturation, lightness)
}

fn hsl_to_rgb(hue: f64, saturation: f64, lightness: f64) -> Rgb {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let x = chroma * (1.0 - ((hue / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = lightness - chroma / 2.0;
    let (r, g, b) = match hue.rem_euclid(360.0) {
        h if h < 60.0 => (chroma, x, 0.0),
        h if h < 120.0 => (x, chroma, 0.0),
        h if h < 180.0 => (0.0, chroma, x),
        h if h < 240.0 => (0.0, x, chroma),
        h if h < 300.0 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let channel = |value: f64| ((value + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Rgb {
        r: channel(r),
        g: channel(g),
        b: channel(b),
    }
}

#[cfg(test)]
fn relative_luminance(color: Rgb) -> f64 {
    let linear = |value: u8| {
        let value = f64::from(value) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_has_every_ansi_slot_and_honors_tinty_variants() {
        let options = TintyOptions::default();
        let dark = palette_from_source(Rgb::from_hex("#be5678").unwrap(), &options).unwrap();
        assert!(dark.ansi.iter().all(Option::is_some));
        assert!(relative_luminance(dark.background) < relative_luminance(dark.foreground));

        let light = TintyOptions {
            variant: "light".to_string(),
            ..options
        };
        let light = palette_from_source(Rgb::from_hex("#be5678").unwrap(), &light).unwrap();
        assert!(relative_luminance(light.background) > relative_luminance(light.foreground));
    }

    #[test]
    fn extracts_from_a_real_image_file() {
        let path = std::env::temp_dir().join(format!("loom-image-{}.png", std::process::id()));
        let mut image = image::RgbaImage::new(8, 8);
        for (x, _, pixel) in image.enumerate_pixels_mut() {
            *pixel = if x < 4 {
                image::Rgba([190, 60, 90, 255])
            } else {
                image::Rgba([30, 80, 160, 255])
            };
        }
        image.save(&path).unwrap();
        let palette = from_image(&path, &TintyOptions::default()).unwrap();
        assert_eq!(palette.ansi.len(), 16);
        assert!(palette.ansi.iter().all(Option::is_some));
        std::fs::remove_file(path).unwrap();
    }
}
