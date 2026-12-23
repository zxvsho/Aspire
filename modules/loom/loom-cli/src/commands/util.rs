//! Utilidades compartidas por varios subcomandos.

use loom_core::color::Rgb;
use loom_core::error::{LoomError, Result};

pub(crate) fn parse_color(value: &str) -> Result<Rgb> {
    Rgb::from_hex(value)
        .ok_or_else(|| LoomError::Usage(format!("color no válido `{value}`; usa #RRGGBB")))
}
