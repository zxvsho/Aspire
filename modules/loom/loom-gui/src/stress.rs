use crate::MainWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub struct StressDriver {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

pub fn start(ui: slint::Weak<MainWindow>) -> StressDriver {
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let gate = std::env::var_os("LOOM_STRESS_GATE").map(PathBuf::from);
    let handle = thread::spawn(move || {
        if !wait_for_gate(gate.as_deref(), &thread_stop) {
            return;
        }

        let started = Instant::now();
        let duration = Duration::from_secs(300);
        let mut sequence = 0_u64;
        let mut key_pairs = 0_u64;
        eprintln!("[stress] real Slint pointer/key events and callback driver at 50/s for 300s");
        while !thread_stop.load(Ordering::Acquire) && started.elapsed() < duration {
            let send_key = sequence.is_multiple_of(8);
            sequence = sequence.wrapping_add(1);
            let weak = ui.clone();
            if slint::invoke_from_event_loop(move || {
                if let Some(ui) = weak.upgrade() {
                    if let Err(error) = send_pointer_input(&ui, sequence) {
                        eprintln!("[stress] pointer dispatch failed: {error}");
                    }
                    if send_key {
                        if let Err(error) = send_escape_key(&ui) {
                            eprintln!("[stress] key dispatch failed: {error}");
                        }
                    }
                }
            })
            .is_err()
            {
                eprintln!("[stress] event loop closed before stress completed");
                return;
            }
            if send_key {
                key_pairs = key_pairs.wrapping_add(1);
            }
            thread::sleep(Duration::from_millis(20));
        }
        eprintln!(
            "[stress] pointer-clicks={} key-pairs={} elapsed={}ms",
            sequence,
            key_pairs,
            started.elapsed().as_millis()
        );
        let _ = slint::invoke_from_event_loop(|| {
            let _ = slint::quit_event_loop();
        });
    });
    StressDriver {
        stop,
        thread: handle,
    }
}

fn wait_for_gate(gate: Option<&std::path::Path>, stop: &AtomicBool) -> bool {
    let Some(gate) = gate else {
        return true;
    };
    eprintln!("[stress] waiting-gate={}", gate.display());
    while !stop.load(Ordering::Acquire) {
        match gate.try_exists() {
            Ok(true) => {
                eprintln!("[stress] gate-open={}", gate.display());
                return true;
            }
            Ok(false) => thread::sleep(Duration::from_millis(20)),
            Err(error) => {
                eprintln!("[stress] cannot read gate {}: {error}", gate.display());
                return false;
            }
        }
    }
    false
}

fn send_pointer_input(ui: &MainWindow, sequence: u64) -> Result<(), slint::PlatformError> {
    let window = ui.window();
    let logical = LogicalSize::from_physical(window.size(), window.scale_factor());
    let position = match sequence % 10 {
        0 => LogicalPosition::new(120.0, 22.0),
        1 => LogicalPosition::new(200.0, 22.0),
        2 => LogicalPosition::new(280.0, 22.0),
        3 => LogicalPosition::new(350.0, 22.0),
        4 => LogicalPosition::new(440.0, 22.0),
        5 => LogicalPosition::new(60.0, 95.0),
        6 => LogicalPosition::new(185.0, 95.0),
        7 => LogicalPosition::new(500.0, 300.0),
        8 => LogicalPosition::new(logical.width - 18.0, logical.height - 68.0),
        _ => LogicalPosition::new(logical.width - 210.0, logical.height - 22.0),
    };
    window.try_dispatch_event(WindowEvent::PointerMoved { position })?;
    window.try_dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    })?;
    window.try_dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    })
}

fn send_escape_key(ui: &MainWindow) -> Result<(), slint::PlatformError> {
    ui.window().try_dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    })?;
    ui.window().try_dispatch_event(WindowEvent::KeyReleased {
        text: Key::Escape.into(),
    })
}

impl StressDriver {
    pub fn stop_and_join(self) -> Result<(), io::Error> {
        self.stop.store(true, Ordering::Release);
        self.thread
            .join()
            .map_err(|_| io::Error::other("stress driver thread panicked"))
    }
}
