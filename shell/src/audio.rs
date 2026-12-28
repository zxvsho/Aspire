// Audio mediante la capa compatible con PulseAudio de PipeWire: `pactl subscribe` notifica cambios y `pactl -f json`
// devuelve dispositivos, volúmenes y flujos de aplicaciones. El ecualizador es propio: parec captura el audio
// del monitor de salida y la FFT lo divide en bandas. Solo captura audio mientras alguien ve el ecualizador.

use crate::app::Msg;
use calloop::channel::Sender;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::OnceLock;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Dev {
    pub idx: u32,
    pub name: String,
    pub desc: String,
    pub vol: f64,
    pub muted: bool,
    /// Conectores disponibles de la tarjeta (altavoces, auriculares) y el seleccionado.
    pub ports: Vec<Port>,
    pub port: String,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Port {
    pub name: String,
    pub desc: String,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Stream {
    pub idx: u32,
    pub sink: u32,
    pub app: String,
    pub title: String,
    pub icon: String,
    pub vol: f64,
    pub muted: bool,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct AudioState {
    pub ready: bool,
    pub volume: f64,
    pub muted: bool,
    pub sink: String,
    pub sinks: Vec<Dev>,
    pub source: String,
    pub sources: Vec<Dev>,
    pub mic: f64,
    pub mic_muted: bool,
    pub streams: Vec<Stream>,
}

/// Fuerza el locale C para analizar la salida de pactl: sus palabras (eventos subscribe y «not available») y números
/// (ru_RU usa «0,000000», que invalida JSON) deben ser constantes. Así se evitan errores como el evento alemán «Ereignis ändern auf Ziel» (#41).
/// Los nombres de dispositivos y conectores los proporciona el servidor de audio y conservan su idioma. LC_ALL también controla
/// LC_NUMERIC y LC_MESSAGES, por eso su valor se traslada a LANG; con LC_MESSAGES=C gettext ya ignora LANGUAGE, pero también se elimina.
fn pactl() -> Command {
    let mut c = Command::new("pactl");
    if let Ok(all) = std::env::var("LC_ALL") {
        c.env_remove("LC_ALL").env("LANG", all);
    }
    c.env("LC_NUMERIC", "C").env("LC_MESSAGES", "C").env_remove("LANGUAGE");
    c
}

fn pactl_json(args: &[&str]) -> Value {
    let o = pactl().arg("-f").arg("json").args(args).output();
    o.ok().and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or(Value::Null)
}

fn vol_of(v: &Value) -> f64 {
    let Some(m) = v["volume"].as_object() else { return 0.0 };
    let vals: Vec<f64> = m.values().filter_map(|c| c["value"].as_f64()).collect();
    if vals.is_empty() {
        0.0
    } else {
        vals.iter().sum::<f64>() / vals.len() as f64 / 65536.0
    }
}

fn dev(v: &Value) -> Dev {
    Dev {
        idx: v["index"].as_u64().unwrap_or(0) as u32,
        name: v["name"].as_str().unwrap_or("").into(),
        desc: v["description"].as_str().unwrap_or("").into(),
        vol: vol_of(v),
        muted: v["mute"].as_bool().unwrap_or(false),
        ports: ports(v),
        port: v["active_port"].as_str().unwrap_or("").into(),
    }
}

/// Filtra los conectores con estado «not available» (por ejemplo, auriculares desconectados). Solo permite elegir si hay
/// dos o más; conserva el seleccionado aunque deje de estar disponible.
fn ports(v: &Value) -> Vec<Port> {
    let on = v["active_port"].as_str().unwrap_or("");
    let Some(a) = v["ports"].as_array() else { return vec![] };
    a.iter()
        .filter_map(|p| {
            let name = p["name"].as_str().filter(|n| !n.is_empty())?;
            if name != on && p["availability"].as_str() == Some("not available") {
                return None;
            }
            let desc = p["description"].as_str().filter(|d| !d.is_empty() && *d != "(null)").unwrap_or(name);
            Some(Port { name: name.into(), desc: desc.into() })
        })
        .collect()
}

/// Etiqueta del dispositivo: nombre personalizado de Ajustes (audioNames) o descripción de PipeWire.
pub fn label(set: &crate::config::Settings, d: &Dev) -> String {
    set.audio_names.get(&d.name).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| d.desc.clone())
}

fn defaults() -> (String, String) {
    let info = pactl_json(&["info"]);
    (info["default_sink_name"].as_str().unwrap_or("").to_string(), info["default_source_name"].as_str().unwrap_or("").to_string())
}
fn sinks() -> Vec<Dev> {
    pactl_json(&["list", "sinks"]).as_array().map(|a| a.iter().map(dev).collect()).unwrap_or_default()
}
fn sources() -> Vec<Dev> {
    pactl_json(&["list", "sources"]).as_array().map(|a| a.iter().map(dev).filter(|d| !d.name.ends_with(".monitor")).collect()).unwrap_or_default()
}
fn streams() -> Vec<Stream> {
    pactl_json(&["list", "sink-inputs"])
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    let p = &x["properties"];
                    Stream {
                        idx: x["index"].as_u64().unwrap_or(0) as u32,
                        sink: x["sink"].as_u64().unwrap_or(0) as u32,
                        app: p["application.name"].as_str().or(p["application.process.binary"].as_str()).unwrap_or("?").into(),
                        title: p["media.name"].as_str().unwrap_or("").into(),
                        icon: p["application.icon_name"].as_str().or(p["application.process.binary"].as_str()).unwrap_or("").into(),
                        vol: vol_of(x),
                        muted: x["mute"].as_bool().unwrap_or(false),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Tipos de cambios detectados en `pactl subscribe`; solo se vuelven a consultar esos datos.
const SINK: u8 = 1;
const SOURCE: u8 = 2;
const STREAM: u8 = 4;
const SERVER: u8 = 8;
const ALL: u8 = SINK | SOURCE | STREAM | SERVER;
/// Flujos de grabación de aplicaciones (source-output): solo para el indicador del micrófono y mientras esté en la barra.
const REC: u8 = 16;

/// Indica si el indicador de micrófono (privacy.rs) está en la barra; en ese caso el hilo de audio también vigila las grabaciones de aplicaciones.
pub static WANT_REC: AtomicBool = AtomicBool::new(false);

/// Interpreta «Event 'change' on sink-input #12» para determinar qué consultar. No se necesitan listas de clientes ni módulos;
/// los flujos de grabación solo se consultan si está activo el indicador de micrófono, evitando ejecuciones innecesarias de pactl.
fn facility(l: &str) -> u8 {
    match l.split(" on ").nth(1).and_then(|r| r.split_whitespace().next()) {
        Some("source-output") if WANT_REC.load(Ordering::Relaxed) => REC,
        Some("sink") => SINK,
        Some("source") => SOURCE,
        Some("sink-input") => STREAM,
        Some("server") | Some("card") => SERVER,
        _ => 0,
    }
}

/// Actualiza los campos marcados y conserva el resto del estado anterior.
fn refresh(mut a: AudioState, what: u8) -> AudioState {
    if what & SERVER != 0 {
        (a.sink, a.source) = defaults();
    }
    if what & (SINK | SERVER) != 0 {
        a.sinks = sinks();
    }
    if what & (SOURCE | SERVER) != 0 {
        a.sources = sources();
    }
    if what & STREAM != 0 {
        a.streams = streams();
    }
    let d = a.sinks.iter().find(|s| s.name == a.sink).cloned().unwrap_or_default();
    let m = a.sources.iter().find(|s| s.name == a.source).cloned().unwrap_or_default();
    // La interfaz maneja 0–100 % gráficamente, pero el 100 % de PipeWire es ganancia unidad (0 dB):
    // la escala 0–1 del shell se mapea a 0–200 % de PipeWire para bocinas y audífonos.
    (a.volume, a.muted, a.mic, a.mic_muted, a.ready) = ((d.vol / VOLUME_MAX).min(1.0), d.muted, m.vol, m.muted, true);
    a
}

pub fn query() -> AudioState {
    refresh(AudioState::default(), ALL)
}

/// Devuelve qué aplicaciones están grabando actualmente el micrófono: excluye monitores de audio (el ecualizador de la shell y cava
/// escuchan la salida, no el micrófono), flujos pausados y medidores de nivel como pavucontrol. Devuelve los nombres de las aplicaciones.
pub fn recorders() -> Vec<String> {
    let short = pactl().args(["list", "short", "sources"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let monitors: Vec<u64> = short.lines().filter_map(|l| {
        let mut f = l.split('\t');
        let i = f.next()?.parse().ok()?;
        f.next()?.ends_with(".monitor").then_some(i)
    }).collect();
    let mut out: Vec<String> = vec![];
    for x in pactl_json(&["list", "source-outputs"]).as_array().into_iter().flatten() {
        let p = &x["properties"];
        if x["source"].as_u64().is_some_and(|s| monitors.contains(&s)) || x["corked"].as_bool() == Some(true) || p["media.name"].as_str() == Some("Peak detect") {
            continue;
        }
        let name: String = p["application.name"].as_str().or(p["application.process.binary"].as_str()).unwrap_or("?").into();
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// El indicador del micrófono acaba de aparecer en la barra; consulta de inmediato en vez de esperar un evento.
pub fn recorders_now(tx: Sender<Msg>) {
    let _ = std::thread::Builder::new().name("mic".into()).spawn(move || {
        let _ = tx.send(Msg::Mic(recorders()));
    });
}

static SET: OnceLock<mpsc::Sender<Vec<String>>> = OnceLock::new();

/// Envía los comandos pactl en orden y combina comandos consecutivos idénticos del control deslizante.
fn run_pactl(args: Vec<String>) {
    if let Some(tx) = SET.get() {
        let _ = tx.send(args);
    }
}

/// Máximo de la escala del shell: 1.0 (la posición del deslizador 0–100 %) = 200 % de PipeWire.
pub const VOLUME_MAX: f64 = 2.0;

/// Porcentaje que se muestra: el real de PipeWire, no la posición 0–1 del deslizador.
pub fn pct(v: f64) -> i32 {
    (v.clamp(0.0, 1.0) * 100.0 * VOLUME_MAX).round() as i32
}

pub fn set_volume(v: f64) {
    run_pactl(vec!["set-sink-volume".into(), "@DEFAULT_SINK@".into(), format!("{}%", pct(v))]);
}
pub fn step_volume(d: i32) {
    // Paso del 5 % real (la rueda, el centro de control y las teclas de Mango mueven lo mismo).
    let next = (query().volume + f64::from(d) * 0.05 / VOLUME_MAX).clamp(0.0, 1.0);
    set_volume(next);
}
pub fn toggle_mute() {
    run_pactl(vec!["set-sink-mute".into(), "@DEFAULT_SINK@".into(), "toggle".into()]);
}
pub fn set_mic(v: f64) {
    run_pactl(vec!["set-source-volume".into(), "@DEFAULT_SOURCE@".into(), format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round())]);
}
pub fn toggle_mic() {
    run_pactl(vec!["set-source-mute".into(), "@DEFAULT_SOURCE@".into(), "toggle".into()]);
}
pub fn set_stream(idx: u32, v: f64) {
    run_pactl(vec!["set-sink-input-volume".into(), idx.to_string(), format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round())]);
}
pub fn mute_stream(idx: u32) {
    run_pactl(vec!["set-sink-input-mute".into(), idx.to_string(), "toggle".into()]);
}
pub fn move_stream(idx: u32, sink: &str) {
    run_pactl(vec!["move-sink-input".into(), idx.to_string(), sink.into()]);
}
pub fn set_port(sink: &str, port: &str) {
    run_pactl(vec!["set-sink-port".into(), sink.into(), port.into()]);
}
pub fn set_sink(name: &str) {
    run_pactl(vec!["set-default-sink".into(), name.into()]);
}
pub fn set_source(name: &str) {
    run_pactl(vec!["set-default-source".into(), name.into()]);
}

pub fn spawn(tx: Sender<Msg>) {
    let (stx, srx) = mpsc::channel::<Vec<String>>();
    let _ = SET.set(stx);
    std::thread::spawn(move || {
        // Solo se pueden combinar comandos absolutos del control deslizante (sin +/- ni toggle);
        // de lo contrario, se perderían incrementos de volumen o se invertiría el estado de mute.
        let coalescable = |cmd: &[String]| {
            matches!(cmd.first().map(String::as_str), Some("set-sink-volume" | "set-source-volume" | "set-sink-input-volume"))
                && cmd.get(2).is_some_and(|v| !v.starts_with('+') && !v.starts_with('-'))
        };
        while let Ok(mut a) = srx.recv() {
            while let Ok(b) = srx.try_recv() {
                if !(coalescable(&a) && coalescable(&b) && b.first() == a.first() && b.get(1) == a.get(1)) {
                    let _ = Command::new("pactl").args(&a).status();
                }
                a = b;
            }
            let _ = Command::new("pactl").args(&a).status();
        }
    });
    let tx2 = tx.clone();
    std::thread::Builder::new()
        .name("audio".into())
        .spawn(move || {
            // Espera 2 s antes de iniciar pactl de nuevo; si termina inmediatamente repetidas veces (no hay servidor de audio),
            // duplica la espera hasta 30 s. Así detecta pronto un servidor que se inicie poco después de la shell.
            let mut wait = 2u64;
            loop {
                let t0 = std::time::Instant::now();
                let mut last = query();
                let _ = tx2.send(Msg::Audio(last.clone()));
                let Ok(mut c) = crate::proc::owned(pactl().arg("subscribe").stdout(Stdio::piped()).stderr(Stdio::null())).spawn() else {
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    continue;
                };
                // Un proceso con stdout conectado mediante pipe siempre tiene salida; el hilo de audio no debe entrar en pánico.
                let Some(out) = c.stdout.take() else {
                    let _ = c.kill();
                    let _ = c.wait();
                    continue;
                };
                let (ltx, lrx) = mpsc::channel::<u8>();
                std::thread::spawn(move || {
                    for l in BufReader::new(out).lines() {
                        let Ok(l) = l else { break };
                        let f = facility(&l);
                        if f != 0 {
                            let _ = ltx.send(f);
                        }
                    }
                });
                while let Ok(mut what) = lrx.recv() {
                    // Agrupa los eventos recibidos y consulta una sola vez los elementos afectados.
                    std::thread::sleep(std::time::Duration::from_millis(40));
                    while let Ok(f) = lrx.try_recv() {
                        what |= f;
                    }
                    // La instancia principal compara las grabaciones con el estado anterior; también pudo consultarlas otro hilo.
                    if what & REC != 0 {
                        let _ = tx2.send(Msg::Mic(recorders()));
                        what &= !REC;
                        if what == 0 {
                            continue;
                        }
                    }
                    let a = refresh(last.clone(), what);
                    if a != last {
                        last = a.clone();
                        let _ = tx2.send(Msg::Audio(a));
                    }
                }
                let _ = c.kill();
                let _ = c.wait();
                wait = if t0.elapsed().as_secs() < 10 { (wait * 2).min(30) } else { 2 };
                std::thread::sleep(std::time::Duration::from_secs(wait));
            }
        })
        .ok();
    viz_thread(tx);
}

// ── Ecualizador ──────────────────────────────────────────────────────────────
static VIZ_ON: AtomicBool = AtomicBool::new(false);
static VIZ_SENSITIVITY: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
static VIZ_SMOOTH: AtomicU32 = AtomicU32::new(0.6f32.to_bits());
/// El hilo del ecualizador queda aparcado mientras nadie lo ve, sin despertares cuando no hay música.
static VIZ_THREAD: OnceLock<std::thread::Thread> = OnceLock::new();

pub fn viz_wanted(on: bool) {
    VIZ_ON.store(on, Ordering::SeqCst);
    if on {
        if let Some(t) = VIZ_THREAD.get() {
            t.unpark();
        }
    }
}

pub fn viz_options(sensitivity: f32, smooth: f32) {
    let sensitivity = if sensitivity.is_finite() { sensitivity.clamp(0.2, 3.0) } else { 1.0 };
    let smooth = if smooth.is_finite() { smooth.clamp(0.0, 0.95) } else { 0.6 };
    VIZ_SENSITIVITY.store(sensitivity.to_bits(), Ordering::Relaxed);
    VIZ_SMOOTH.store(smooth.to_bits(), Ordering::Relaxed);
}

pub const BANDS: usize = 24;
const N: usize = 1024;
const RATE: f32 = 44100.0;

fn smooth_bands(raw: &[f32], smooth: &mut [f32], sensitivity: f32, release: f32) {
    for (out, raw) in smooth.iter_mut().zip(raw) {
        let v = (raw * sensitivity).clamp(0.0, 1.0);
        *out = if v > *out { v } else { *out * release + v * (1.0 - release) };
    }
}

fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (ar, ai) = (re[i + k], im[i + k]);
                let (br, bi) = (re[i + k + len / 2] * cr - im[i + k + len / 2] * ci, re[i + k + len / 2] * ci + im[i + k + len / 2] * cr);
                re[i + k] = ar + br;
                im[i + k] = ai + bi;
                re[i + k + len / 2] = ar - br;
                im[i + k + len / 2] = ai - bi;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
        }
        len <<= 1;
    }
}

fn viz_thread(tx: Sender<Msg>) {
    std::thread::Builder::new()
        .name("viz".into())
        .spawn(move || {
            let _ = VIZ_THREAD.set(std::thread::current());
            // Calcula los límites de las bandas en escala logarítmica entre 40 Hz y 14 kHz.
            let edges: Vec<usize> = (0..=BANDS).map(|i| ((40.0f32 * (14000.0f32 / 40.0).powf(i as f32 / BANDS as f32)) / RATE * N as f32).round() as usize).collect();
            let win: Vec<f32> = (0..N).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (N - 1) as f32).cos()).collect();
            const CHUNK: usize = 512;
            let (mut ring, mut re, mut im) = (vec![0f32; N], vec![0f32; N], vec![0f32; N]);
            let mut buf = vec![0u8; CHUNK * 2];
            let mut fail_wait = 1u64;
            loop {
                if !VIZ_ON.load(Ordering::SeqCst) {
                    fail_wait = 1;
                    std::thread::park();
                    continue;
                }
                let started = std::time::Instant::now();
                let Ok(mut c) = crate::proc::owned(
                    Command::new("parec")
                        .args(["--raw", "--format=s16le", "--rate=44100", "--channels=1", "--latency-msec=20", "-d", "@DEFAULT_MONITOR@"])
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null()),
                )
                .spawn() else {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    continue;
                };
                let Some(mut out) = c.stdout.take() else {
                    let _ = c.kill();
                    let _ = c.wait();
                    std::thread::sleep(std::time::Duration::from_secs(fail_wait));
                    fail_wait = (fail_wait * 2).min(10);
                    continue;
                };
                ring.fill(0.0);
                let mut smooth = vec![0f32; BANDS];
                let mut bands = [0f32; BANDS];
                let mut peak = 1e-3f32;
                let mut last_send = std::time::Instant::now();
                while VIZ_ON.load(Ordering::SeqCst) {
                    if out.read_exact(&mut buf).is_err() {
                        break;
                    }
                    // Desplaza las muestras antiguas y añade las nuevas al final, sin asignaciones cada 12 ms.
                    ring.copy_within(CHUNK.., 0);
                    for (d, b) in ring[N - CHUNK..].iter_mut().zip(buf.as_chunks::<2>().0) {
                        *d = i16::from_le_bytes(*b) as f32 / 32768.0;
                    }
                    // Un fotograma cada 16 ms; los bloques de audio siguen llegando cada ~12 ms.
                    if last_send.elapsed().as_millis() < 16 {
                        continue;
                    }
                    last_send = std::time::Instant::now();
                    for i in 0..N {
                        re[i] = ring[i] * win[i];
                        im[i] = 0.0;
                    }
                    fft(&mut re, &mut im);
                    for b in 0..BANDS {
                        let (lo, hi) = (edges[b].max(1), edges[b + 1].max(edges[b].max(1) + 1).min(N / 2));
                        let mut m = 0f32;
                        for k in lo..hi {
                            m = m.max(re[k] * re[k] + im[k] * im[k]);
                        }
                        // Las bandas altas tienen menos energía; compénsalas.
                        bands[b] = m.sqrt() * (1.0 + b as f32 * 0.12);
                    }
                    let mx = bands.iter().copied().fold(0.0, f32::max);
                    peak = (peak * 0.987).max(mx).max(1e-3);
                    for band in &mut bands {
                        *band = (*band / peak).sqrt().min(1.0);
                    }
                    smooth_bands(
                        &bands,
                        &mut smooth,
                        f32::from_bits(VIZ_SENSITIVITY.load(Ordering::Relaxed)),
                        f32::from_bits(VIZ_SMOOTH.load(Ordering::Relaxed)),
                    );
                    let _ = tx.send(Msg::Viz(smooth.clone()));
                }
                let _ = c.kill();
                let _ = c.wait();
                let _ = tx.send(Msg::Viz(vec![]));
                // Si parec termina enseguida mientras el ecualizador está activo (reinicio de PipeWire o falta el monitor),
                // aplica una espera incremental para evitar un bucle que use el 100 % de CPU.
                if VIZ_ON.load(Ordering::SeqCst) {
                    if started.elapsed().as_secs() < 2 {
                        std::thread::sleep(std::time::Duration::from_secs(fail_wait));
                        fail_wait = (fail_wait * 2).min(10);
                    } else {
                        fail_wait = 1;
                    }
                }
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    #[test]
    fn volume_slider_maps_to_two_hundred_percent_but_displays_actual_gain() {
        assert_eq!(super::VOLUME_MAX, 2.0);
        assert_eq!(super::pct(0.0), 0);
        assert_eq!(super::pct(0.5), 100);
        assert_eq!(super::pct(1.0), 200);
        assert_eq!(super::pct(1.5), 200);
    }

    #[test]
    fn visualizer_sensitivity_and_smoothing_are_configurable() {
        let mut bands = [0.0];
        super::smooth_bands(&[0.3], &mut bands, 2.0, 0.6);
        assert!((bands[0] - 0.6).abs() < 0.001);
        super::smooth_bands(&[0.0], &mut bands, 2.0, 0.6);
        assert!((bands[0] - 0.36).abs() < 0.001);
    }
    /// Sin auriculares conectados no hay opción para elegir; conectados, aparecen ambos puertos y el seleccionado siempre permanece visible.
    #[test]
    fn ports_you_can_pick() {
        let sink = |head: &str, active: &str| serde_json::json!({"active_port": active, "ports": [
            {"name": "analog-output-speaker", "description": "Speakers", "availability": "availability unknown"},
            {"name": "analog-output-headphones", "description": "Headphones", "availability": head},
            {"name": "hdmi-output-0", "description": "(null)", "availability": "available"}]});
        let names = |v| super::ports(&v).into_iter().map(|p| p.desc).collect::<Vec<_>>();
        assert_eq!(names(sink("not available", "analog-output-speaker")), ["Speakers", "hdmi-output-0"]);
        assert_eq!(names(sink("available", "analog-output-speaker")), ["Speakers", "Headphones", "hdmi-output-0"]);
        assert_eq!(names(sink("not available", "analog-output-headphones")), ["Speakers", "Headphones", "hdmi-output-0"]);
        assert!(super::ports(&serde_json::json!({})).is_empty());
    }

    /// Los eventos pactl subscribe usan palabras inglesas disponibles solo en locale C (#41); sin importar LC_ALL o LANGUAGE,
    /// pactl debe emitir sus mensajes y números en C.
    #[test]
    fn pactl_speaks_c() {
        assert_eq!(super::facility("Event 'change' on sink #58"), super::SINK);
        assert_eq!(super::facility("Event 'new' on sink-input #12"), super::STREAM);
        assert_eq!(super::facility("Event 'change' on server #-1"), super::SERVER);
        assert_eq!(super::facility("Ereignis »ändern« auf Ziel #58"), 0);
        let c = super::pactl();
        let env: std::collections::HashMap<_, _> = c.get_envs().collect();
        let val = |k: &str| env.get(std::ffi::OsStr::new(k)).copied().flatten();
        assert_eq!(val("LC_MESSAGES"), Some(std::ffi::OsStr::new("C")));
        assert_eq!(val("LC_NUMERIC"), Some(std::ffi::OsStr::new("C")));
        assert!(env.contains_key(std::ffi::OsStr::new("LANGUAGE")) && val("LANGUAGE").is_none());
    }
}
