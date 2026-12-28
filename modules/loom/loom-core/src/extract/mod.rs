//! Extracción determinista de paletas en OKLab/OKLCH.

mod adjust;
mod image;
mod oklab;
mod palette;
mod quantize;
mod roles;

#[cfg(test)]
mod benchmark;

pub use adjust::{adjust_scheme, AdjustOptions};
pub use image::{decode_image, MAX_IMAGE_SIDE};
pub use palette::{into_base24, Candidate, CandidateScore, Practical, Style};
pub use quantize::Algorithm;

use crate::error::{LoomError, Result};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
    Auto,
}

impl Mode {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            "auto" => Some(Self::Auto),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExtractOptions {
    pub algorithm: Algorithm,
    pub mode: Mode,
    pub style: Style,
    pub practical: Practical,
    pub candidates: usize,
    pub seed: u64,
}

impl Default for ExtractOptions {
    fn default() -> Self {
        Self {
            algorithm: Algorithm::MedianCut,
            mode: Mode::Dark,
            style: Style::Faithful,
            practical: Practical::Faithful,
            candidates: 4,
            seed: 0xC0FFEE,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExtractionResult {
    pub candidates: Vec<Candidate>,
    pub algorithm: Algorithm,
    pub seed: u64,
}

/// Datos reutilizables al probar estilos sobre la misma imagen.
pub struct PreparedExtraction {
    path: PathBuf,
    source_stamp: Option<(u64, std::time::SystemTime)>,
    algorithm: Algorithm,
    seed: u64,
    analysis: palette::Analysis,
}

impl PreparedExtraction {
    pub fn prepare(path: &Path, options: &ExtractOptions) -> Result<Self> {
        let source_stamp = image_stamp(path);
        let pixels = image::decode_and_downscale(path)?;
        if pixels.is_empty() {
            return Err(LoomError::InvalidScheme(
                "la imagen no contiene píxeles".into(),
            ));
        }
        let quantized = quantize::quantize(&pixels, options.algorithm, options.seed);
        if quantized.is_empty() {
            return Err(LoomError::InvalidPalette(
                "no se pudieron cuantizar los píxeles de la imagen".into(),
            ));
        }
        Ok(Self {
            path: path.to_path_buf(),
            source_stamp,
            algorithm: options.algorithm,
            seed: options.seed,
            analysis: palette::Analysis::new(pixels, &quantized),
        })
    }

    pub fn matches(&self, path: &Path, options: &ExtractOptions) -> bool {
        self.path == path
            && self.algorithm == options.algorithm
            && self.seed == options.seed
            && self.source_stamp.is_some()
            && self.source_stamp == image_stamp(path)
    }

    pub fn first_candidate(&self, options: &ExtractOptions) -> Result<Candidate> {
        self.analysis.candidate(&self.path, options, 0)
    }
}

fn image_stamp(path: &Path) -> Option<(u64, std::time::SystemTime)> {
    let info = std::fs::metadata(path).ok()?;
    Some((info.len(), info.modified().ok()?))
}

/// Genera las candidatas solicitadas por la CLI.
pub fn extract_from_path(path: &Path, options: ExtractOptions) -> Result<ExtractionResult> {
    if !(3..=4).contains(&options.candidates) {
        return Err(LoomError::Usage(
            "el número de candidatas debe estar entre 3 y 4".to_string(),
        ));
    }
    let prepared = PreparedExtraction::prepare(path, &options)?;
    let candidates = (0..options.candidates)
        .map(|index| prepared.analysis.candidate(path, &options, index))
        .collect::<Result<_>>()?;

    Ok(ExtractionResult {
        candidates,
        algorithm: options.algorithm,
        seed: options.seed,
    })
}

/// Guarda una candidata sin sobrescribir un tema existente.
pub fn save_candidate(candidate: &Candidate, store: &crate::store::Store) -> Result<PathBuf> {
    store.create_theme(&candidate.scheme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::contrast_ratio;
    use crate::scheme::Variant;
    use ::image::{Rgb as ImageRgb, RgbImage};
    use std::fs::File;
    use std::io::{BufWriter, Write};
    use std::time::Instant;

    #[test]
    fn default_extraction_uses_wallpaper_colors_and_median_cut() {
        let options = ExtractOptions::default();
        assert_eq!(options.algorithm, Algorithm::MedianCut);
        assert_eq!(options.style, Style::Faithful);
        assert_eq!(options.practical, Practical::Faithful);
        assert_eq!(options.mode, Mode::Dark);
    }

    fn image_fixture(
        directory: &tempfile::TempDir,
        name: &str,
        pixel: impl Fn(u32, u32) -> [u8; 3],
    ) -> PathBuf {
        let image = RgbImage::from_fn(64, 48, |x, y| {
            let [red, green, blue] = pixel(x, y);
            ImageRgb([red, green, blue])
        });
        let path = directory.path().join(format!("{name}.bmp"));
        image.save(&path).expect("guardar imagen sintética");
        path
    }

    fn assert_palette_constraints(candidate: &Candidate) {
        let scheme = &candidate.scheme;
        assert_eq!(scheme.system, crate::scheme::System::Base24);
        assert_eq!(scheme.colors.len(), 24);
        assert!((0.0..=1.0).contains(&candidate.score.hue_coherence));
        let background = scheme.get("base00").expect("base00");
        if scheme.variant == Variant::Dark {
            assert!(
                background.to_oklab().l >= 0.24,
                "base00 oscuro demasiado negro: {:?}",
                background
            );
        }
        let text = scheme.get("base05").expect("base05");
        assert!(contrast_ratio(text, background) >= 7.0);
        for slot in [
            "base08", "base09", "base0a", "base0b", "base0c", "base0d", "base0e", "base0f",
            "base12", "base13", "base14", "base15", "base16", "base17",
        ] {
            let accent = scheme.get(slot).expect("acento presente");
            assert!(
                contrast_ratio(accent, background) >= 4.5,
                "{slot} no alcanza 4.5:1"
            );
        }

        let lightness: Vec<f32> = (0..8)
            .map(|index| {
                scheme
                    .get(&format!("base{index:02}"))
                    .expect("slot de escalera")
                    .to_oklab()
                    .l
            })
            .collect();
        let ordered = match scheme.variant {
            Variant::Dark => lightness.windows(2).all(|pair| pair[0] < pair[1]),
            Variant::Light => lightness.windows(2).all(|pair| pair[0] > pair[1]),
        };
        assert!(ordered, "escalón base00–base07 no ordenado: {lightness:?}");
    }

    #[test]
    fn faithful_default_preserves_the_hue_of_a_saturated_source() {
        let directory = tempfile::tempdir().unwrap();
        let path = image_fixture(&directory, "blue", |_, _| [0, 0, 255]);
        let result = extract_from_path(&path, ExtractOptions::default()).unwrap();
        let source_hue = crate::color::Rgb::new(0, 0, 255).to_oklch().h;
        let accent = result.candidates[0]
            .scheme
            .get("base09")
            .unwrap()
            .to_oklch();
        assert!(accent.c > 0.08, "acento apagado: {accent:?}");
        assert!(oklab::hue_distance(accent.h, source_hue) <= 14.0);
    }

    #[test]
    fn faithful_uses_the_image_hue_for_the_published_accent() {
        let directory = tempfile::tempdir().unwrap();
        let path = image_fixture(&directory, "warm", |x, _| {
            if x < 16 {
                [31, 20, 17]
            } else {
                [213, 104, 43]
            }
        });
        let options = ExtractOptions {
            mode: Mode::Auto,
            style: Style::Faithful,
            ..ExtractOptions::default()
        };
        let candidate = PreparedExtraction::prepare(&path, &options)
            .unwrap()
            .first_candidate(&options)
            .unwrap();
        let orange = crate::color::Rgb::new(213, 104, 43).to_oklch();
        let accent = candidate.scheme.get("base0d").unwrap().to_oklch();
        assert!(
            oklab::hue_distance(accent.h, orange.h) < 5.0,
            "matiz extraído: {accent:?}; matiz de origen: {orange:?}"
        );
        assert!(accent.c > 0.08);
        assert_palette_constraints(&candidate);
    }

    #[test]
    fn image_styles_follow_the_main_color_over_cool_shadows() {
        let directory = tempfile::tempdir().unwrap();
        let warm = crate::color::Rgb::new(200, 115, 75).to_oklch();
        let path = image_fixture(&directory, "warm-with-blue-shadows", |x, _| match x {
            0..=17 => [18, 31, 62],
            18..=21 => [0, 0, 255],
            22..=42 => [182, 101, 65],
            _ => [200, 115, 75],
        });
        for style in [Style::Faithful, Style::Soft] {
            let options = ExtractOptions {
                mode: Mode::Dark,
                style,
                ..ExtractOptions::default()
            };
            let candidate = PreparedExtraction::prepare(&path, &options)
                .unwrap()
                .first_candidate(&options)
                .unwrap();
            for slot in ["base00", "base0d"] {
                let tone = candidate.scheme.get(slot).unwrap().to_oklch();
                assert!(tone.c > 0.04, "{style:?} {slot}: {tone:?}");
                assert!(
                    oklab::hue_distance(tone.h, warm.h) < 12.0,
                    "{style:?} {slot}: {tone:?}"
                );
            }
            assert_palette_constraints(&candidate);
        }
    }

    #[test]
    fn dark_default_keeps_light_text_on_a_bright_wallpaper() {
        let directory = tempfile::tempdir().unwrap();
        let path = image_fixture(&directory, "sunny", |x, y| {
            [
                230 + (x % 20) as u8,
                210 + (y % 20) as u8,
                150 + ((x + y) % 30) as u8,
            ]
        });
        let result = extract_from_path(&path, ExtractOptions::default()).unwrap();
        let scheme = &result.candidates[0].scheme;
        let background = scheme.get("base00").unwrap();
        let text = scheme.get("base05").unwrap();
        assert_eq!(scheme.variant, Variant::Dark);
        assert!((0.24..0.36).contains(&background.to_oklch().l));
        assert!(text.to_oklch().l >= 0.80);
        assert!(contrast_ratio(text, background) >= 7.0);
    }

    #[test]
    fn mostly_gray_wallpaper_keeps_its_background_neutral() {
        let directory = tempfile::tempdir().unwrap();
        let path = image_fixture(&directory, "gray-with-orange-detail", |x, y| {
            if x < 8 {
                [225, 114, 38]
            } else {
                let gray = (x + y) as u8;
                [gray, gray, gray]
            }
        });
        for algorithm in [
            Algorithm::KMeans,
            Algorithm::MedianCut,
            Algorithm::HueHistogram,
        ] {
            let options = ExtractOptions {
                mode: Mode::Dark,
                style: Style::Faithful,
                algorithm,
                ..ExtractOptions::default()
            };
            let candidate = PreparedExtraction::prepare(&path, &options)
                .unwrap()
                .first_candidate(&options)
                .unwrap();
            let background = candidate.scheme.get("base00").unwrap().to_oklch();
            let accent = candidate.scheme.get("base0d").unwrap().to_oklch();
            assert!(background.c < 0.03, "{algorithm:?}: {background:?}");
            assert!(accent.c > 0.07, "{algorithm:?}: {accent:?}");
            assert_palette_constraints(&candidate);
        }
    }

    #[test]
    fn extracts_accessible_palettes_from_four_synthetic_images() {
        let directory = tempfile::tempdir().expect("directorio temporal");
        let fixtures = [
            image_fixture(&directory, "dark", |x, y| {
                [((x + y) % 56) as u8, (x % 38) as u8, (y % 32) as u8]
            }),
            image_fixture(&directory, "light", |x, y| {
                [
                    190 + ((x + y) % 60) as u8,
                    185 + (x % 65) as u8,
                    180 + (y % 70) as u8,
                ]
            }),
            image_fixture(&directory, "monochrome", |x, y| {
                let gray = 35 + ((x * 3 + y * 2) % 185) as u8;
                [gray, gray, gray]
            }),
            image_fixture(&directory, "colorful", |x, y| match (x / 8) % 6 {
                0 => [210, 28 + (y % 30) as u8, 24],
                1 => [230, 130 + (y % 35) as u8, 12],
                2 => [220, 220, 18 + (y % 30) as u8],
                3 => [18, 180 + (y % 60) as u8, 42],
                4 => [20, 90 + (y % 60) as u8, 220],
                _ => [190, 24, 180 + (y % 60) as u8],
            }),
        ];

        for path in fixtures {
            let result =
                extract_from_path(&path, ExtractOptions::default()).expect("extraer candidata");
            assert_eq!(result.candidates.len(), 4);
            for candidate in &result.candidates {
                assert_palette_constraints(candidate);
            }
        }
    }

    #[test]
    fn extraction_is_byte_deterministic_for_same_image_and_options() {
        let directory = tempfile::tempdir().expect("directorio temporal");
        let path = image_fixture(&directory, "determinista", |x, y| {
            [(x * 3) as u8, (y * 5) as u8, ((x + y) * 2) as u8]
        });
        let options = ExtractOptions {
            algorithm: Algorithm::KMeans,
            seed: 912_345,
            ..ExtractOptions::default()
        };
        let first = extract_from_path(&path, options.clone()).expect("primera extracción");
        let second = extract_from_path(&path, options.clone()).expect("segunda extracción");
        let first_yaml: Vec<String> = first
            .candidates
            .iter()
            .map(|candidate| candidate.scheme.to_tinty_yaml())
            .collect();
        let second_yaml: Vec<String> = second
            .candidates
            .iter()
            .map(|candidate| candidate.scheme.to_tinty_yaml())
            .collect();
        assert_eq!(first_yaml, second_yaml);
        assert_eq!(first.seed, second.seed);
        let prepared = PreparedExtraction::prepare(&path, &options).unwrap();
        assert_eq!(
            prepared
                .first_candidate(&options)
                .unwrap()
                .scheme
                .to_tinty_yaml(),
            first_yaml[0]
        );
        let with_style = ExtractOptions {
            style: Style::Vivid,
            ..options
        };
        assert!(prepared.matches(&path, &with_style));
        assert_ne!(
            prepared.first_candidate(&with_style).unwrap().scheme.colors,
            first.candidates[0].scheme.colors
        );
    }

    #[test]
    fn adjustments_reapply_accessibility_and_reject_out_of_range_values() {
        let directory = tempfile::tempdir().expect("directorio temporal");
        let path = image_fixture(&directory, "ajustable", |x, y| {
            [((x * 3) % 255) as u8, ((y * 5) % 255) as u8, 96]
        });
        let extracted =
            extract_from_path(&path, ExtractOptions::default()).expect("extraer esquema");
        let before = &extracted.candidates[0].scheme;
        let adjusted = adjust_scheme(
            before,
            &AdjustOptions {
                hue: 24.0,
                saturation: 15.0,
                lightness: 8.0,
                contrast: 10.0,
                temperature: -20.0,
                ..Default::default()
            },
        )
        .expect("ajustar esquema");
        adjusted.validate_accessible().expect("accesibilidad");
        assert_ne!(before.colors, adjusted.colors);
        assert_palette_constraints(&Candidate {
            scheme: adjusted,
            score: extracted.candidates[0].score.clone(),
        });

        assert!(adjust_scheme(
            before,
            &AdjustOptions {
                saturation: 101.0,
                ..AdjustOptions::default()
            }
        )
        .is_err());
    }

    #[test]
    fn quantization_algorithms_and_practical_mode_are_supported() {
        let directory = tempfile::tempdir().expect("directorio temporal");
        let path = image_fixture(&directory, "algoritmos", |x, y| {
            [((x * 7) % 255) as u8, ((y * 5) % 255) as u8, 120]
        });
        for algorithm in [
            Algorithm::KMeans,
            Algorithm::MedianCut,
            Algorithm::HueHistogram,
        ] {
            let result = extract_from_path(
                &path,
                ExtractOptions {
                    algorithm,
                    practical: Practical::HighContrast,
                    ..ExtractOptions::default()
                },
            )
            .expect("extraer con algoritmo");
            for candidate in result.candidates {
                assert!(
                    candidate.score.text_contrast >= 10.0,
                    "el modo de alto contraste requiere texto 10:1"
                );
                assert!(
                    candidate.score.min_accent_contrast >= 6.0,
                    "el modo de alto contraste requiere acentos 6:1"
                );
            }
        }
    }

    #[test]
    fn downscales_an_8000_by_6000_image_and_measures_cost() {
        let directory = tempfile::tempdir().expect("directorio temporal");
        let path = directory.path().join("grande.bmp");
        write_large_bmp(&path, 8_000, 6_000);

        let started = Instant::now();
        let result =
            extract_from_path(&path, ExtractOptions::default()).expect("extraer imagen grande");
        let elapsed = started.elapsed();
        assert_eq!(result.candidates.len(), 4);
        let pixels = image::decode_and_downscale(&path).expect("leer y reducir");
        assert!(pixels.len() <= (MAX_IMAGE_SIDE * MAX_IMAGE_SIDE) as usize);
        assert!(
            pixels.len() <= 50_000,
            "el muestreo excedió el tope de Aether: {}",
            pixels.len()
        );
        assert!(elapsed.as_secs() < 30, "extracción tardó {elapsed:?}");
        match peak_resident_kib() {
            Some(peak_kib) => {
                eprintln!(
                    "8000x6000 -> {} píxeles en {:.3}s; pico RSS del proceso: {} KiB",
                    pixels.len(),
                    elapsed.as_secs_f64(),
                    peak_kib
                );
                assert!(peak_kib < 512 * 1024, "pico RSS excesivo: {peak_kib} KiB");
            }
            None => eprintln!(
                "8000x6000 -> {} píxeles en {:.3}s; RSS no disponible en esta plataforma",
                pixels.len(),
                elapsed.as_secs_f64()
            ),
        }
    }

    fn write_large_bmp(path: &std::path::Path, width: u32, height: u32) {
        let row_bytes = width * 3;
        let padding = (4 - row_bytes % 4) % 4;
        let data_size = (row_bytes + padding) * height;
        let mut writer = BufWriter::new(File::create(path).expect("crear BMP"));
        writer.write_all(b"BM").expect("cabecera BMP");
        writer
            .write_all(&(54 + data_size).to_le_bytes())
            .expect("tamaño BMP");
        writer.write_all(&[0; 4]).expect("reservado BMP");
        writer.write_all(&54_u32.to_le_bytes()).expect("offset BMP");
        writer.write_all(&40_u32.to_le_bytes()).expect("DIB BMP");
        writer
            .write_all(&(width as i32).to_le_bytes())
            .expect("ancho BMP");
        writer
            .write_all(&(height as i32).to_le_bytes())
            .expect("alto BMP");
        writer.write_all(&1_u16.to_le_bytes()).expect("planos BMP");
        writer.write_all(&24_u16.to_le_bytes()).expect("bits BMP");
        writer
            .write_all(&0_u32.to_le_bytes())
            .expect("compresión BMP");
        writer
            .write_all(&data_size.to_le_bytes())
            .expect("datos BMP");
        writer.write_all(&[0; 16]).expect("metadatos BMP");
        let padding_bytes = [0; 3];
        let mut row = Vec::with_capacity(row_bytes as usize + padding as usize);
        for y in 0..height {
            row.clear();
            for x in 0..width {
                row.extend_from_slice(&[(x % 256) as u8, (y % 256) as u8, 90]);
            }
            row.extend_from_slice(&padding_bytes[..padding as usize]);
            writer.write_all(&row).expect("fila BMP");
        }
        writer.flush().expect("vaciar BMP");
    }

    #[cfg(target_os = "linux")]
    fn peak_resident_kib() -> Option<u64> {
        std::fs::read_to_string("/proc/self/status")
            .ok()?
            .lines()
            .find_map(|line| {
                line.strip_prefix("VmHWM:")
                    .and_then(|value| value.split_whitespace().next())
                    .and_then(|value| value.parse().ok())
            })
    }

    #[cfg(not(target_os = "linux"))]
    fn peak_resident_kib() -> Option<u64> {
        None
    }
}
