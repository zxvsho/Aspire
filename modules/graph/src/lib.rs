//! `aspire-graph` — infraestructura gráfica compartida del ecosistema Aspire.
//!
//! Contiene las piezas que cualquier app layer-shell del dotfile puede
//! reutilizar sin arrastrar lógica de un toolkit concreto:
//!
//! - [`color::Rgba`]: color RGBA de 8 bits por canal.
//! - [`draw`]: primitivas sobre `tiny-skia` (rectángulos, mezcla de glifos,
//!   swizzle RGBA→BGRA para `wl_shm::Format::Argb8888`).
//! - [`text::TextEngine`]: motor de texto con `cosmic-text`
//!   (JetBrainsMono Nerd Font, `FontSystem` y `SwashCache` persistentes).
//! - [`theme_watch::ThemeWatch`]: vigilante inotify de `~/.config/theme-engine`
//!   (aspire-core recarga los colores en vivo).
//!
//! No depende de toolkits gráficos; es independiente de la lógica de cada app.

pub mod color;
pub mod draw;
pub mod text;
pub mod theme_watch;

pub use color::Rgba;
