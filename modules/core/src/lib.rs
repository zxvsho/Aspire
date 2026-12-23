//! `aspire-core`: núcleo compartido de las aplicaciones `aspire-*` del dotfile.
//!
//! Contiene la lógica que **no** depende de ningún toolkit de GUI:
//!
//! - [`theme_engine`]: motor de color Tinty-only. Loom es dueño de la paleta;
//!   Aspire BG puede volver a aplicarla al cambiar fondos.
//! - [`colors`]: lectura de la paleta canónica desde
//!   `~/.config/theme-engine/current/colors.rasi`, con compatibilidad
//!   para el archivo previo en la raíz.
//! - [`color_settings`] y [`editor_targets`]: ajustes de color y destinos
//!   configurables para editores.
//!
//! Reglas del crate:
//! - Cero dependencias de GTK/gdk: debe compilar rápido y ser usable
//!   desde scripts o binarios sin GUI.
//! - La paleta canónica y los slots ANSI viven aquí; ninguna app los
//!   duplica.

pub mod color_settings;
pub mod colors;
pub mod editor_targets;
pub mod favnyr_theme;
pub mod fonts;
pub mod icons;
pub mod mango_config;
mod native_colors;
pub mod reload;
pub mod state;
pub mod targets;
pub mod theme_engine;
pub mod themes;
pub mod transaction;
pub mod wallpaper;
