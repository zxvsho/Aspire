// Estilo de dibujo: define las diferencias entre paneles y botones además de los colores. El lienzo (`gfx.rs`) lo consulta aquí,
// así que el código de las aplicaciones es común a todos los estilos: usa `pxbox` y `notched`, y el estilo decide esquinas, sombras e iconos.
// PIXEL es el aspecto Aspire (biseles, sombra sólida y mapas de bits en cuadrícula); PLAIN es neutro y se adapta a otros temas.
// `look.rs` determina cuál se usa a partir de ~/.config/aspire-shell/style.json.

use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corners {
    /// Esquinas recortadas en una celda.
    Notch,
    /// Esquinas redondeadas con suavizado.
    Round,
    /// Esquinas rectas.
    Square,
}

impl Corners {
    pub fn from_id(s: &str) -> Option<Corners> {
        match s {
            "notch" => Some(Corners::Notch),
            "round" => Some(Corners::Round),
            "square" => Some(Corners::Square),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shadow {
    /// Sombra sólida desplazada hacia abajo y a la derecha.
    Hard,
    /// Sombra difuminada alrededor del panel.
    Soft,
    Off,
}

impl Shadow {
    pub fn from_id(s: &str) -> Option<Shadow> {
        match s {
            "hard" => Some(Shadow::Hard),
            "soft" => Some(Shadow::Soft),
            "none" | "off" => Some(Shadow::Off),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    pub corners: Corners,
    /// Radio de las esquinas del panel, en píxeles (solo para `Round`).
    pub radius: u8,
    pub shadow: Shadow,
    /// Bordes claros y oscuros en los botones.
    pub bevel: bool,
    /// Barras de nivel formadas por celdas individuales; de lo contrario, una franja continua.
    pub cells: bool,
    /// Iconos 7×7 redondeados y suavizados, que se amplían en HiDPI sin bordes dentados.
    pub smooth: bool,
}

impl Style {
    pub const PIXEL: Style = Style {
        corners: Corners::Notch,
        radius: 0,
        shadow: Shadow::Hard,
        bevel: true,
        cells: true,
        smooth: false,
    };
    pub const PLAIN: Style = Style {
        corners: Corners::Round,
        radius: 8,
        shadow: Shadow::Soft,
        bevel: false,
        cells: false,
        smooth: true,
    };

    fn pack(self) -> u32 {
        let c = match self.corners {
            Corners::Notch => 0,
            Corners::Round => 1,
            Corners::Square => 2,
        };
        let s = match self.shadow {
            Shadow::Hard => 0,
            Shadow::Soft => 1,
            Shadow::Off => 2,
        };
        c | s << 2
            | (self.bevel as u32) << 4
            | (self.cells as u32) << 5
            | (self.smooth as u32) << 6
            | (self.radius as u32) << 8
    }

    fn unpack(v: u32) -> Style {
        Style {
            corners: match v & 3 {
                1 => Corners::Round,
                2 => Corners::Square,
                _ => Corners::Notch,
            },
            shadow: match v >> 2 & 3 {
                1 => Shadow::Soft,
                2 => Shadow::Off,
                _ => Shadow::Hard,
            },
            bevel: v >> 4 & 1 == 1,
            cells: v >> 5 & 1 == 1,
            smooth: v >> 6 & 1 == 1,
            radius: (v >> 8 & 255) as u8,
        }
    }
}

// Antes de la primera llamada a `set`, las capturas y pruebas que no leen ajustes dibujan con el estilo PIXEL de Aspire
// (`bevel | cells`: bits 4 y 5).
static STYLE: AtomicU32 = AtomicU32::new(0x30);

/// Establece el estilo de todos los lienzos nuevos del proceso; igual que el tema, es único para cada proceso.
pub fn set(s: Style) {
    STYLE.store(s.pack(), Ordering::Relaxed);
}

pub fn current() -> Style {
    Style::unpack(STYLE.load(Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_is_lossless_and_the_static_starts_as_pixel() {
        assert_eq!(Style::PIXEL.pack(), 0x30);
        for s in [
            Style::PIXEL,
            Style::PLAIN,
            Style {
                corners: Corners::Square,
                radius: 255,
                shadow: Shadow::Off,
                bevel: true,
                cells: false,
                smooth: true,
            },
        ] {
            assert_eq!(Style::unpack(s.pack()), s);
        }
    }
}
