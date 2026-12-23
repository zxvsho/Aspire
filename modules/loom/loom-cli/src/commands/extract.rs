//! `loom extract` y `loom adjust`: presenta candidatas del núcleo.

use crate::cli::{AdjustArgs, ExtractArgs};
use crate::output::Out;
use loom_core::error::{LoomError, Result};
use loom_core::extract::{self, AdjustOptions, ExtractOptions, Practical};
use loom_core::lookup;
use loom_core::scheme::slugify;
use loom_core::store::Store;
use loom_core::tinty::Tinty;
use serde_json::{json, Map, Value};
use std::io::{IsTerminal, Write};

pub(crate) fn extract_command(out: &Out, store: &Store, args: ExtractArgs) -> Result<()> {
    if args.pick.is_none() && !std::io::stdin().is_terminal() {
        return Err(LoomError::Usage(
            "en scripts `loom extract` requiere `--pick N`".to_string(),
        ));
    }
    if let Some(index) = args.pick {
        if index == 0 || index > args.candidates {
            return Err(LoomError::Usage(format!(
                "`--pick` debe estar entre 1 y {}",
                args.candidates
            )));
        }
    }
    if !(3..=4).contains(&args.candidates) {
        return Err(LoomError::Usage(
            "`--candidates` debe ser 3 o 4".to_string(),
        ));
    }

    let options = ExtractOptions {
        algorithm: args.algo.into(),
        mode: args.mode.into(),
        style: extract::Style::parse(&args.style)
            .ok_or_else(|| LoomError::Usage(format!("estilo desconocido: {}", args.style)))?,
        practical: if args.high_contrast {
            Practical::HighContrast
        } else {
            Practical::Faithful
        },
        candidates: args.candidates,
        seed: args.seed,
    };
    let mut result = extract::extract_from_path(&args.image, options)?;
    let selected = match args.pick {
        Some(index) => index,
        None => prompt_pick(&result.candidates)?,
    };
    if !(1..=result.candidates.len()).contains(&selected) {
        return Err(LoomError::Usage(
            "índice de candidata fuera de rango".into(),
        ));
    }

    let saved = if let Some(name) = args.save {
        let name = name.trim();
        if name.is_empty() {
            return Err(LoomError::Usage(
                "`--save` requiere un nombre no vacío".to_string(),
            ));
        }
        result.candidates[selected - 1].scheme.name = name.to_string();
        Some(extract::save_candidate(
            &result.candidates[selected - 1],
            store,
        )?)
    } else {
        None
    };

    if out.json {
        let candidates = result
            .candidates
            .iter()
            .enumerate()
            .map(|(index, candidate)| {
                json!({
                    "index": index + 1,
                    "name": candidate.scheme.name,
                    "slug": candidate.scheme.slug,
                    "variant": candidate.scheme.variant.as_str(),
                    "system": candidate.scheme.system.as_str(),
                    "colors": color_map(&candidate.scheme),
                    "score": {
                        "text_contrast": round(candidate.score.text_contrast),
                        "min_accent_contrast": round(candidate.score.min_accent_contrast),
                        "hue_coherence": round(candidate.score.hue_coherence),
                    }
                })
            })
            .collect::<Vec<_>>();
        return out.json(&json!({
            "algorithm": result.algorithm.as_str(),
            "seed": result.seed,
            "selected": selected,
            "saved": saved,
            "candidates": candidates,
        }));
    }

    for (index, candidate) in result.candidates.iter().enumerate() {
        out.data(format!(
            "{}. {}  texto {:.2}:1  acento {:.2}:1  coherencia {:.2}",
            index + 1,
            candidate.scheme.name,
            candidate.score.text_contrast,
            candidate.score.min_accent_contrast,
            candidate.score.hue_coherence
        ));
    }
    out.data(format!("seleccionada: {selected}"));
    if let Some(path) = saved {
        out.info(format!("guardada en {}", path.display()));
    }
    Ok(())
}

pub(crate) fn adjust_command(
    out: &Out,
    store: &Store,
    tinty: &Tinty,
    args: AdjustArgs,
) -> Result<()> {
    let theme = match args.source {
        Some(source) => lookup::resolve(&source, tinty, store)?,
        None => {
            lookup::current(tinty, store)?
                .ok_or_else(|| LoomError::Usage("no hay tema activo para ajustar".to_string()))?
                .theme
        }
    };
    let mut scheme = theme.load(tinty)?;
    let original_slug = scheme.slug.to_ascii_lowercase();
    let base_slug = original_slug
        .strip_prefix("loom-")
        .unwrap_or(&original_slug);
    let base_slug = slugify(base_slug);
    let suffix = "-ajustado";
    let available = 64_usize.saturating_sub("loom-".len() + suffix.len());
    let base_slug = base_slug.chars().take(available).collect::<String>();
    scheme.slug = format!("loom-{}{}", base_slug.trim_end_matches('-'), suffix);
    scheme.name = format!("{} ajustado", scheme.name);

    let mut scheme = extract::adjust_scheme(
        &scheme,
        &AdjustOptions {
            hue: args.hue.unwrap_or(0.0),
            saturation: args.sat.unwrap_or(0.0),
            lightness: args.light.unwrap_or(0.0),
            contrast: args.contrast.unwrap_or(0.0),
            temperature: args.temp.unwrap_or(0.0),
            vibrance: args.vibrance,
            shadows: args.shadows,
            highlights: args.highlights,
            tint: args.tint,
            black_point: args.black_point,
            white_point: args.white_point,
            gamma: args.gamma,
        },
    )?;
    let saved = if let Some(name) = args.save {
        scheme.slug = loom_core::store::loom_theme_slug(&name)?;
        scheme.name = name;
        scheme = extract::into_base24(scheme, Practical::Faithful)?;
        Some(store.create_theme(&scheme)?)
    } else {
        None
    };
    if out.json {
        return out.json(&json!({
            "name": scheme.name,
            "slug": scheme.slug,
            "variant": scheme.variant.as_str(),
            "system": scheme.system.as_str(),
            "saved": saved,
            "colors": color_map(&scheme),
        }));
    }

    out.data(format!("{} ({})", scheme.name, scheme.slug));
    for (slot, color) in &scheme.colors {
        out.data(format!("{slot} {}", color.css_hex()));
    }
    Ok(())
}

fn prompt_pick(candidates: &[extract::Candidate]) -> Result<usize> {
    if !std::io::stdin().is_terminal() {
        return Err(LoomError::Usage(
            "en scripts `loom extract` requiere `--pick N`".to_string(),
        ));
    }
    for (index, candidate) in candidates.iter().enumerate() {
        eprintln!(
            "{}) {} (texto {:.2}:1, acento {:.2}:1)",
            index + 1,
            candidate.scheme.name,
            candidate.score.text_contrast,
            candidate.score.min_accent_contrast
        );
    }
    eprint!("Elige candidata [1-{}]: ", candidates.len());
    std::io::stderr().flush().map_err(LoomError::IoPlain)?;
    let mut input = String::new();
    std::io::stdin()
        .read_line(&mut input)
        .map_err(LoomError::IoPlain)?;
    input
        .trim()
        .parse::<usize>()
        .map_err(|_| LoomError::Usage("la candidata debe seleccionarse con un número".to_string()))
}

fn color_map(scheme: &loom_core::scheme::Scheme) -> Value {
    let mut colors = Map::new();
    for (slot, color) in &scheme.colors {
        colors.insert(slot.clone(), json!(color.css_hex()));
    }
    Value::Object(colors)
}

fn round(value: f32) -> f64 {
    ((value as f64) * 100.0).round() / 100.0
}
