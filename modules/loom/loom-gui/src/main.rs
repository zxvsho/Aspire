mod app;
mod catalog;
mod stress;
mod theme;
mod thumbnail;
mod watchdog;

use slint::ComponentHandle;
use std::{cell::Cell, rc::Rc, time::Duration};

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let startup = std::time::Instant::now();
    slint::BackendSelector::new().select()?;
    slint::set_xdg_app_id("loom")?;
    let ui = MainWindow::new()?;
    ui.window().set_size(slint::LogicalSize::new(1300.0, 800.0));
    ui.set_app_version(env!("CARGO_PKG_VERSION").into());
    theme::apply(&ui, theme::load_chrome());
    let fallback_reveal = prepare_window(&ui);

    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    let initial_window = ui.as_weak();
    ui.on_ui_ready(move || {
        eprintln!("[ui-ready] {}ms", startup.elapsed().as_millis());
        let _ = ready_tx.send(());
        if fallback_reveal {
            reveal_after_configure(initial_window.clone());
        }
    });

    let (action_tx, action_rx) = std::sync::mpsc::channel();
    let last_action = std::sync::Arc::new(std::sync::atomic::AtomicI32::new(0));
    let callback_count = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let callback_max_ns = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let callback_slow_count = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let coordinator = app::spawn_coordinator(
        ui.as_weak(),
        action_rx,
        action_tx.clone(),
        last_action.clone(),
    );
    let (stop_theme_watch, theme_watch) = theme::start_watch(action_tx.clone());
    let (stop_watchdog, watchdog) = watchdog::start(last_action, ready_rx);

    ui.on_ui_action({
        let action_tx = action_tx.clone();
        let callback_count = callback_count.clone();
        let callback_max_ns = callback_max_ns.clone();
        let callback_slow_count = callback_slow_count.clone();
        move |code| {
            let started = std::time::Instant::now();
            if action_tx.send(app::Action::Ui(code)).is_err() {
                eprintln!("[loom-gui] coordinator channel closed");
            }
            let elapsed = started.elapsed();
            let elapsed_ns = elapsed.as_nanos().min(u128::from(u64::MAX)) as u64;
            callback_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            callback_max_ns.fetch_max(elapsed_ns, std::sync::atomic::Ordering::Relaxed);
            if elapsed > std::time::Duration::from_millis(16) {
                callback_slow_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                eprintln!("[cb-slow] ui-action {}us", elapsed.as_micros());
            }
        }
    });

    ui.on_search_changed({
        let action_tx = action_tx.clone();
        move |query| {
            if action_tx
                .send(app::Action::Search(query.to_string()))
                .is_err()
            {
                eprintln!("[loom-gui] coordinator channel closed");
            }
        }
    });

    ui.on_hex_edited({
        let action_tx = action_tx.clone();
        move |hex| {
            if action_tx
                .send(app::Action::HexEdit(hex.to_string()))
                .is_err()
            {
                eprintln!("[loom-gui] coordinator channel closed");
            }
        }
    });

    ui.on_save_theme({
        let tx = action_tx.clone();
        move |name| {
            let _ = tx.send(app::Action::Save(name.into()));
        }
    });
    ui.on_channel_edited({
        let tx = action_tx.clone();
        move |channel, value| {
            let _ = tx.send(app::Action::Channel(channel as usize, value));
        }
    });
    ui.on_select_local({
        let tx = action_tx.clone();
        move |index| {
            let _ = tx.send(app::Action::SelectLocal(index as usize));
        }
    });
    ui.on_select_theme({
        let tx = action_tx.clone();
        move |index| {
            let _ = tx.send(app::Action::SelectTheme(index as usize));
        }
    });
    ui.on_favorite({
        let tx = action_tx.clone();
        move |theme, index, toggle| {
            let _ = tx.send(app::Action::Favorite(theme, index as usize, toggle));
        }
    });
    ui.on_template_override({
        let tx = action_tx.clone();
        move |template, index, reset| {
            let _ = tx.send(app::Action::TemplateOverride(
                template.into(),
                index as usize,
                reset,
            ));
        }
    });
    ui.on_desktop_color({
        let tx = action_tx.clone();
        move |index, text, reset| {
            let _ = tx.send(app::Action::DesktopColor(
                index as usize,
                text.into(),
                reset,
            ));
        }
    });
    ui.on_custom_target({
        let tx = action_tx.clone();
        move |target, enabled| {
            let _ = tx.send(app::Action::CustomTarget(target.into(), enabled));
        }
    });
    let stress = (std::env::var_os("LOOM_STRESS").as_deref() == Some(std::ffi::OsStr::new("1")))
        .then(|| stress::start(ui.as_weak()));

    let result = ui.run();
    if let Some(stress) = stress {
        stress.stop_and_join()?;
    }
    eprintln!(
        "[cb-summary] count={} max={}us slow={}",
        callback_count.load(std::sync::atomic::Ordering::Relaxed),
        callback_max_ns.load(std::sync::atomic::Ordering::Relaxed) / 1000,
        callback_slow_count.load(std::sync::atomic::Ordering::Relaxed)
    );
    let _ = action_tx.send(app::Action::Shutdown);
    stop_theme_watch.store(true, std::sync::atomic::Ordering::Release);
    stop_watchdog.store(true, std::sync::atomic::Ordering::Release);
    coordinator
        .join()
        .map_err(|_| std::io::Error::other("coordinator thread panicked"))?;
    watchdog
        .join()
        .map_err(|_| std::io::Error::other("watchdog thread panicked"))?;
    theme_watch
        .join()
        .map_err(|_| std::io::Error::other("theme watcher thread panicked"))?;
    if result.is_err() {
        return Err(Box::new(std::io::Error::other("Slint event loop failed")));
    }
    Ok(())
}

fn prepare_window(ui: &MainWindow) -> bool {
    let mango = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|value| {
        value
            .split(':')
            .any(|name| name.eq_ignore_ascii_case("mango"))
    });
    if !mango || std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return false;
    }

    // Mango tiles the surface after its first buffer. Keep that buffer
    // transparent, then reveal the contents once the tiled size arrives.
    ui.set_content_visible(false);
    let first_frame = Rc::new(Cell::new(false));
    let window = ui.as_weak();
    ui.on_geometry_changed({
        let first_frame = first_frame.clone();
        let window = window.clone();
        move || {
            if first_frame.get() {
                if let Some(ui) = window.upgrade() {
                    ui.set_content_visible(true);
                }
            }
        }
    });
    ui.window()
        .set_rendering_notifier(move |state, _| {
            if matches!(state, slint::RenderingState::AfterRendering) && !first_frame.replace(true)
            {
                let window = window.clone();
                // A floating window may receive no second configure.
                let _ = slint::invoke_from_event_loop(move || reveal_after_configure(window));
            }
        })
        .is_err()
}

fn reveal_after_configure(window: slint::Weak<MainWindow>) {
    slint::Timer::single_shot(Duration::from_millis(120), move || {
        if let Some(ui) = window.upgrade() {
            ui.set_content_visible(true);
        }
    });
}
