use crate::theme_colors::{load_theme_colors, shell_settings_path, RgbColor, ThemeColors};
use loom_core::color::{contrast_ratio, relative_luminance, Rgb};
use slint::ComponentHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chrome {
    pub background: (u8, u8, u8),
    pub panel: (u8, u8, u8),
    pub toolbar: (u8, u8, u8),
    pub foreground: (u8, u8, u8),
    pub muted: (u8, u8, u8),
    pub accent: (u8, u8, u8),
    pub accent_soft: (u8, u8, u8),
    pub border: (u8, u8, u8),
    pub hover: (u8, u8, u8),
    pub urgent: (u8, u8, u8),
    pub primary_text: (u8, u8, u8),
}

fn rgb(color: Option<RgbColor>, fallback: (u8, u8, u8)) -> (u8, u8, u8) {
    color
        .map(|color| (color.r, color.g, color.b))
        .unwrap_or(fallback)
}

/// Mezcla lineal en sRGB: `amount` es la proporción del primer color.
fn mix(first: (u8, u8, u8), second: (u8, u8, u8), amount: f32) -> (u8, u8, u8) {
    let amount = amount.clamp(0.0, 1.0);
    let channel = |a: u8, b: u8| {
        (f32::from(a) * amount + f32::from(b) * (1.0 - amount))
            .round()
            .clamp(0.0, 255.0) as u8
    };
    (
        channel(first.0, second.0),
        channel(first.1, second.1),
        channel(first.2, second.2),
    )
}

pub fn from_colors(colors: &ThemeColors) -> Chrome {
    // El acento vivo manda: el color de selección es una mezcla apagada y no debe teñir los controles.
    let accent = rgb(colors.active.or(colors.selected), (126, 181, 143));
    let black = Rgb::new(0, 0, 0);
    let white = Rgb::new(255, 255, 255);
    let accent_rgb = Rgb::new(accent.0, accent.1, accent.2);
    let primary_text = if let Some(text) = colors
        .selectedtext
        .filter(|text| contrast_ratio(Rgb::new(text.r, text.g, text.b), accent_rgb) >= 4.5)
    {
        (text.r, text.g, text.b)
    } else if contrast_ratio(black, accent_rgb) >= contrast_ratio(white, accent_rgb) {
        (0, 0, 0)
    } else {
        (255, 255, 255)
    };
    Chrome {
        background: rgb(colors.background_alt, (18, 19, 24)),
        panel: rgb(colors.background.or(colors.background_alt), (24, 24, 28)),
        toolbar: rgb(colors.background.or(colors.background_alt), (24, 24, 28)),
        foreground: rgb(colors.foreground, (226, 226, 230)),
        // Mezclas derivadas del tema: evitan que los controles queden casi
        // invisibles (bordes) o demasiado ruidosos (todo en color acento).
        muted: mix(
            rgb(colors.foreground, (226, 226, 230)),
            rgb(colors.background, (24, 24, 28)),
            0.58,
        ),
        accent,
        accent_soft: mix(accent, rgb(colors.background, (24, 24, 28)), 0.30),
        border: mix(
            rgb(colors.foreground, (226, 226, 230)),
            rgb(colors.background, (24, 24, 28)),
            0.22,
        ),
        hover: mix(
            rgb(colors.foreground, (226, 226, 230)),
            rgb(colors.background, (24, 24, 28)),
            0.10,
        ),
        urgent: rgb(colors.urgent, (210, 92, 92)),
        primary_text,
    }
}

pub fn load_chrome() -> Chrome {
    from_colors(&load_theme_colors())
}

pub fn apply(ui: &crate::MainWindow, chrome: Chrome) {
    let global = ui.global::<crate::LoomTokens>();
    let color = |(r, g, b)| slint::Color::from_rgb_u8(r, g, b);
    let luminance = |(r, g, b)| relative_luminance(Rgb::new(r, g, b));
    ui.set_light_appearance(luminance(chrome.background) > luminance(chrome.foreground));
    global.set_window_bg(color(chrome.background));
    global.set_panel(color(chrome.panel));
    global.set_toolbar(color(chrome.toolbar));
    global.set_foreground(color(chrome.foreground));
    global.set_muted(color(chrome.muted));
    global.set_accent(color(chrome.accent));
    global.set_accent_soft(color(chrome.accent_soft));
    global.set_border(color(chrome.border));
    global.set_hover(color(chrome.hover));
    global.set_urgent(color(chrome.urgent));
    global.set_primary_text(color(chrome.primary_text));
}

pub fn start_watch(tx: Sender<crate::app::Action>) -> (Arc<AtomicBool>, JoinHandle<()>) {
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let handle = thread::spawn(move || {
        let mut previous = load_chrome();
        let mut stamp = theme_settings_stamp();
        if tx.send(crate::app::Action::ThemeChanged(previous)).is_err() {
            eprintln!("[loom-gui] coordinator channel closed before initial chrome snapshot");
            return;
        }
        while !thread_stop.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(500));
            if thread_stop.load(Ordering::Acquire) {
                break;
            }
            let current_stamp = theme_settings_stamp();
            if current_stamp == stamp {
                continue;
            }
            stamp = current_stamp;
            let colors = load_theme_colors();
            let current = from_colors(&colors);
            if current != previous {
                previous = current;
                if tx.send(crate::app::Action::ThemeChanged(current)).is_err() {
                    break;
                }
            }
        }
    });
    (stop, handle)
}

fn theme_settings_stamp() -> Option<(SystemTime, u64)> {
    let path = shell_settings_path()?;
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vivid_accent_wins_over_the_muted_selection_color() {
        let colors = ThemeColors {
            active: Some(RgbColor { r: 189, g: 147, b: 249 }),
            selected: Some(RgbColor { r: 107, g: 89, b: 141 }),
            ..ThemeColors::default()
        };
        assert_eq!(from_colors(&colors).accent, (189, 147, 249));
    }

    #[test]
    fn missing_theme_roles_use_the_defined_fallbacks() {
        let chrome = from_colors(&ThemeColors::default());
        assert_eq!(chrome.background, (18, 19, 24));
        assert_eq!(chrome.foreground, (226, 226, 230));
        assert_eq!(chrome.muted, (141, 141, 145));
        assert_eq!(chrome.accent, (126, 181, 143));
        assert_eq!(chrome.accent_soft, (55, 71, 63));
        assert_eq!(chrome.border, (68, 68, 72));
        assert_eq!(chrome.hover, (44, 44, 48));
        assert_eq!(chrome.urgent, (210, 92, 92));
        assert!(
            contrast_ratio(
                Rgb::new(0, 0, 0),
                Rgb::new(chrome.accent.0, chrome.accent.1, chrome.accent.2)
            ) > 4.5
        );
    }
}
