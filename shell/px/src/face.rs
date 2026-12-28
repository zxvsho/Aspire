// Pantallas de bloqueo e inicio de sesión: fondo bajo un velo con líneas de barrido, reloj grande con sombra y fecha.
// Compartida por la shell (lock.rs) y aspire-greet para mantener ambas pantallas coherentes.

use crate::font;
use crate::gfx::{over, Img, C, R};
use crate::theme::Theme;
use crate::time::{local_now, RU_DAY_FULL, RU_MON};
use crate::ui::{Action, Ui};

/// Imagen a pantalla completa con recorte de los bordes, sin suavizado para conservar los píxeles.
pub fn cover<A: Action>(ui: &mut Ui<A>, img: &Img, w: i32, h: i32) {
    let k = (w as f32 / img.w.max(1) as f32).max(h as f32 / img.h.max(1) as f32);
    let (dw, dh) = (
        (img.w as f32 * k).ceil() as i32,
        (img.h as f32 * k).ceil() as i32,
    );
    ui.cv
        .image_fast(img, R::new((w - dw) / 2, (h - dh) / 2, dw, dh));
}

/// Velo sobre el fondo: negro en temas oscuros y del color del fondo en temas claros. `dim` indica su
/// intensidad; `None` usa el valor de la pantalla de bloqueo.
pub fn veil(t: &Theme, dim: Option<f32>) -> C {
    let d = dim.unwrap_or(0.55).clamp(0.0, 0.95);
    if t.light {
        t.bg.alpha((d + 0.07).min(0.95))
    } else {
        C(0xff000000).alpha(d)
    }
}

/// Integra el velo en la imagen una sola vez (pantalla de inicio); después, cada fotograma solo la copia.
pub fn bake(img: &mut Img, veil: C) {
    let v = veil.premul();
    for p in img.px.iter_mut() {
        *p = over(*p, v);
    }
}

/// Aplica el velo a un recorte transparente sin rellenar sus píxeles transparentes.
pub fn bake_subject(img: &mut Img, veil: C) {
    let v = veil.premul();
    let va = v >> 24;
    let vr = (v >> 16) & 255;
    let vg = (v >> 8) & 255;
    let vb = v & 255;
    for p in &mut img.px {
        let a = *p >> 24;
        if a == 0 || va == 0 {
            continue;
        }
        let blend = |shift: u32, color: u32| {
            let source = (*p >> shift) & 255;
            (source * (255 - va) + color * a + 127) / 255
        };
        *p = a << 24 | blend(16, vr) << 16 | blend(8, vg) << 8 | blend(0, vb);
    }
}

/// Dibuja el fondo, el velo y las líneas de barrido; en la pantalla de bloqueo el velo se aplica en cada fotograma.
pub fn backdrop<A: Action>(ui: &mut Ui<A>, wall: Option<&Img>, w: i32, h: i32) {
    let v = veil(&ui.t, None);
    backdrop_with(ui, wall, w, h, v, false);
}

/// Igual que `backdrop`; `baked` indica que `bake` ya integró el velo en la imagen. Si no hay imagen, usa el fondo del tema bajo el velo.
pub fn backdrop_with<A: Action>(
    ui: &mut Ui<A>,
    wall: Option<&Img>,
    w: i32,
    h: i32,
    veil: C,
    baked: bool,
) {
    let t = ui.t;
    match wall {
        Some(img) => {
            cover(ui, img, w, h);
            if !baked {
                ui.cv.fill(R::new(0, 0, w, h), veil);
            }
        }
        None => ui.cv.clear(C(over(t.bg.premul(), veil.premul()))),
    }
    let line = if t.light {
        t.text.alpha(0.07)
    } else {
        C(0xff000000).alpha(0.18)
    };
    for y in (0..h).step_by(4) {
        ui.cv.fill(R::new(0, y, w, 1), line);
    }
}

fn clock_time(hour: u32, min: u32) -> String {
    let hour = hour % 24;
    let twelve_hour = match hour % 12 {
        0 => 12,
        value => value,
    };
    format!(
        "{twelve_hour:02}:{min:02} {}",
        if hour < 12 { "AM" } else { "PM" }
    )
}

/// Dibuja el reloj grande y la fecha, centrados un poco por encima de la mitad; devuelve el borde inferior de la fecha.
pub fn clock<A: Action>(ui: &mut Ui<A>, w: i32, h: i32) -> i32 {
    let t = ui.t;
    let tm = local_now();
    let big = font::px(128);
    let s = clock_time(tm.hour, tm.min);
    let cw = ui.w(big, &s);
    let cy = h / 2 - 150;
    // Sombra desplazada 4 px, igual que en los paneles.
    ui.text(big, (w - cw) / 2 + 4, cy + 4, &s, t.blood.fade(0.8));
    ui.text(big, (w - cw) / 2, cy, &s, t.text);
    let (day, mon) = (
        (ui.tr)(RU_DAY_FULL[tm.wday as usize % 7]),
        (ui.tr)(RU_MON[(tm.mon as usize).clamp(1, 12) - 1]),
    );
    let date = crate::i18n::long_date(day, tm.day, (tm.mon as usize).clamp(1, 12) - 1, mon);
    let dy = cy + ui.f.line(big) + 6;
    ui.text_center(font::PX24, R::new(0, dy, w, 30), &date, t.text_dim);
    dy + 30
}

/// Compatibilidad con llamadas externas del greeter antiguo; ya no se dibuja la marca.
pub fn kanji<A: Action>(_ui: &mut Ui<A>, _w: i32, _h: i32) {}

#[cfg(test)]
mod tests {
    use super::{bake_subject, clock_time};
    use crate::gfx::{C, Img};

    #[test]
    fn lock_clock_uses_twelve_hour_time() {
        assert_eq!(clock_time(0, 7), "12:07 AM");
        assert_eq!(clock_time(12, 5), "12:05 PM");
        assert_eq!(clock_time(13, 2), "01:02 PM");
        assert_eq!(clock_time(23, 59), "11:59 PM");
    }

    #[test]
    fn subject_veil_preserves_transparency_and_alpha() {
        let mut img = Img { w: 2, h: 1, px: vec![0, 0x8080_0000] };
        bake_subject(&mut img, C(0x8000_0000));
        assert_eq!(img.px[0], 0);
        assert_eq!(img.px[1], 0x8040_0000);
    }
}
