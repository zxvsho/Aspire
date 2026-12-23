//! Utilidades de dibujo sobre `tiny-skia`.
//!
//! `tiny-skia` trabaja con píxeles RGBA premultiplicados. El formato
//! `wl_shm::Format::Argb8888` de Wayland es BGRA premultiplicado en
//! little-endian, por eso al final se intercambian los canales R y B.

use cosmic_text::Color as CosmicColor;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapMut, Rect, Stroke,
    Transform,
};

/// Rectángulo de recorte opcional `(x0, y0, x1, y1)` en píxeles.
pub type ClipRect = (i32, i32, i32, i32);

// ---------------------------------------------------------------------------
// Mezcla manual de glifos
// ---------------------------------------------------------------------------

/// Mezcla un color (cobertura de glifo en alfa, premultiplicado) sobre el
/// pixmap premultiplicado, opcionalmente recortado a `clip`.
pub fn blend_rect(
    pixmap: &mut PixmapMut<'_>,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    color: CosmicColor,
    clip: Option<ClipRect>,
) {
    let (sr, sg, sb, sa) = color.as_rgba_tuple();
    if sa == 0 || w == 0 || h == 0 {
        return;
    }

    let pw = pixmap.width() as i32;
    let ph = pixmap.height() as i32;
    let mut x0 = x.max(0);
    let mut y0 = y.max(0);
    let mut x1 = (x.saturating_add(w as i32)).min(pw);
    let mut y1 = (y.saturating_add(h as i32)).min(ph);
    if let Some((cx0, cy0, cx1, cy1)) = clip {
        x0 = x0.max(cx0);
        y0 = y0.max(cy0);
        x1 = x1.min(cx1);
        y1 = y1.min(cy1);
    }
    if x0 >= x1 || y0 >= y1 {
        return;
    }

    let data = pixmap.data_mut();
    let stride = pw as usize * 4;
    let a = sa as u32;
    let inv = 255 - a;

    // Canal de origen ya premultiplicado.
    let spr = (sr as u32 * a + 127) / 255;
    let spg = (sg as u32 * a + 127) / 255;
    let spb = (sb as u32 * a + 127) / 255;

    for py in y0..y1 {
        let row = py as usize * stride;
        for px in x0..x1 {
            let i = row + px as usize * 4;
            let dr = data[i] as u32;
            let dg = data[i + 1] as u32;
            let db = data[i + 2] as u32;
            let da = data[i + 3] as u32;

            let oa = a + (da * inv + 127) / 255;
            let or = spr + (dr * inv + 127) / 255;
            let og = spg + (dg * inv + 127) / 255;
            let ob = spb + (db * inv + 127) / 255;

            data[i] = or.min(255) as u8;
            data[i + 1] = og.min(255) as u8;
            data[i + 2] = ob.min(255) as u8;
            data[i + 3] = oa.min(255) as u8;
        }
    }
}

// ---------------------------------------------------------------------------
// Formas
// ---------------------------------------------------------------------------

pub fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = radius.max(0.0).min(w / 2.0).min(h / 2.0);
    if r <= 0.01 {
        return Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect);
    }

    // Aproximación estándar de un cuarto de círculo con Bézier cúbica.
    let k = r * 0.552_284_8;
    let mut pb = PathBuilder::new();

    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();

    pb.finish()
}

pub fn fill_round_rect(
    pixmap: &mut PixmapMut<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    color: Color,
) {
    let Some(path) = rounded_rect_path(x, y, w, h, radius) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
}

pub fn stroke_round_rect(
    pixmap: &mut PixmapMut<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    width: f32,
    color: Color,
) {
    let Some(path) = rounded_rect_path(x, y, w, h, radius) else {
        return;
    };
    stroke_path(pixmap, &path, width, color);
}

pub fn fill_rect(
    pixmap: &mut PixmapMut<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Color,
) {
    let Some(rect) = Rect::from_xywh(x, y, w, h) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = false;
    pixmap.fill_rect(rect, &paint, Transform::identity(), None);
}

pub fn stroke_path(pixmap: &mut PixmapMut<'_>, path: &Path, width: f32, color: Color) {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    pixmap.stroke_path(path, &paint, &stroke, Transform::identity(), None);
}

/// Convierte RGBA premultiplicado de `tiny-skia` a BGRA (ARGB8888 LE).
pub fn swizzle_rb(data: &mut [u8]) {
    for pixel in data.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
}

/// Igual que [`swizzle_rb`], pero solo un rectángulo horizontal por fila
/// (`x`/`w` en píxeles). Permite dañar únicamente la zona de la barra.
pub fn swizzle_rb_span(data: &mut [u8], stride: usize, x: usize, w: usize, rows: usize) {
    let len = data.len();
    for row in 0..rows {
        let start = row * stride + x * 4;
        if start >= len {
            break;
        }
        let end = (start + w * 4).min(len);
        for pixel in data[start..end].chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
    }
}
