use super::oklab::{from_lch, hue_distance};
use super::roles::{
    add_luminance_ladder, best_source_color, coherence_score, ensure_contrast, extraction_slug,
    mix_rgb, weight_colors, WeightedColor,
};
use super::{ExtractOptions, Mode};
use crate::color::{contrast_ratio, relative_luminance, Rgb};
use crate::error::Result;
use crate::scheme::{slugify, Scheme, System, Variant};
use std::collections::BTreeMap;
use std::path::Path;

const ACCENT_SLOTS: [&str; 8] = [
    "base08", "base09", "base0a", "base0b", "base0c", "base0d", "base0e", "base0f",
];
const TARGET_HUES: [f32; 8] = [25.0, 48.0, 88.0, 145.0, 190.0, 250.0, 320.0, 12.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Soft,
    Faithful,
    Balanced,
    Vivid,
    Pastel,
    Muted,
    Bright,
    Colorful,
    Material,
    Monochromatic,
    Analogous,
    Complementary,
    Triadic,
    SplitComplementary,
    Tetradic,
    Fire,
    Ocean,
    Forest,
    Earth,
    Neon,
    Sunset,
    Vaporwave,
    Midnight,
    Aurora,
}

impl Style {
    pub const ALL: [Self; 24] = [
        Self::Soft,
        Self::Faithful,
        Self::Balanced,
        Self::Vivid,
        Self::Pastel,
        Self::Muted,
        Self::Bright,
        Self::Colorful,
        Self::Material,
        Self::Monochromatic,
        Self::Analogous,
        Self::Complementary,
        Self::Triadic,
        Self::SplitComplementary,
        Self::Tetradic,
        Self::Fire,
        Self::Ocean,
        Self::Forest,
        Self::Earth,
        Self::Neon,
        Self::Sunset,
        Self::Vaporwave,
        Self::Midnight,
        Self::Aurora,
    ];
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.as_str() == value)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Soft => "soft",
            Self::Faithful => "faithful",
            Self::Balanced => "balanced",
            Self::Vivid => "vivid",
            Self::Pastel => "pastel",
            Self::Muted => "muted",
            Self::Bright => "bright",
            Self::Colorful => "colorful",
            Self::Material => "material",
            Self::Monochromatic => "monochromatic",
            Self::Analogous => "analogous",
            Self::Complementary => "complementary",
            Self::Triadic => "triadic",
            Self::SplitComplementary => "split-complementary",
            Self::Tetradic => "tetradic",
            Self::Fire => "fire",
            Self::Ocean => "ocean",
            Self::Forest => "forest",
            Self::Earth => "earth",
            Self::Neon => "neon",
            Self::Sunset => "sunset",
            Self::Vaporwave => "vaporwave",
            Self::Midnight => "midnight",
            Self::Aurora => "aurora",
        }
    }

    fn chroma_factor(self) -> f32 {
        match self {
            // Soft conserva el matiz de la imagen, pero sus acentos son vivos (mismo empuje que Vivid).
            Self::Soft => 1.25,
            Self::Faithful => 1.0,
            Self::Balanced => 1.08,
            Self::Vivid => 1.25,
            Self::Pastel => 0.72,
            Self::Muted | Self::Earth | Self::Midnight => 0.55,
            Self::Colorful | Self::Neon => 1.55,
            Self::Material => 0.86,
            _ => 1.0,
        }
    }

    fn hues(self, anchor: f32) -> [f32; 8] {
        let (center, offsets): (f32, &[f32]) = match self {
            Self::Monochromatic => (anchor, &[0.0]),
            Self::Analogous => (anchor, &[-30.0, 0.0, 30.0]),
            Self::Complementary => (anchor, &[0.0, 180.0]),
            Self::Triadic => (anchor, &[0.0, 120.0, 240.0]),
            Self::SplitComplementary => (anchor, &[0.0, 150.0, 210.0]),
            Self::Tetradic => (anchor, &[0.0, 90.0, 180.0, 270.0]),
            Self::Fire => (32.0, &[-14.0, 0.0, 16.0, 40.0]),
            Self::Ocean => (210.0, &[-38.0, -18.0, 0.0, 32.0]),
            Self::Forest => (145.0, &[-50.0, -15.0, 0.0, 22.0]),
            Self::Earth => (70.0, &[-32.0, -12.0, 0.0, 38.0]),
            Self::Neon => (310.0, &[15.0, -45.0, -115.0, 180.0]),
            Self::Sunset => (28.0, &[-65.0, -30.0, 0.0, 40.0]),
            Self::Vaporwave => (300.0, &[-105.0, -36.0, 0.0, 40.0]),
            Self::Midnight => (258.0, &[-40.0, -18.0, 0.0, 36.0]),
            Self::Aurora => (165.0, &[-25.0, 0.0, 40.0, 140.0]),
            _ => return TARGET_HUES,
        };
        std::array::from_fn(|i| (center + offsets[i % offsets.len()]).rem_euclid(360.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Practical {
    Faithful,
    HighContrast,
}

impl Practical {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "faithful" => Some(Self::Faithful),
            "high-contrast" => Some(Self::HighContrast),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Faithful => "faithful",
            Self::HighContrast => "high-contrast",
        }
    }

    fn text_contrast(self) -> f32 {
        match self {
            Self::Faithful => 7.0,
            Self::HighContrast => 10.0,
        }
    }

    fn accent_contrast(self) -> f32 {
        match self {
            Self::Faithful => 4.5,
            Self::HighContrast => 6.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CandidateScore {
    pub text_contrast: f32,
    pub min_accent_contrast: f32,
    pub hue_coherence: f32,
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub scheme: Scheme,
    pub score: CandidateScore,
}

pub(super) struct Analysis {
    sorted: Vec<Rgb>,
    weighted: Vec<WeightedColor>,
    auto_mode: Mode,
}

impl Analysis {
    pub(super) fn new(mut pixels: Vec<Rgb>, quantized: &[Rgb]) -> Self {
        let auto_mode = resolve_mode(&pixels);
        let weighted = weight_colors(&pixels, quantized);
        // La luminosidad OKLab de RGB es finita y no negativa.
        pixels.sort_by_cached_key(|pixel| pixel.to_oklab().l.to_bits());
        Self {
            sorted: pixels,
            weighted,
            auto_mode,
        }
    }

    pub(super) fn candidate(
        &self,
        path: &Path,
        options: &ExtractOptions,
        index: usize,
    ) -> Result<Candidate> {
        let mode = if options.mode == Mode::Auto {
            self.auto_mode
        } else {
            options.mode
        };
        let variant = if mode == Mode::Light {
            Variant::Light
        } else {
            Variant::Dark
        };
        let chromatic: Vec<_> = self
            .weighted
            .iter()
            .map(|sample| (sample, sample.color.to_oklch()))
            .filter(|(sample, tone)| sample.fraction > 0.0 && tone.c >= 0.025)
            .collect();
        let chromatic_area: f32 = chromatic.iter().map(|(sample, _)| sample.fraction).sum();
        // Count nearby shades together so a bright speck cannot outweigh a
        // broad color family split across several quantization centers.
        let anchor = chromatic
            .iter()
            .map(|(sample, tone)| {
                let area: f32 = chromatic
                    .iter()
                    .map(|(other, shade)| {
                        let similarity = (1.0 - hue_distance(tone.h, shade.h) / 30.0).max(0.0);
                        other.fraction * similarity
                    })
                    .sum();
                (sample.color, area, area * (0.8 + tone.c.min(0.2)))
            })
            .filter(|(_, area, _)| *area >= 0.04)
            .max_by(|(_, _, left), (_, _, right)| left.total_cmp(right))
            .map(|(color, _, _)| color);
        let reference = match options.style {
            Style::Faithful | Style::Soft => {
                anchor.map(|color| (color, (chromatic_area / 0.55).min(1.0)))
            }
            _ => None,
        };
        let background = select_background(&self.sorted, mode, index, options, reference);
        build_candidate(
            background,
            &self.weighted,
            path,
            options,
            variant,
            index,
            anchor,
        )
    }
}

fn resolve_mode(pixels: &[Rgb]) -> Mode {
    if pixels.is_empty() {
        return Mode::Dark;
    }
    let average = pixels.iter().map(|pixel| pixel.to_oklab().l).sum::<f32>() / pixels.len() as f32;
    if average < 0.5 {
        Mode::Dark
    } else {
        Mode::Light
    }
}

fn select_background(
    sorted: &[Rgb],
    mode: Mode,
    index: usize,
    options: &ExtractOptions,
    reference: Option<(Rgb, f32)>,
) -> Rgb {
    let fraction = (index as f32 + 1.0) / (options.candidates as f32 + 1.0);
    let percentile = match mode {
        Mode::Dark if reference.is_some() => 0.18 + fraction * 0.20,
        Mode::Light if reference.is_some() => 0.62 + fraction * 0.25,
        Mode::Dark => 0.08 + fraction * 0.16,
        Mode::Light => 0.85 + fraction * 0.14,
        Mode::Auto => 0.5,
    };
    let position = (percentile * (sorted.len().saturating_sub(1)) as f32).round() as usize;
    let original = sorted.get(position).copied().unwrap_or(Rgb::new(0, 0, 0));
    let mut lch = original.to_oklch();
    lch.l = match mode {
        Mode::Dark if reference.is_some() => lch.l.clamp(0.26, 0.34),
        Mode::Dark => lch.l.clamp(0.24, 0.32),
        Mode::Light => lch.l.max(0.88),
        Mode::Auto => lch.l,
    };
    // Un fondo muy saturado compite con los acentos; se deja apenas un tinte.
    lch.c = lch.c.min(0.09);
    if let Some((reference, coverage)) = reference {
        let source = reference.to_oklch();
        lch.h = source.h;
        lch.c = (source.c * 0.40).min(0.05) * coverage.max(0.4);
    }
    lch.to_rgb_preserving_hue()
}

fn build_candidate(
    background: Rgb,
    quantized: &[WeightedColor],
    path: &Path,
    options: &ExtractOptions,
    variant: Variant,
    index: usize,
    dominant: Option<Rgb>,
) -> Result<Candidate> {
    let background_is_dark = relative_luminance(background) < 0.5;
    let candidate_chroma_factor = 0.82 + index as f32 * 0.12;
    let text = quantized
        .iter()
        .max_by(|left, right| {
            let left_distance = (left.color.to_oklab().l - background.to_oklab().l).abs();
            let right_distance = (right.color.to_oklab().l - background.to_oklab().l).abs();
            left_distance.total_cmp(&right_distance)
        })
        .map(|sample| sample.color)
        .unwrap_or(if background_is_dark {
            Rgb::new(255, 255, 255)
        } else {
            Rgb::new(0, 0, 0)
        });
    let mut text_lch = text.to_oklch();
    if options.style == Style::Faithful {
        text_lch.c = text_lch.c.min(0.06);
    }
    text_lch.l = if background_is_dark {
        // Texto claro y legible sobre fondos oscuros.
        text_lch.l.clamp(0.80, 0.93)
    } else {
        text_lch.l.clamp(0.07, 0.18)
    };
    let text = ensure_contrast(
        text_lch.to_rgb(),
        background,
        options.practical.text_contrast(),
    );

    let mut accents = Vec::with_capacity(ACCENT_SLOTS.len());
    let mut selected_hues = Vec::with_capacity(TARGET_HUES.len());
    let anchor = dominant.map_or(0.0, |color| color.to_oklch().h);
    let hues = options.style.hues(anchor);
    for (i, target_hue) in hues.into_iter().enumerate() {
        let faithful = options.style == Style::Faithful;
        // Aspire publishes base0D as the main desktop accent.
        let primary = if (faithful || options.style == Style::Soft) && ACCENT_SLOTS[i] == "base0d" {
            dominant
        } else {
            None
        };
        let source = primary.or_else(|| {
            best_source_color(
                quantized,
                target_hue,
                &selected_hues,
                faithful || options.style == Style::Soft,
            )
        });
        let color = match (options.style, source) {
            (Style::Faithful, source) => {
                let mut tone = source.unwrap_or(text).to_oklch();
                // A small lift for muted samples, without rotating or over-saturating the hue.
                tone.c *= 1.0 + 0.12 * (1.0 - tone.c / 0.20).clamp(0.0, 1.0);
                tone.to_rgb_preserving_hue()
            }
            (Style::Soft, source) => {
                let has_source = source.is_some();
                let (lightness, chroma, hue) = source.map_or((0.68, 0.0, anchor), |color| {
                    let tone = color.to_oklch();
                    let delta = if primary.is_some() {
                        0.0
                    } else {
                        (target_hue - tone.h + 180.0).rem_euclid(360.0) - 180.0
                    };
                    (
                        tone.l,
                        tone.c,
                        (tone.h + delta.clamp(-12.0, 12.0)).rem_euclid(360.0),
                    )
                });
                // Acentos vivos: empuje pleno de croma con suelo cuando hay color de la imagen;
                // sin fuente (imagen acromática) se mantiene neutro.
                let boosted = chroma * options.style.chroma_factor() * candidate_chroma_factor;
                let chroma = if has_source { boosted.clamp(0.10, 0.18) } else { boosted.min(0.18) };
                from_lch(lightness, chroma, hue)
            }
            (_, Some(source)) => {
                let source_lch = source.to_oklch();
                let chroma =
                    (source_lch.c * options.style.chroma_factor() * candidate_chroma_factor)
                        .clamp(0.04, 0.32);
                from_lch(source_lch.l, chroma, target_hue)
            }
            (_, None) => {
                let average_chroma = quantized
                    .iter()
                    .map(|sample| sample.color.to_oklch().c)
                    .sum::<f32>()
                    / quantized.len() as f32;
                let chroma =
                    (average_chroma * options.style.chroma_factor() * candidate_chroma_factor)
                        .clamp(0.08, 0.24);
                from_lch(0.68, chroma, target_hue)
            }
        };
        let mut tone = color.to_oklch();
        let lift = match options.style {
            Style::Bright => 0.16,
            Style::Material => 0.06,
            Style::Monochromatic
            | Style::Analogous
            | Style::Complementary
            | Style::Triadic
            | Style::SplitComplementary
            | Style::Tetradic => 0.035 * i as f32,
            _ => 0.0,
        };
        tone.l = (tone.l + if background_is_dark { lift } else { -lift }).clamp(0.0, 1.0);
        accents.push(ensure_contrast(
            if lift == 0.0 { color } else { tone.to_rgb() },
            background,
            options.practical.accent_contrast(),
        ));
        selected_hues.push(if faithful {
            color.to_oklch().h
        } else {
            target_hue
        });
    }

    if options.style != Style::Faithful {
        accents[7] = ensure_contrast(
            mix_rgb(accents[0], accents[6]),
            background,
            options.practical.accent_contrast(),
        );
    }

    let mut colors = BTreeMap::new();
    add_luminance_ladder(&mut colors, background, text, variant);
    for (slot, color) in ACCENT_SLOTS.iter().zip(accents.iter().copied()) {
        colors.insert((*slot).to_string(), color);
    }

    let image_name = path
        .file_stem()
        .and_then(|name| name.to_str())
        .map(slugify)
        .unwrap_or_else(|| "imagen".to_string());
    let slug = extraction_slug(&image_name, options.style, options.algorithm);
    let scheme = Scheme {
        name: format!(
            "{} — {} {} {}",
            image_name,
            options.style.as_str(),
            options.algorithm.as_str(),
            index + 1
        ),
        slug,
        author: "Loom".to_string(),
        description: format!(
            "Paleta extraída con {} ({}) y semilla {}",
            options.algorithm.as_str(),
            options.style.as_str(),
            options.seed
        ),
        system: System::Base16,
        variant,
        colors,
    };
    let scheme = into_base24(scheme, options.practical)?;
    scheme.validate_accessible()?;

    let text_contrast = contrast_ratio(text, background);
    let min_accent_contrast = accents
        .iter()
        .map(|accent| contrast_ratio(*accent, background))
        .fold(f32::INFINITY, f32::min);
    let hue_coherence = coherence_score(&accents, &hues);
    Ok(Candidate {
        scheme,
        score: CandidateScore {
            text_contrast,
            min_accent_contrast,
            hue_coherence,
        },
    })
}

/// Completa una copia Base16 con los fondos y acentos intensos de Base24.
/// Un esquema Base24 conserva sus ocho roles originales.
pub fn into_base24(mut scheme: Scheme, practical: Practical) -> Result<Scheme> {
    scheme.validate()?;
    if scheme.system == System::Base24 {
        return Ok(scheme);
    }
    let background = scheme.colors["base00"];
    let bg = background.to_oklch();
    for (slot, factor) in [("base10", 0.75), ("base11", 0.50)] {
        scheme
            .colors
            .insert(slot.into(), from_lch(bg.l * factor, bg.c * factor, bg.h));
    }
    let target = if relative_luminance(background) < 0.5 {
        1.0
    } else {
        0.0
    };
    for (slot, source) in [
        ("base12", "base08"),
        ("base13", "base0a"),
        ("base14", "base0b"),
        ("base15", "base0c"),
        ("base16", "base0d"),
        ("base17", "base0e"),
    ] {
        let accent = scheme.colors[source].to_oklch();
        let bright = from_lch(accent.l + (target - accent.l) * 0.28, accent.c, accent.h);
        scheme.colors.insert(
            slot.into(),
            ensure_contrast(bright, background, practical.accent_contrast()),
        );
    }
    scheme.system = System::Base24;
    Ok(scheme)
}
