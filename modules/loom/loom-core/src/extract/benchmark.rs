use super::*;
use crate::color::Rgb;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

#[test]
#[ignore = "medición manual de etapas en release"]
fn profile_release_stage() {
    let stage = std::env::var("LOOM_PROFILE_STAGE").expect("LOOM_PROFILE_STAGE");
    let pixels_path =
        PathBuf::from(std::env::var_os("LOOM_PROFILE_PIXELS").expect("LOOM_PROFILE_PIXELS"));
    match stage.as_str() {
        "decode" => {
            let image_path =
                PathBuf::from(std::env::var_os("LOOM_PROFILE_IMAGE").expect("LOOM_PROFILE_IMAGE"));
            let started = Instant::now();
            let pixels = image::decode_and_downscale(&image_path).expect("decodificar y reducir");
            let elapsed = started.elapsed();
            let mut raw = Vec::with_capacity(pixels.len() * 3);
            for pixel in &pixels {
                raw.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
            }
            fs::write(&pixels_path, raw).expect("guardar píxeles reducidos");
            eprintln!(
                "etapa=decode+downscale lado_max={} píxeles={} tiempo={:.3}s",
                MAX_IMAGE_SIDE,
                pixels.len(),
                elapsed.as_secs_f64()
            );
        }
        "roles" => {
            let raw = fs::read(&pixels_path).expect("leer píxeles reducidos");
            let pixels: Vec<Rgb> = raw
                .chunks_exact(3)
                .map(|pixel| Rgb::new(pixel[0], pixel[1], pixel[2]))
                .collect();
            let options = ExtractOptions::default();
            let started = Instant::now();
            let quantized = quantize::quantize(&pixels, options.algorithm, options.seed);
            let image_path = PathBuf::from("wallhaven-yqw7vl_3840x2160.png");
            let pixel_count = pixels.len();
            let analysis = palette::Analysis::new(pixels, &quantized);
            let candidates = (0..options.candidates)
                .map(|index| {
                    analysis
                        .candidate(&image_path, &options, index)
                        .expect("cuantizar y asignar roles")
                })
                .collect::<Vec<_>>();
            eprintln!(
                "etapa=quantize+roles algoritmo={} píxeles={} clusters={} candidatas={} tiempo={:.3}s",
                options.algorithm.as_str(),
                pixel_count,
                quantized.len(),
                candidates.len(),
                started.elapsed().as_secs_f64()
            );
        }
        other => panic!("etapa de perfil desconocida: {other}"),
    }
}
