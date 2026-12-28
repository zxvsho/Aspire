// Dígitos para relojes y muestras de fuente. A diferencia del texto de panel, conservan la proporción
// de la familia elegida: las pixeladas se amplían en celdas completas y las demás se ajustan por altura.

use crate::font::Glyph;
use crate::ft::Face;
use std::collections::HashMap;

const CAP: f32 = 0.625;
const PROBE: f32 = 200.0;

#[derive(Clone, Copy)]
enum Kind {
    Smooth(f32),
    Pixel(f32, i32),
}

pub struct Digits {
    face: Face,
    kind: Kind,
    cache: HashMap<(u32, char), Glyph>,
}

impl Digits {
    /// Busca una familia instalada; admite `Familia:style=Bold` y rechaza el fallback de fontconfig.
    pub fn load(name: &str) -> Option<Digits> {
        let (family, style) = name
            .trim()
            .split_once(":style=")
            .unwrap_or((name.trim(), ""));
        if family.is_empty() {
            return None;
        }
        let esc = |s: &str| {
            s.chars()
                .flat_map(|c| {
                    matches!(c, '-' | ',' | ':' | '\\')
                        .then_some('\\')
                        .into_iter()
                        .chain([c])
                })
                .collect::<String>()
        };
        let mut pattern = format!("{}:charset=30", esc(family));
        if !style.is_empty() {
            pattern += &format!(":style={}", esc(style));
        }
        let generic = matches!(family, "sans" | "sans-serif" | "serif" | "monospace");
        let (file, index) = crate::font::fc_find(&pattern, (!generic).then_some(family))?;
        Digits::open(&file, index)
    }

    /// Abre una fuente ya localizada por fontconfig.
    pub fn open(file: &str, index: u32) -> Option<Digits> {
        let face = Face::open(file, index)?;
        let bitmap = face.strike();
        let top = |em: f32| {
            ('0'..='9')
                .filter_map(|ch| face.plain(em, ch))
                .filter(|g| g.h > 0)
                .map(|g| -g.top)
                .max()
                .filter(|h| *h > 0)
        };
        let kind = if bitmap {
            Kind::Pixel(0.0, top(0.0)?)
        } else {
            match (5..=48).map(|n| n as f32).find(|em| crisp(&face, *em)) {
                Some(em) => Kind::Pixel(em, top(em)?),
                None => Kind::Smooth(top(PROBE)? as f32 / PROBE),
            }
        };
        Some(Digits {
            face,
            kind,
            cache: HashMap::new(),
        })
    }

    fn size(&self, big: u16) -> u32 {
        let height = (big as f32 * CAP).max(1.0);
        match self.kind {
            Kind::Smooth(top) => (height / top * 16.0).round().clamp(16.0, 16000.0) as u32,
            Kind::Pixel(_, cap) => ((height / cap.max(1) as f32 + 0.15).floor() as u32).max(1),
        }
    }

    pub fn is_pixel(&self) -> bool {
        matches!(self.kind, Kind::Pixel(..))
    }

    fn raster(&self, size: u32, ch: char) -> Glyph {
        let empty = |adv: i32| Glyph {
            w: 0,
            h: 0,
            left: 0,
            top: 0,
            adv,
            cov: vec![],
        };
        let (em, scale) = match self.kind {
            Kind::Smooth(_) => (size as f32 / 16.0, 1),
            Kind::Pixel(em, _) => (em, size as i32),
        };
        let digit = |c: char| {
            if !self.is_pixel() {
                self.face
                    .glyph_mode(em, c, false)
                    .filter(|_| self.face.has_char(c))
            } else {
                self.face.plain(em, c)
            }
        };
        let step = || {
            ('0'..='9')
                .filter_map(digit)
                .map(|g| g.adv.max(g.left + g.w))
                .max()
                .unwrap_or(1)
        };
        let Some(mut glyph) = digit(ch) else {
            let width = step();
            if ch != ':' {
                return empty((width / 2).max(1) * scale);
            }
            let q = (width / 5).max(1);
            let (w, h) = (q * scale, q * 4 * scale);
            let cov = (0..h)
                .flat_map(|y| {
                    std::iter::repeat(if y < q * scale || y >= h - q * scale {
                        255
                    } else {
                        0
                    })
                    .take(w as usize)
                })
                .collect();
            return Glyph {
                w,
                h,
                left: q * scale,
                top: -h - q * scale,
                adv: w + 2 * q * scale,
                cov,
            };
        };
        if ch.is_ascii_digit() {
            let width = step();
            glyph.left += (width - glyph.adv.max(glyph.left + glyph.w)) / 2;
            glyph.adv = width;
        }
        if scale > 1 {
            let (w, h) = (glyph.w * scale, glyph.h * scale);
            let cov = (0..w * h)
                .map(|i| glyph.cov[((i / w / scale) * glyph.w + i % w / scale) as usize])
                .collect();
            Glyph {
                w,
                h,
                left: glyph.left * scale,
                top: glyph.top * scale,
                adv: glyph.adv * scale,
                cov,
            }
        } else {
            glyph
        }
    }

    pub(crate) fn glyph(&mut self, big: u16, ch: char) -> &Glyph {
        let key = (self.size(big), ch);
        if !self.cache.contains_key(&key) {
            if self.cache.len() >= 96 {
                self.cache.clear();
            }
            let glyph = self.raster(key.0, ch);
            self.cache.insert(key, glyph);
        }
        &self.cache[&key]
    }

    pub fn width(&mut self, big: u16, text: &str) -> i32 {
        text.chars().map(|ch| self.glyph(big, ch).adv).sum()
    }
}

fn crisp(face: &Face, em: f32) -> bool {
    "80235".chars().all(|ch| {
        face.plain(em, ch)
            .is_some_and(|g| g.w >= 2 && g.h >= 4 && g.cov.iter().all(|v| *v <= 8 || *v >= 247))
    })
}

#[cfg(test)]
mod tests {
    use super::Digits;

    fn tiny() -> Option<Digits> {
        Digits::open(concat!(env!("CARGO_MANIFEST_DIR"), "/fonts/Tiny5.ttf"), 0)
    }

    #[test]
    fn pixel_font_is_detected_and_keeps_equal_digit_advances() {
        let Some(mut digits) = tiny() else { return };
        assert!(digits.is_pixel());
        assert_eq!(digits.size(64), 8);
        let width = digits.width(64, "8");
        assert!(('0'..='9').all(|ch| digits.width(64, &ch.to_string()) == width));
        assert_eq!(digits.width(64, "11:11"), digits.width(64, "88:88"));
    }

    #[test]
    fn missing_colon_and_non_digit_glyphs_have_stable_widths() {
        let Some(mut digits) = tiny() else { return };
        assert!(digits.width(48, "8") > 0);
        assert!(digits.width(48, "8 8") > digits.width(48, "88"));
    }

    #[test]
    fn unknown_font_is_not_silently_replaced() {
        assert!(Digits::load("No Such Aspire Font 9000").is_none());
        assert!(Digits::load("").is_none());
    }
}
