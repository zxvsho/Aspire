//! `loom preview`: swatches truecolor, muestra ANSI y ratios de contraste.

use crate::output::Out;
use loom_core::color::{contrast_ratio, Rgb};
use loom_core::error::{LoomError, Result};
use loom_core::lookup;
use loom_core::scheme::{display_key, Scheme};
use loom_core::store::Store;
use loom_core::tinty::Tinty;
use serde_json::{json, Map};
use std::io::IsTerminal;

pub(crate) fn preview_command(
    out: &Out,
    store: &Store,
    tinty: &Tinty,
    requested: Option<String>,
) -> Result<()> {
    let scheme = match requested {
        Some(query) => {
            let theme = lookup::resolve(&query, tinty, store)?;
            theme.load(tinty)?
        }
        None => {
            let current = lookup::current(tinty, store)?.ok_or_else(|| {
                LoomError::Usage(
                    "no hay tema activo; indica uno con `loom preview <tema>`".to_string(),
                )
            })?;
            current.theme.load(tinty)?
        }
    };

    if out.json {
        let mut colors = Map::new();
        for (slot, color) in &scheme.colors {
            colors.insert(display_key(slot), json!(color.css_hex()));
        }
        let mut ratio_map = Map::new();
        if let Some(background) = scheme.get("base00") {
            if let Some(foreground) = scheme.get("base05") {
                ratio_map.insert(
                    "base05/base00".to_string(),
                    json!(round_ratio(contrast_ratio(foreground, background))),
                );
            }
            for slot in ["base08", "base0b", "base0a", "base0d", "base0e", "base0c"] {
                if let Some(color) = scheme.get(slot) {
                    ratio_map.insert(
                        format!("{slot}/base00"),
                        json!(round_ratio(contrast_ratio(color, background))),
                    );
                }
            }
        }
        let ansi = scheme
            .ansi()
            .iter()
            .enumerate()
            .filter_map(|(index, color)| {
                color.map(|color| json!({ "index": index, "hex": color.css_hex() }))
            })
            .collect::<Vec<_>>();
        return out.json(&json!({
            "name": scheme.name,
            "slug": scheme.slug,
            "author": scheme.author,
            "system": scheme.system.as_str(),
            "variant": scheme.variant.as_str(),
            "colors": colors,
            "contrast": ratio_map,
            "ansi": ansi,
        }));
    }

    let color_enabled = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    out.data(format!(
        "{}  ·  {} {}",
        scheme.name,
        scheme.system.as_str(),
        scheme.variant.as_str()
    ));
    for slot in scheme.system.slots() {
        if let Some(color) = scheme.get(slot) {
            out.data(format!(
                "{} {}  {:<10} {}",
                swatch(color, color_enabled),
                display_key(slot),
                color.css_hex(),
                contrast_note(&scheme, slot)
            ));
        }
    }

    let ansi = scheme.ansi();
    let mut strip = String::new();
    for (index, color) in ansi.iter().enumerate() {
        if let Some(color) = color {
            strip.push_str(&ansi_cell(index, *color, color_enabled));
            strip.push(' ');
        }
    }
    out.data(format!("ANSI  {strip}"));
    Ok(())
}

fn swatch(color: Rgb, enabled: bool) -> String {
    if enabled {
        format!("\x1b[48;2;{};{};{}m    \x1b[0m", color.r, color.g, color.b)
    } else {
        "[  ]".to_string()
    }
}

fn ansi_cell(index: usize, color: Rgb, enabled: bool) -> String {
    if enabled {
        format!(
            "\x1b[38;2;{};{};{}m{index:02}\x1b[0m",
            color.r, color.g, color.b
        )
    } else {
        format!("{index:02}")
    }
}

fn contrast_note(scheme: &Scheme, slot: &str) -> String {
    let Some(background) = scheme.get("base00") else {
        return String::new();
    };
    let Some(color) = scheme.get(slot) else {
        return String::new();
    };
    let ratio = contrast_ratio(color, background);
    let (role, minimum) = if slot == "base05" {
        ("texto", 7.0)
    } else if matches!(
        slot,
        "base08" | "base0b" | "base0a" | "base0d" | "base0e" | "base0c"
    ) {
        ("acento", 4.5)
    } else {
        return format!("{ratio:.2}:1");
    };
    let status = if ratio >= minimum { "ok" } else { "bajo" };
    format!("{ratio:.2}:1 {role} {status}")
}

fn round_ratio(ratio: f32) -> f64 {
    ((ratio as f64) * 100.0).round() / 100.0
}
