use std::sync::atomic::AtomicI32;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub fn start(
    last_action: Arc<AtomicI32>,
    rendered: mpsc::Receiver<()>,
) -> (Arc<AtomicBool>, JoinHandle<()>) {
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = Arc::clone(&stop);
    let handle = thread::spawn(move || {
        loop {
            match rendered.recv_timeout(Duration::from_millis(100)) {
                Ok(()) => break,
                Err(mpsc::RecvTimeoutError::Timeout) if !stop_thread.load(Ordering::Acquire) => {
                    continue;
                }
                Err(_) => return,
            }
        }
        let (pong_tx, pong_rx) = mpsc::channel();
        while !stop_thread.load(Ordering::Acquire) {
            let sent = Instant::now();
            let tx = pong_tx.clone();
            if slint::invoke_from_event_loop(move || {
                let _ = tx.send(());
            })
            .is_err()
            {
                break;
            }
            if matches!(
                pong_rx.recv_timeout(Duration::from_millis(50)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                eprintln!(
                    "[ui-stall] {}ms {}",
                    sent.elapsed().as_millis(),
                    action_name(last_action.load(Ordering::Acquire))
                );
                // No acumular pings si el hilo gráfico todavía no atendió el anterior.
                while !stop_thread.load(Ordering::Acquire)
                    && matches!(
                        pong_rx.recv_timeout(Duration::from_millis(100)),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    )
                {}
            }
            let remaining = Duration::from_millis(100).saturating_sub(sent.elapsed());
            thread::sleep(remaining);
        }
    });
    (stop, handle)
}

fn action_name(code: i32) -> &'static str {
    match code {
        1 => "toggle-inspector",
        10..=14 => "navigate",
        200..=215 => "select-swatch",
        300 => "wallhaven-search",
        400..=401 => "native-dialog",
        410..=499 => "local-image",
        800 => "retry-tinty",
        1000..=12300 => "adjust-slider",
        _ => "idle",
    }
}
