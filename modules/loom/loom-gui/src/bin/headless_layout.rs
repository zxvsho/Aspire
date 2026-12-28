use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PlatformError, WindowAdapter};
use slint::{ModelRc, PhysicalSize, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::io::Write;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

#[path = "../theme_colors.rs"]
mod theme_colors;

slint::include_modules!();

struct HeadlessPlatform {
    window: Rc<MinimalSoftwareWindow>,
}

impl Platform for HeadlessPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output_dir = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("loom-gui-headless"));
    std::fs::create_dir_all(&output_dir)?;

    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(HeadlessPlatform {
        window: window.clone(),
    }))?;

    let started = Instant::now();
    let ui = MainWindow::new()?;
    set_headless_fixture(&ui);
    ui.set_inspector_open(true);
    let mut time_to_first_render_us = None;

    for (width, height) in [
        (640, 480),
        (834, 1018),
        (1100, 700),
        (1299, 700),
        (1300, 700),
        (1680, 1000),
    ] {
        window.set_size(PhysicalSize::new(width, height));
        slint::platform::update_timers_and_animations();

        let output_size = window.size();
        assert_eq!(
            (output_size.width, output_size.height),
            (width, height),
            "software renderer output size did not match the requested size"
        );
        assert_eq!(ui.get_window_width().round() as u32, width);
        assert_eq!(ui.get_window_height().round() as u32, height);
        assert_eq!(ui.get_body_height().round() as u32, height - 92);
        assert_eq!(ui.get_top_bar_height().round() as u32, 44);
        assert_eq!(ui.get_footer_bar_height().round() as u32, 48);
        assert!(
            ui.get_footer_menu_right() <= width as f32 - 8.0,
            "el menú Aplicar se sale de la ventana a {width}×{height}"
        );
        assert_eq!(ui.get_inspector_overlay(), width < 1300);
        assert_eq!(ui.get_inspector_docked(), width >= 1300);
        assert_eq!(ui.get_sidebar_scroll_y(), 0.0);
        assert_eq!(ui.get_center_scroll_y(), 0.0);
        assert_eq!(ui.get_inspector_scroll_y(), 0.0);

        let mut pixels = SharedPixelBuffer::<Rgb8Pixel>::new(width, height);
        let render_started = Instant::now();
        let rendered = window.draw_if_needed(|renderer| {
            renderer.render(pixels.make_mut_slice(), width as usize);
        });
        assert!(rendered, "software renderer did not produce a frame");
        let render_time_us = render_started.elapsed().as_micros();
        if time_to_first_render_us.is_none() {
            time_to_first_render_us = Some(started.elapsed().as_micros());
        }

        assert_global_bands(pixels.as_bytes(), width, height)?;
        let png_path = output_dir.join(format!("loom-{width}x{height}.png"));
        encode_png(pixels.as_bytes(), width, height, &png_path)?;
        eprintln!(
            "[headless] size={width}x{height} output={}x{} body={} top={} footer={} overlay={} docked={} dock-width={} scroll={}/{}/{} render={}us png={}",
            output_size.width,
            output_size.height,
            ui.get_body_height(),
            ui.get_top_bar_height(),
            ui.get_footer_bar_height(),
            ui.get_inspector_overlay(),
            ui.get_inspector_docked(),
            if ui.get_inspector_docked() { 290 } else { 0 },
            ui.get_sidebar_scroll_y(),
            ui.get_center_scroll_y(),
            ui.get_inspector_scroll_y(),
            render_time_us,
            png_path.display()
        );
        if width == 1100 {
            let Some(time_to_first_render_us) = time_to_first_render_us else {
                return Err("first rendered frame was not measured".into());
            };
            eprintln!("[headless] time-to-first-render={time_to_first_render_us}us");
        }
    }
    Ok(())
}

fn set_headless_fixture(ui: &MainWindow) {
    let tokens = ui.global::<LoomTokens>();
    let theme = theme_colors::load_theme_colors();
    let rgb = |value: Option<theme_colors::RgbColor>, fallback: (u8, u8, u8)| {
        value
            .map(|value| (value.r, value.g, value.b))
            .unwrap_or(fallback)
    };
    let color = |value: (u8, u8, u8)| slint::Color::from_rgb_u8(value.0, value.1, value.2);
    let background = rgb(theme.background_alt, (24, 24, 28));
    let panel = rgb(theme.background, (24, 24, 28));
    let foreground = rgb(theme.foreground, (226, 226, 230));
    let muted = (128, 128, 136);
    let accent = rgb(theme.active, (126, 181, 143));
    let border = rgb(theme.selected, (74, 76, 84));
    let urgent = rgb(theme.urgent, (210, 92, 92));
    let black = loom_core::color::Rgb::new(0, 0, 0);
    let white = loom_core::color::Rgb::new(255, 255, 255);
    let accent_rgb = loom_core::color::Rgb::new(accent.0, accent.1, accent.2);
    let primary_text = theme
        .selectedtext
        .filter(|text| {
            loom_core::color::contrast_ratio(
                loom_core::color::Rgb::new(text.r, text.g, text.b),
                accent_rgb,
            ) >= 4.5
        })
        .map(|text| (text.r, text.g, text.b))
        .unwrap_or_else(|| {
            if loom_core::color::contrast_ratio(black, accent_rgb)
                >= loom_core::color::contrast_ratio(white, accent_rgb)
            {
                (0, 0, 0)
            } else {
                (255, 255, 255)
            }
        });
    tokens.set_window_bg(color(background));
    tokens.set_panel(color(panel));
    tokens.set_toolbar(color(panel));
    tokens.set_foreground(color(foreground));
    tokens.set_muted(color(muted));
    tokens.set_accent(color(accent));
    tokens.set_border(color(border));
    tokens.set_urgent(color(urgent));
    tokens.set_primary_text(color(primary_text));

    let palette = [
        (0x1e, 0x1e, 0x2e),
        (0x18, 0x18, 0x25),
        (0x31, 0x32, 0x44),
        (0x45, 0x47, 0x5a),
        (0xba, 0xc2, 0xde),
        (0xcd, 0xd6, 0xf4),
        (0xf5, 0xe0, 0xdc),
        (0xb4, 0xbe, 0xfe),
        (0xf3, 0x8b, 0xa8),
        (0xfa, 0xb3, 0x87),
        (0xf9, 0xe2, 0xaf),
        (0xa6, 0xe3, 0xa1),
        (0x94, 0xe2, 0xd5),
        (0x89, 0xb4, 0xfa),
        (0xcb, 0xa6, 0xf7),
        (0xf2, 0xcd, 0xcd),
        (0x15, 0x15, 0x20),
        (0x0f, 0x0f, 0x18),
        (0xff, 0xaa, 0xba),
        (0xff, 0xeb, 0xc0),
        (0xbd, 0xf0, 0xb8),
        (0xb2, 0xef, 0xeb),
        (0xaa, 0xca, 0xff),
        (0xe2, 0xc5, 0xff),
    ]
    .map(|(r, g, b)| loom_core::color::Rgb::new(r, g, b));
    let background = palette[0];
    ui.set_slot_names(model(
        loom_core::scheme::BASE24_SLOTS.map(Into::into).to_vec(),
    ));
    let text = palette[5];
    ui.set_selected_hex(palette[0].css_hex().into());
    ui.set_contrast_background(
        format!(
            "{:.1}:1",
            loom_core::color::contrast_ratio(palette[0], background)
        )
        .into(),
    );
    ui.set_contrast_foreground(
        format!(
            "{:.1}:1",
            loom_core::color::contrast_ratio(palette[0], text)
        )
        .into(),
    );
    ui.set_selected_channels("RGB 30 30 46 · HSL 240° 21% 15% · OKLCH".into());
    ui.set_palette_colors(model(
        palette
            .map(|value| color((value.r, value.g, value.b)))
            .to_vec(),
    ));
    ui.set_palette_hex(model(palette.map(|value| value.css_hex().into()).to_vec()));
    ui.set_palette_badges(model(
        palette
            .map(|value| {
                let contrast = loom_core::color::contrast_ratio(value, background);
                if contrast >= 7.0 {
                    "AAA".into()
                } else if contrast >= 4.5 {
                    "AA".into()
                } else {
                    "FAIL".into()
                }
            })
            .to_vec(),
    ));
    ui.set_palette_text_colors(model(
        palette
            .map(|value| {
                let black = loom_core::color::contrast_ratio(value, black);
                let white = loom_core::color::contrast_ratio(value, white);
                color(if black >= white {
                    (0, 0, 0)
                } else {
                    (255, 255, 255)
                })
            })
            .to_vec(),
    ));
    ui.set_theme_items(model(vec![
        "base16 · Gruvbox Dark".into(),
        "base24 · Catppuccin Mocha".into(),
    ]));
    ui.set_local_items(model(vec![
        "wallhaven-o5zo2l_3840x2160.png".into(),
        "arch-peace.png".into(),
    ]));
    ui.set_wallhaven_items(model(vec![
        "Wallpaper 01 · 3840 × 2160".into(),
        "Wallpaper 02 · 2560 × 1440".into(),
        "Wallpaper 03 · 1920 × 1080".into(),
    ]));
    ui.set_favorite_themes(model(vec!["base16-aspire".into()]));
    ui.set_favorite_wallpapers(model(vec!["arch-peace.png".into()]));
    ui.set_local_folder("~/Imágenes/Fondos".into());
    ui.set_app_version(env!("CARGO_PKG_VERSION").into());
    ui.set_status_text("Listo".into());
    ui.set_loading(false);
    ui.set_current_view(0);
}

fn model<T: Clone + 'static>(values: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(values))
}

fn assert_global_bands(
    pixels: &[u8],
    width: u32,
    height: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    let pixel_at = |x: u32, y: u32| -> Result<[u8; 3], Box<dyn std::error::Error>> {
        let offset = ((y * width + x) * 3) as usize;
        let rgba = pixels
            .get(offset..offset + 3)
            .ok_or("rendered output is shorter than its reported size")?;
        Ok([rgba[0], rgba[1], rgba[2]])
    };

    let top_fill = pixel_at(4, 3)?;
    let footer_fill = pixel_at(4, height - 46)?;
    assert_eq!(top_fill, footer_fill, "footer is not globally themed");

    let top_border = pixel_at(4, 43)?;
    let footer_border = pixel_at(4, height - 48)?;
    assert_eq!(top_border, footer_border, "footer border band mismatch");
    Ok(())
}

fn encode_png(
    rgba: &[u8],
    width: u32,
    height: u32,
    output: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut child = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgb24",
            "-video_size",
            &format!("{width}x{height}"),
            "-i",
            "pipe:0",
            "-frames:v",
            "1",
        ])
        .arg(output)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("ffmpeg stdin was not available")?
        .write_all(rgba)?;

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                return Err(format!("ffmpeg exited with {status}").into());
            }
            return Ok(());
        }
        if Instant::now() >= deadline {
            child.kill()?;
            let _ = child.wait();
            return Err("ffmpeg exceeded the five-second PNG encoding timeout".into());
        }
        thread::sleep(Duration::from_millis(10));
    }
}
