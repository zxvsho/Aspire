// Colores de reesquema: análisis y mezcla, tonos derivados de la paleta (los mismos que calcula el shell), fondos de pantalla desde la paleta.
// Sin archivos ni configuración: código común del shell y herramientas de desarrollo (aspire-dev).

use image::{Rgb, RgbImage};
use std::collections::HashMap;

// ── colores ───────────────────────────────────────────────────────────────────
/// redondeo al entero más cercano, la mitad hacia el par: y si no, los tonos se dispersan con los ya escritos en los archivos
pub fn round_even(v: f64) -> f64 {
    if (v - v.trunc()).abs() == 0.5 {
        2.0 * (v / 2.0).round()
    } else {
        v.round()
    }
}

pub fn rgb(h: &str) -> (i64, i64, i64) {
    let h = h.trim_start_matches('#');
    let n = |i: usize| h.get(i..i + 2).and_then(|s| i64::from_str_radix(s, 16).ok()).unwrap_or(0);
    (n(0), n(2), n(4))
}

pub fn hexc(r: f64, g: f64, b: f64) -> String {
    let c = |v: f64| round_even(v).clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", c(r), c(g), c(b))
}

pub fn mix(a: &str, b: &str, t: f64) -> String {
    let (a, b) = (rgb(a), rgb(b));
    let m = |x: i64, y: i64| x as f64 + (y as f64 - x as f64) * t;
    hexc(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

fn hue(r: f64, g: f64, b: f64, maxc: f64, range: f64) -> f64 {
    let (rc, gc, bc) = ((maxc - r) / range, (maxc - g) / range, (maxc - b) / range);
    let h = if r == maxc {
        bc - gc
    } else if g == maxc {
        2.0 + rc - bc
    } else {
        4.0 + gc - rc
    };
    (h / 6.0).rem_euclid(1.0)
}

fn rgb_to_hsv(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let (maxc, minc) = (r.max(g).max(b), r.min(g).min(b));
    if minc == maxc {
        return (0.0, 0.0, maxc);
    }
    (hue(r, g, b, maxc, maxc - minc), (maxc - minc) / maxc, maxc)
}

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> (f64, f64, f64) {
    if s == 0.0 {
        return (v, v, v);
    }
    let i = (h * 6.0).trunc();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match (i as i64).rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

/// Color de tono fijo `hue` (grados) con la saturación y el brillo de `base`: completa los huecos de
/// una paleta de un solo acento cuando un programa necesita tonos distintos (ANSI: rojo, verde…).
pub fn hue_of(base: &str, hue: f64) -> String {
    let (r, g, b) = unit(base);
    let (_, s, v) = rgb_to_hsv(r, g, b);
    let (r, g, b) = hsv_to_rgb(hue / 360.0, s.clamp(0.5, 0.85), v.clamp(0.6, 0.85));
    hexc(r * 255.0, g * 255.0, b * 255.0)
}

/// Sube el color a un brillo mínimo conservando tono y saturación: los ANSI no deben verse
/// apagados sobre el fondo oscuro.
pub fn at_least_v(c: &str, min_v: f64) -> String {
    let (r, g, b) = unit(c);
    let (h, s, v) = rgb_to_hsv(r, g, b);
    if v >= min_v {
        return c.to_string();
    }
    let (r, g, b) = hsv_to_rgb(h, s.max(0.55), min_v);
    hexc(r * 255.0, g * 255.0, b * 255.0)
}

/// (tono, luminancia, saturación)
pub fn rgb_to_hls(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let (maxc, minc) = (r.max(g).max(b), r.min(g).min(b));
    let l = (maxc + minc) / 2.0;
    if minc == maxc {
        return (0.0, l, 0.0);
    }
    let range = maxc - minc;
    let s = if l <= 0.5 { range / (maxc + minc) } else { range / (2.0 - maxc - minc) };
    (hue(r, g, b, maxc, range), l, s)
}

pub fn unit(h: &str) -> (f64, f64, f64) {
    let (r, g, b) = rgb(h);
    (r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0)
}

pub fn scale_v(h: &str, k: f64) -> String {
    let (r, g, b) = unit(h);
    let (hh, mut s, mut v) = rgb_to_hsv(r, g, b);
    v *= k;
    // como Qt.lighter: lo que no cabe en el brillo se quita de la saturación
    if v > 1.0 {
        s = (s - (v - 1.0)).max(0.0);
        v = 1.0;
    }
    let (r, g, b) = hsv_to_rgb(hh, s, v);
    hexc(r * 255.0, g * 255.0, b * 255.0)
}

/// paleta: los mismos nombres que en palette.json de la shell (theme.rs)
#[derive(Clone, Default)]
pub struct P(pub HashMap<String, String>);

/// color estricto de 16 bits por componente `#rrggbb`: nada extra entrará en CSS/kitty
fn clean_hex(s: &str) -> Option<String> {
    let h = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(format!("#{}", h.to_ascii_lowercase()))
    } else {
        None
    }
}

impl P {
    pub fn g(&self, k: &str) -> &str {
        self.0.get(k).map_or("#000000", |s| s.as_str())
    }
    pub fn light(&self) -> bool {
        self.0.get("mode").is_some_and(|m| m == "light")
    }
    /// el texto más contrastante: blanco en tema oscuro, negro en tema claro
    pub fn hi(&self) -> String {
        self.0.get("textHi").cloned().unwrap_or_else(|| if self.light() { "#000000".into() } else { "#ffffff".into() })
    }
    pub fn of(rows: Vec<(&str, String)>) -> P {
        P(rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    pub fn parse(text: &str) -> Option<P> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        let mut out = HashMap::new();
        for (k, x) in v.as_object()? {
            let Some(s) = x.as_str() else { continue };
            if k == "mode" {
                out.insert(k.clone(), if s == "light" { "light" } else { "dark" }.to_string());
            } else if let Some(c) = clean_hex(s) {
                out.insert(k.clone(), c);
            }
        }
        (!out.is_empty()).then_some(P(out))
    }
}

/// los mismos tonos que muestra la shell (theme.rs), — para ejecutarlo sin la shell
pub fn derive(accent: &str, tint: f64, light: bool) -> P {
    let accent_clean = clean_hex(accent).unwrap_or_else(|| "#c4161c".to_string());
    let accent = accent_clean.as_str();
    if light {
        return derive_light(accent, tint);
    }
    let bg = mix("#080707", accent, 0.035 * tint);
    let panel = mix("#0e0c0c", accent, 0.055 * tint);
    let (r, g, b) = unit(accent);
    let lig = rgb_to_hls(r, g, b).1;
    P::of(vec![
        ("surface", mix("#161313", accent, 0.08 * tint)),
        ("surfaceHi", mix("#1f1b1b", accent, 0.12 * tint)),
        ("codeBg", mix("#050404", accent, 0.02 * tint)),
        ("border", mix(&panel, accent, 0.3)),
        ("dim", mix(&panel, accent, 0.45)),
        ("accent", accent.to_string()),
        ("deep", scale_v(accent, 1.0 / 1.6)),
        ("glow", scale_v(accent, 1.0 / 1.15)),
        ("bright", scale_v(accent, 1.3)),
        ("selection", mix(&bg, accent, 0.55)),
        ("text", mix("#ebe5e4", accent, 0.05)),
        ("textDim", mix("#8c8282", accent, 0.12)),
        ("textFaint", mix("#5c5252", accent, 0.1)),
        ("onAccent", if lig > 0.6 { "#0b0909" } else { "#ffffff" }.to_string()),
        ("textHi", "#ffffff".to_string()),
        ("red", hue_of(accent, 0.0)),
        ("green", hue_of(accent, 120.0)),
        ("yellow", hue_of(accent, 45.0)),
        ("blue", hue_of(accent, 210.0)),
        ("magenta", hue_of(accent, 285.0)),
        ("cyan", hue_of(accent, 185.0)),
        ("ansi0", bg.clone()),
        ("ansi1", hue_of(accent, 0.0)),
        ("ansi2", hue_of(accent, 120.0)),
        ("ansi3", hue_of(accent, 45.0)),
        ("ansi4", hue_of(accent, 210.0)),
        ("ansi5", hue_of(accent, 285.0)),
        ("ansi6", hue_of(accent, 185.0)),
        ("ansi7", mix("#ebe5e4", accent, 0.05)),
        ("ansi8", mix("#5c5252", accent, 0.1)),
        ("ansi9", at_least_v(&mix(&hue_of(accent, 0.0), "#ffffff", 0.22), 0.72)),
        ("ansi10", at_least_v(&mix(&hue_of(accent, 120.0), "#ffffff", 0.22), 0.72)),
        ("ansi11", at_least_v(&mix(&hue_of(accent, 45.0), "#ffffff", 0.22), 0.72)),
        ("ansi12", at_least_v(&mix(&hue_of(accent, 210.0), "#ffffff", 0.22), 0.72)),
        ("ansi13", at_least_v(&mix(&hue_of(accent, 285.0), "#ffffff", 0.22), 0.72)),
        ("ansi14", at_least_v(&mix(&hue_of(accent, 185.0), "#ffffff", 0.22), 0.72)),
        ("ansi15", mix("#ebe5e4", accent, 0.05)),
        ("ok", "#78c878".to_string()),
        ("warn", "#ffaa28".to_string()),
        ("mode", "dark".to_string()),
        ("bg", bg),
        ("panel", panel),
    ])
}

/// tema claro como en theme.rs (Theme::light): el acento se oscurece hasta ser legible en papel
fn derive_light(accent: &str, tint: f64) -> P {
    let lig = |h: &str| {
        let (r, g, b) = unit(h);
        rgb_to_hls(r, g, b).1
    };
    let mut a = accent.to_string();
    for _ in 0..12 {
        if lig(&a) <= 0.46 {
            break;
        }
        a = scale_v(&a, 0.9);
    }
    let bg = mix("#f4f0ed", accent, 0.04 * tint);
    let panel = mix("#ebe6e2", accent, 0.06 * tint);
    P::of(vec![
        ("surface", mix("#ddd6d1", accent, 0.08 * tint)),
        ("surfaceHi", mix("#d0c8c2", accent, 0.12 * tint)),
        ("codeBg", mix("#fbf9f7", accent, 0.02 * tint)),
        ("border", mix(&panel, &a, 0.38)),
        ("dim", mix(&panel, &a, 0.55)),
        ("deep", scale_v(&a, 1.0 / 1.35)),
        ("glow", scale_v(&a, 1.0 / 1.1)),
        ("bright", scale_v(&a, 0.82)),
        ("selection", mix(&bg, accent, 0.3)),
        ("text", mix("#1c1717", &a, 0.06)),
        ("textDim", mix("#5e5555", &a, 0.1)),
        ("textFaint", mix("#958c89", &a, 0.08)),
        ("onAccent", if lig(&a) > 0.6 { "#0b0909" } else { "#ffffff" }.to_string()),
        ("textHi", "#000000".to_string()),
        ("red", hue_of(&a, 0.0)),
        ("green", hue_of(&a, 120.0)),
        ("yellow", hue_of(&a, 45.0)),
        ("blue", hue_of(&a, 210.0)),
        ("magenta", hue_of(&a, 285.0)),
        ("cyan", hue_of(&a, 185.0)),
        ("ansi0", bg.clone()),
        ("ansi1", hue_of(&a, 0.0)),
        ("ansi2", hue_of(&a, 120.0)),
        ("ansi3", hue_of(&a, 45.0)),
        ("ansi4", hue_of(&a, 210.0)),
        ("ansi5", hue_of(&a, 285.0)),
        ("ansi6", hue_of(&a, 185.0)),
        ("ansi7", mix("#1c1717", &a, 0.06)),
        ("ansi8", mix("#958c89", &a, 0.08)),
        ("ansi9", at_least_v(&mix(&hue_of(&a, 0.0), "#000000", 0.22), 0.55)),
        ("ansi10", at_least_v(&mix(&hue_of(&a, 120.0), "#000000", 0.22), 0.55)),
        ("ansi11", at_least_v(&mix(&hue_of(&a, 45.0), "#000000", 0.22), 0.55)),
        ("ansi12", at_least_v(&mix(&hue_of(&a, 210.0), "#000000", 0.22), 0.55)),
        ("ansi13", at_least_v(&mix(&hue_of(&a, 285.0), "#000000", 0.22), 0.55)),
        ("ansi14", at_least_v(&mix(&hue_of(&a, 185.0), "#000000", 0.22), 0.55)),
        ("ansi15", mix("#1c1717", &a, 0.06)),
        ("ok", "#2e8b3a".to_string()),
        ("warn", "#b86a00".to_string()),
        ("mode", "light".to_string()),
        ("accent", a),
        ("bg", bg),
        ("panel", panel),
    ])
}

// ── fondos ────────────────────────────────────────────────────────────────────
const BAYER: [f64; 16] = [0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.];

/// imagen en un cuarto de pantalla: la shell la estira ×4 sin suavizado
pub fn wallpaper_img(p: &P, w: u32, h: u32) -> RgbImage {
    let (bg, ac, dot) = (rgb(p.g("bg")), rgb(p.g("accent")), rgb(p.g("border")));
    let (bg, ac, dot) = ([bg.0 as f64, bg.1 as f64, bg.2 as f64], [ac.0 as f64, ac.1 as f64, ac.2 as f64], [dot.0 as f64, dot.1 as f64, dot.2 as f64]);
    // los reflejos se limitan para que ninguna zona del fondo se vuelva demasiado brillante
    let (levels, peak) = (7.0_f64, if p.light() { 0.18 } else { 0.12 });
    let (fw, fh) = (w as f64, h as f64);
    let d = (fw * fw + fh * fh).powf(0.5);
    let (r1, r2) = (d * 0.75, d * 0.45);
    let mut img = RgbImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f64, y as f64);
            let a = (1.0 - ((fw - fx).powi(2) + (fh - fy).powi(2)).powf(0.5) / r1).max(0.0);
            let b = (1.0 - (fx * fx + fy * fy).powf(0.5) / r2).max(0.0);
            let g = a * a + b * b * 0.4;
            let q = (g * levels + BAYER[((y & 3) * 4 + (x & 3)) as usize] / 16.0).trunc() / levels * peak;
            let mut c = [bg[0] + (ac[0] - bg[0]) * q, bg[1] + (ac[1] - bg[1]) * q, bg[2] + (ac[2] - bg[2]) * q];
            if x % 10 == 5 && y % 10 == 5 {
                c = [c[0] + (dot[0] - c[0]) * 0.35, c[1] + (dot[1] - c[1]) * 0.35, c[2] + (dot[2] - c[2]) * 0.35];
            }
            img.put_pixel(x, y, Rgb([round_even(c[0]) as u8, round_even(c[1]) as u8, round_even(c[2]) as u8]));
        }
    }
    img
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_rejects_config_injection() {
        let bad = r##"{"accent": "#ff0000\"\nspawn \"id\"", "bg": "#101010", "mode": "light"}"##;
        let p = P::parse(bad).unwrap();
        assert_eq!(p.g("bg"), "#101010");
        assert_eq!(p.g("mode"), "light");
        assert!(!p.0.contains_key("accent"));
        let d = derive("#00ff00\"\nspawn \"evil\"", 1.0, false);
        assert_eq!(d.g("accent"), "#c4161c");
    }

    #[test]
    fn wallpaper_highlights_stay_below_the_brightness_cap() {
        let p = derive("#ffffff", 1.0, false);
        let bg = rgb(p.g("bg"));
        let bg = [bg.0, bg.1, bg.2];
        let image = wallpaper_img(&p, 32, 32);
        for pixel in image.pixels() {
            for (channel, base) in pixel.0.iter().zip(bg) {
                assert!(*channel as i64 <= base + 50);
            }
        }
    }
}
