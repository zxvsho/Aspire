//! Color: sRGB, OKLab/OKLCH y contraste WCAG.
//!
//! Los cálculos se hacen en OKLab porque Loom extrae y ajusta paletas en ese
//! espacio; sRGB solo se usa para leer y escribir hexadecimales.

/// Color sRGB de 8 bits por canal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Lee `#rrggbb` o `#rrggbbaa` (el alfa se ignora).
    pub fn from_hex(text: &str) -> Option<Self> {
        let hex = text.trim().trim_start_matches('#');
        if !(hex.len() == 6 || hex.len() == 8) || !hex.is_ascii() {
            return None;
        }
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    /// Hexadecimal en minúsculas, sin `#`.
    pub fn hex(self) -> String {
        format!("{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Hexadecimal con `#`, listo para CSS/TOML.
    pub fn css_hex(self) -> String {
        format!("#{}", self.hex())
    }

    fn linear(self) -> [f32; 3] {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        [channel(self.r), channel(self.g), channel(self.b)]
    }
}

/// Luminancia relativa WCAG (0.0 negro, 1.0 blanco).
pub fn relative_luminance(color: Rgb) -> f32 {
    let [r, g, b] = color.linear();
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Ratio de contraste WCAG entre dos colores (1.0–21.0).
pub fn contrast_ratio(first: Rgb, second: Rgb) -> f32 {
    let a = relative_luminance(first);
    let b = relative_luminance(second);
    let (lighter, darker) = if a >= b { (a, b) } else { (b, a) };
    (lighter + 0.05) / (darker + 0.05)
}

/// Color OKLab.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oklab {
    pub l: f32,
    pub a: f32,
    pub b: f32,
}

/// Color OKLCH (luminosidad, croma, matiz en grados 0–360).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oklch {
    pub l: f32,
    pub c: f32,
    pub h: f32,
}

impl From<Rgb> for Oklab {
    fn from(color: Rgb) -> Self {
        let [r, g, b] = color.linear();
        let l = 0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b;
        let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
        let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;

        let l_ = l.cbrt();
        let m_ = m.cbrt();
        let s_ = s.cbrt();

        Self {
            l: 0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_,
            a: 1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_,
            b: 0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_,
        }
    }
}

impl Oklab {
    fn linear_rgb(color: Oklab) -> [f32; 3] {
        let l_ = color.l + 0.396_337_78 * color.a + 0.215_803_76 * color.b;
        let m_ = color.l - 0.105_561_346 * color.a - 0.063_854_17 * color.b;
        let s_ = color.l - 0.089_484_18 * color.a - 1.291_485_5 * color.b;

        let l = l_ * l_ * l_;
        let m = m_ * m_ * m_;
        let s = s_ * s_ * s_;

        [
            4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
            -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
            -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
        ]
    }
}

impl From<Oklab> for Rgb {
    fn from(color: Oklab) -> Self {
        let [r, g, b] = Oklab::linear_rgb(color);
        Self {
            r: linear_to_srgb(r),
            g: linear_to_srgb(g),
            b: linear_to_srgb(b),
        }
    }
}

fn linear_to_srgb(value: f32) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let encoded = if value <= 0.003_130_8 {
        12.92 * value
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round().clamp(0.0, 255.0) as u8
}

impl From<Oklab> for Oklch {
    fn from(color: Oklab) -> Self {
        Self {
            l: color.l,
            c: color.a.hypot(color.b),
            h: color.b.atan2(color.a).to_degrees().rem_euclid(360.0),
        }
    }
}

impl From<Oklch> for Oklab {
    fn from(color: Oklch) -> Self {
        let radians = color.h.to_radians();
        Self {
            l: color.l,
            a: color.c * radians.cos(),
            b: color.c * radians.sin(),
        }
    }
}

impl Rgb {
    pub fn to_oklab(self) -> Oklab {
        Oklab::from(self)
    }

    pub fn to_oklch(self) -> Oklch {
        Oklch::from(self.to_oklab())
    }

    /// H en grados, S y L en el intervalo 0…1.
    pub fn to_hsl(self) -> [f32; 3] {
        let [r, g, b] = [self.r, self.g, self.b].map(|c| f32::from(c) / 255.0);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let l = (max + min) * 0.5;
        if d == 0.0 {
            return [0.0, 0.0, l];
        }
        let h = if max == r {
            (g - b) / d
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        [
            (60.0 * h).rem_euclid(360.0),
            d / (1.0 - (2.0 * l - 1.0).abs()),
            l,
        ]
    }

    pub fn from_hsl([h, s, l]: [f32; 3]) -> Self {
        let a = s * l.min(1.0 - l);
        let channel = |n: f32| {
            let k = (n + h / 30.0).rem_euclid(12.0);
            ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8
        };
        Self::new(channel(0.0), channel(8.0), channel(4.0))
    }

    pub fn harmonies(self) -> [Self; 5] {
        let lch = self.to_oklch();
        [-30.0, 120.0, 180.0, -120.0, 30.0].map(|delta| {
            Oklch {
                h: lch.h + delta,
                ..lch
            }
            .to_rgb()
        })
    }

    pub fn tones(self) -> [Self; 11] {
        let lch = self.to_oklch();
        std::array::from_fn(|i| match i {
            0 => Self::new(0, 0, 0),
            10 => Self::new(255, 255, 255),
            _ => Oklch {
                l: i as f32 / 10.0,
                ..lch
            }
            .to_rgb(),
        })
    }
}

impl Oklab {
    pub fn to_rgb(self) -> Rgb {
        Rgb::from(self)
    }

    pub fn to_oklch(self) -> Oklch {
        Oklch::from(self)
    }
}

impl Oklch {
    pub fn to_oklab(self) -> Oklab {
        Oklab::from(self)
    }

    pub fn to_rgb(self) -> Rgb {
        Rgb::from(self.to_oklab())
    }

    /// Fit sRGB by reducing chroma instead of clipping individual channels.
    pub(crate) fn to_rgb_preserving_hue(self) -> Rgb {
        let in_gamut = |chroma| {
            Oklab::linear_rgb(Self { c: chroma, ..self }.to_oklab())
                .into_iter()
                .all(|channel| (-0.000_001..=1.000_001).contains(&channel))
        };
        if in_gamut(self.c) {
            return self.to_rgb();
        }
        let (mut low, mut high) = (0.0, self.c);
        for _ in 0..14 {
            let mid = (low + high) / 2.0;
            if in_gamut(mid) {
                low = mid;
            } else {
                high = mid;
            }
        }
        Self { c: low, ..self }.to_rgb()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f32, expected: f32, tolerance: f32) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "se esperaba {expected} ± {tolerance}, se obtuvo {actual}"
        );
    }

    #[test]
    fn parses_and_formats_hex() {
        let color = Rgb::from_hex("#1D2021").expect("hex válido");
        assert_eq!(color, Rgb::new(0x1d, 0x20, 0x21));
        assert_eq!(color.hex(), "1d2021");
        assert_eq!(color.css_hex(), "#1d2021");
        assert_eq!(Rgb::from_hex("1d2021ff"), Some(color));
        assert_eq!(Rgb::from_hex("#12345"), None);
        assert_eq!(Rgb::from_hex("#12zz56"), None);
        assert_eq!(Rgb::from_hex("#éééééé"), None);
    }

    #[test]
    fn contrast_white_on_black_is_21() {
        assert_close(
            contrast_ratio(Rgb::new(255, 255, 255), Rgb::new(0, 0, 0)),
            21.0,
            0.01,
        );
        assert_close(
            contrast_ratio(Rgb::new(255, 255, 255), Rgb::new(255, 255, 255)),
            1.0,
            0.001,
        );
    }

    #[test]
    fn black_and_white_land_on_oklab_axis() {
        let black = Rgb::new(0, 0, 0).to_oklab();
        assert_close(black.l, 0.0, 0.001);
        assert_close(black.a, 0.0, 0.001);
        assert_close(black.b, 0.0, 0.001);

        let white = Rgb::new(255, 255, 255).to_oklab();
        assert_close(white.l, 1.0, 0.001);
        assert_close(white.a, 0.0, 0.001);
        assert_close(white.b, 0.0, 0.001);
    }

    #[test]
    fn red_primary_matches_reference_oklch() {
        let red = Rgb::new(255, 0, 0).to_oklch();
        assert_close(red.l, 0.628, 0.01);
        assert_close(red.c, 0.258, 0.01);
        assert_close(red.h, 29.23, 0.5);
    }

    #[test]
    fn oklab_roundtrip_preserves_colors() {
        for color in [
            Rgb::new(0, 23, 46),
            Rgb::new(246, 220, 172),
            Rgb::new(250, 169, 104),
            Rgb::new(2, 131, 145),
            Rgb::new(87, 137, 138),
        ] {
            let roundtrip = color.to_oklab().to_rgb();
            assert_eq!(roundtrip, color, "falló el roundtrip de {}", color.hex());
        }
    }

    #[test]
    fn oklch_roundtrip_preserves_colors() {
        for color in [Rgb::new(20, 40, 60), Rgb::new(230, 120, 30)] {
            let roundtrip = color.to_oklch().to_rgb();
            assert_eq!(roundtrip, color);
        }
    }
}
