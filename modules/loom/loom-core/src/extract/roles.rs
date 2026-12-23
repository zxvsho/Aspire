use super::oklab::hue_distance;
use super::palette::Style;
use super::Algorithm;
use crate::color::{contrast_ratio, relative_luminance, Oklch, Rgb};
use crate::scheme::{slugify, Variant};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy)]
pub(super) struct WeightedColor {
    pub(super) color: Rgb,
    pub(super) fraction: f32,
}

pub(super) fn best_source_color(
    colors: &[WeightedColor],
    target_hue: f32,
    selected_hues: &[f32],
    include_saturated: bool,
) -> Option<Rgb> {
    colors
        .iter()
        .filter_map(|color| {
            let rgb = color.color;
            let lch = rgb.to_oklch();
            (lch.c >= 0.025
                && (include_saturated
                    || [rgb.r, rgb.g, rgb.b].iter().all(|c| (3..253).contains(c))))
            .then_some((*color, lch))
        })
        .min_by(|(left_sample, left), (right_sample, right)| {
            let left_similarity = selected_hues
                .iter()
                .map(|hue| (30.0 - hue_distance(left.h, *hue)).max(0.0))
                .sum::<f32>();
            let right_similarity = selected_hues
                .iter()
                .map(|hue| (30.0 - hue_distance(right.h, *hue)).max(0.0))
                .sum::<f32>();
            let left_score = hue_distance(left.h, target_hue)
                - left_sample.fraction * left.c * 300.0
                + left_similarity;
            let right_score = hue_distance(right.h, target_hue)
                - right_sample.fraction * right.c * 300.0
                + right_similarity;
            left_score.total_cmp(&right_score)
        })
        .map(|(sample, _)| sample.color)
}

pub(super) fn weight_colors(pixels: &[Rgb], quantized: &[Rgb]) -> Vec<WeightedColor> {
    let mut counts = vec![0_usize; quantized.len()];
    let centers: Vec<_> = quantized.iter().map(|color| color.to_oklab()).collect();
    for pixel in pixels {
        let lab = pixel.to_oklab();
        let mut nearest = 0;
        let mut best = f32::INFINITY;
        for (index, center) in centers.iter().enumerate() {
            let distance = super::oklab::distance_squared(lab, *center);
            if distance < best {
                best = distance;
                nearest = index;
            }
        }
        if let Some(count) = counts.get_mut(nearest) {
            *count += 1;
        }
    }
    let total = pixels.len().max(1) as f32;
    quantized
        .iter()
        .copied()
        .zip(counts)
        .map(|(color, count)| WeightedColor {
            color,
            fraction: count as f32 / total,
        })
        .collect()
}

pub(super) fn ensure_contrast(color: Rgb, background: Rgb, minimum: f32) -> Rgb {
    if contrast_ratio(color, background) >= minimum {
        return color;
    }
    let original = color.to_oklch();
    let lighter = relative_luminance(background) < 0.5;
    let (mut low, mut high) = if lighter {
        (original.l, 1.0)
    } else {
        (0.0, original.l)
    };
    for _ in 0..28 {
        let middle = (low + high) / 2.0;
        let candidate = Oklch {
            l: middle,
            c: original.c,
            h: original.h,
        }
        .to_rgb_preserving_hue();
        let meets = contrast_ratio(candidate, background) >= minimum;
        if lighter {
            if meets {
                high = middle;
            } else {
                low = middle;
            }
        } else if meets {
            low = middle;
        } else {
            high = middle;
        }
    }
    let adjusted = Oklch {
        l: if lighter { high } else { low },
        c: original.c,
        h: original.h,
    }
    .to_rgb_preserving_hue();
    if contrast_ratio(adjusted, background) >= minimum {
        adjusted
    } else if lighter {
        Rgb::new(255, 255, 255)
    } else {
        Rgb::new(0, 0, 0)
    }
}

pub(super) fn add_luminance_ladder(
    colors: &mut BTreeMap<String, Rgb>,
    background: Rgb,
    foreground: Rgb,
    variant: Variant,
) {
    let bg = background.to_oklch();
    let fg_lightness = foreground.to_oklch().l;
    let end = if variant == Variant::Dark { 0.99 } else { 0.01 };
    for index in 0..8 {
        let lightness = match (variant, index) {
            (_, 0) => bg.l,
            (_, 5) => fg_lightness,
            (Variant::Dark, 1..=4) => bg.l + (fg_lightness - bg.l) * index as f32 / 5.0,
            (Variant::Dark, 6) => fg_lightness + (end - fg_lightness) * 0.5,
            (Variant::Dark, _) => end,
            (Variant::Light, 1..=4) => bg.l - (bg.l - fg_lightness) * index as f32 / 5.0,
            (Variant::Light, 6) => fg_lightness * 0.5,
            (Variant::Light, _) => end,
        };
        let color = if index == 0 {
            background
        } else if index == 5 {
            foreground
        } else {
            super::oklab::from_lch(lightness, bg.c.min(0.025), bg.h)
        };
        colors.insert(format!("base{index:02}"), color);
    }
}

pub(super) fn coherence_score(accents: &[Rgb], target_hues: &[f32]) -> f32 {
    if accents.is_empty() {
        return 0.0;
    }
    let count = accents.len() as f32;
    let mean_l = accents.iter().map(|color| color.to_oklab().l).sum::<f32>() / count;
    let mean_c = accents.iter().map(|color| color.to_oklch().c).sum::<f32>() / count;
    let lightness_chroma_deviation = accents
        .iter()
        .map(|color| {
            let lch = color.to_oklch();
            (lch.l - mean_l).abs() + (lch.c - mean_c).abs() * 2.0
        })
        .sum::<f32>()
        / count;
    let hue_alignment = accents
        .iter()
        .zip(target_hues)
        .map(|(color, target)| hue_distance(color.to_oklch().h, *target) / 180.0)
        .sum::<f32>()
        / count;
    let mut close_pairs = 0.0_f32;
    let mut pair_count = 0.0_f32;
    for (index, color) in accents.iter().enumerate() {
        for other in accents.iter().skip(index + 1) {
            let distance = hue_distance(color.to_oklch().h, other.to_oklch().h);
            close_pairs += ((20.0 - distance).max(0.0)) / 20.0;
            pair_count += 1.0;
        }
    }
    let hue_uniqueness = 1.0 - close_pairs / pair_count.max(1.0);
    let tonal_coherence = (1.0 - lightness_chroma_deviation).clamp(0.0, 1.0);
    (tonal_coherence * 0.45 + (1.0 - hue_alignment) * 0.35 + hue_uniqueness * 0.20).clamp(0.0, 1.0)
}

pub(super) fn extraction_slug(image_name: &str, style: Style, algorithm: Algorithm) -> String {
    let suffix = format!("-{}-{}", style.as_str(), algorithm.as_str());
    let max_image_len = 64_usize.saturating_sub("loom-".len() + suffix.len());
    let shortened = image_name.chars().take(max_image_len).collect::<String>();
    let shortened = shortened.trim_end_matches('-');
    let slug = format!("loom-{shortened}{suffix}");
    if slug.len() <= 64 && slugify(&slug) == slug {
        slug
    } else {
        format!("loom-image{suffix}")
    }
}

pub(super) fn mix_rgb(left: Rgb, right: Rgb) -> Rgb {
    let left = left.to_oklab();
    let right = right.to_oklab();
    crate::color::Oklab {
        l: (left.l + right.l) / 2.0,
        a: (left.a + right.a) / 2.0,
        b: (left.b + right.b) / 2.0,
    }
    .to_rgb()
}
