//! Color RGBA de 8 bits por canal, con conversión a `tiny-skia`.

/// Color RGBA opaco u translúcido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self(r, g, b, a)
    }

    pub fn color(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba8(self.0, self.1, self.2, self.3)
    }

    /// Con `alpha` en `[0, 1]` (para textos y fondos translúcidos).
    pub fn with_alpha(self, alpha: f32) -> Self {
        Self(self.0, self.1, self.2, (self.3 as f32 * alpha.clamp(0.0, 1.0)) as u8)
    }
}
