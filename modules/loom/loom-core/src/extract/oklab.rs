use crate::color::{Oklab, Oklch, Rgb};

pub(super) fn distance_squared(left: Oklab, right: Oklab) -> f32 {
    let dl = left.l - right.l;
    let da = left.a - right.a;
    let db = left.b - right.b;
    dl * dl + da * da + db * db
}

pub(super) fn average(colors: &[Rgb]) -> Rgb {
    if colors.is_empty() {
        return Rgb::new(0, 0, 0);
    }
    let count = colors.len() as f32;
    let (l, a, b) = colors.iter().fold((0.0, 0.0, 0.0), |sum, color| {
        let lab = color.to_oklab();
        (sum.0 + lab.l, sum.1 + lab.a, sum.2 + lab.b)
    });
    Oklab {
        l: l / count,
        a: a / count,
        b: b / count,
    }
    .to_rgb()
}

pub(super) fn from_lch(lightness: f32, chroma: f32, hue: f32) -> Rgb {
    Oklch {
        l: lightness.clamp(0.0, 1.0),
        c: chroma.max(0.0),
        h: hue.rem_euclid(360.0),
    }
    .to_rgb()
}

pub(super) fn hue_distance(left: f32, right: f32) -> f32 {
    let distance = (left - right).abs().rem_euclid(360.0);
    distance.min(360.0 - distance)
}
