use super::roles::{add_luminance_ladder, ensure_contrast};
use crate::color::contrast_ratio;
use crate::error::{LoomError, Result};
use crate::scheme::{Scheme, Variant};

const ACCENT_SLOTS: [&str; 8] = [
    "base08", "base09", "base0a", "base0b", "base0c", "base0d", "base0e", "base0f",
];

#[derive(Debug, Clone, Default)]
pub struct AdjustOptions {
    /// Matiz en grados, rango −360…360.
    pub hue: f32,
    /// Cambio de saturación porcentual, rango −100…100.
    pub saturation: f32,
    /// Cambio de luminosidad porcentual, rango −100…100.
    pub lightness: f32,
    /// Cambio de contraste porcentual, rango −100…100.
    pub contrast: f32,
    /// Temperatura porcentual, rango −100…100.
    pub temperature: f32,
    pub vibrance: f32,
    pub shadows: f32,
    pub highlights: f32,
    pub tint: f32,
    pub black_point: f32,
    pub white_point: f32,
    /// Ausente equivale a 1.0.
    pub gamma: Option<f32>,
}

impl AdjustOptions {
    pub fn is_noop(&self) -> bool {
        self.hue == 0.0
            && self.saturation == 0.0
            && self.lightness == 0.0
            && self.contrast == 0.0
            && self.temperature == 0.0
            && self.extra_percentages().iter().all(|value| *value == 0.0)
            && self.gamma.unwrap_or(1.0) == 1.0
    }

    fn extra_percentages(&self) -> [f32; 6] {
        [
            self.vibrance,
            self.shadows,
            self.highlights,
            self.tint,
            self.black_point,
            self.white_point,
        ]
    }

    fn validate(&self) -> Result<()> {
        if !(0.5..=2.0).contains(&self.gamma.unwrap_or(1.0))
            || self
                .extra_percentages()
                .iter()
                .any(|n| !(-100.0..=100.0).contains(n))
        {
            return Err(LoomError::Usage(
                "gamma admite 0.5…2.0; los ajustes porcentuales, −100…100".into(),
            ));
        }
        if !self.hue.is_finite()
            || !self.saturation.is_finite()
            || !self.lightness.is_finite()
            || !self.contrast.is_finite()
            || !self.temperature.is_finite()
        {
            return Err(LoomError::Usage(
                "los ajustes deben ser números finitos".to_string(),
            ));
        }
        if self.hue.abs() > 360.0
            || self.saturation.abs() > 100.0
            || self.lightness.abs() > 100.0
            || self.contrast.abs() > 100.0
            || self.temperature.abs() > 100.0
        {
            return Err(LoomError::Usage(
                "hue admite −360…360; sat, light, contrast y temp admiten −100…100".to_string(),
            ));
        }
        Ok(())
    }
}

pub fn adjust_scheme(scheme: &Scheme, options: &AdjustOptions) -> Result<Scheme> {
    options.validate()?;
    if options.is_noop() {
        return Ok(scheme.clone());
    }

    let temperature_hue = options.temperature / 100.0 * 30.0;
    let mut adjusted = scheme.clone();
    for (slot, color) in &scheme.colors {
        let mut lab = color.to_oklab();
        lab.a += options.tint * 0.001;
        let mut lch = lab.to_oklch();
        lch.h = (lch.h + options.hue + temperature_hue).rem_euclid(360.0);
        lch.c = (lch.c * (1.0 + options.saturation / 100.0)).clamp(0.0, 0.5);
        lch.c *= 1.0 + options.vibrance / 100.0 * (1.0 - lch.c / 0.35).clamp(0.0, 1.0);
        let l = lch.l;
        let shadow_weight = (1.0 - l).powi(2) * l;
        let highlight_weight = l.powi(2) * (1.0 - l);
        lch.l = (l
            + (options.shadows * shadow_weight
                + options.highlights * highlight_weight
                + options.black_point * (1.0 - l)
                + options.white_point * l)
                / 100.0)
            .clamp(0.0, 1.0)
            .powf(1.0 / options.gamma.unwrap_or(1.0));
        lch.l =
            ((lch.l - 0.5) * (1.0 + options.contrast / 100.0) + 0.5 + options.lightness / 100.0)
                .clamp(0.0, 1.0);
        adjusted.colors.insert(slot.clone(), lch.to_rgb());
    }

    constrain_roles(&mut adjusted)?;
    adjusted.validate_accessible()?;
    Ok(adjusted)
}

fn constrain_roles(scheme: &mut Scheme) -> Result<()> {
    let original_background = scheme
        .get("base00")
        .ok_or_else(|| LoomError::InvalidPalette("falta base00".to_string()))?;
    let variant = scheme.variant;
    let mut background_lch = original_background.to_oklch();
    background_lch.l = match variant {
        Variant::Dark => background_lch.l.min(0.29),
        Variant::Light => background_lch.l.max(0.88),
    };
    background_lch.c = background_lch.c.min(0.08);
    let background = background_lch.to_rgb();
    scheme.colors.insert("base00".to_string(), background);

    let original_text = scheme
        .get("base05")
        .ok_or_else(|| LoomError::InvalidPalette("falta base05".to_string()))?;
    let text = ensure_contrast(original_text, background, 7.0);
    scheme.colors.insert("base05".to_string(), text);

    for slot in ACCENT_SLOTS.into_iter().chain(
        ["base12", "base13", "base14", "base15", "base16", "base17"]
            .into_iter()
            .filter(|_| scheme.system == crate::scheme::System::Base24),
    ) {
        let original = scheme
            .get(slot)
            .ok_or_else(|| LoomError::InvalidPalette(format!("falta {slot}")))?;
        let accent = ensure_contrast(original, background, 4.5);
        scheme.colors.insert(slot.to_string(), accent);
    }

    let mut ladder = std::collections::BTreeMap::new();
    add_luminance_ladder(&mut ladder, background, text, variant);
    for (slot, color) in ladder {
        scheme.colors.insert(slot, color);
    }

    if contrast_ratio(text, background) < 7.0 {
        return Err(LoomError::InvalidPalette(
            "no se pudo conservar el contraste del texto tras el ajuste".to_string(),
        ));
    }
    Ok(())
}
