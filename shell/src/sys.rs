// CPU, memoria, temperatura, red, disco y batería se consultan desde /proc y /sys;
// el uso GPU procede de contadores del driver, `intel_gpu_top` o `nvidia-smi`.

use std::collections::VecDeque;
use std::fs;

pub const HIST: usize = 120;
type GpuSysMetrics = (Option<String>, Option<String>);
type GpuDetection = (bool, Option<GpuSysMetrics>);

#[derive(Default, Clone)]
pub struct Series {
    pub v: VecDeque<f32>,
}

impl Series {
    pub fn push(&mut self, x: f32) {
        if self.v.len() >= HIST {
            self.v.pop_front();
        }
        self.v.push_back(x);
    }
    pub fn max(&self) -> f32 {
        self.v.iter().copied().fold(0.0, f32::max)
    }
    /// последние n точек (старые — слева); недостающие — нули
    pub fn tail(&self, n: usize) -> Vec<f32> {
        let mut out = vec![0.0; n.saturating_sub(self.v.len())];
        let skip = self.v.len().saturating_sub(n);
        out.extend(self.v.iter().skip(skip));
        out
    }
}

#[derive(Default)]
pub struct Sys {
    pub cpu: f32,
    /// когда был последний замер (для бегущих графиков)
    pub at: Option<std::time::Instant>,
    pub mem: f32,
    pub mem_used: f64,
    pub mem_total: f64,
    pub swap: f32,
    /// swap en uso y total, GiB (para la fila de RAM del panel: sin esto un sistema
    /// con presión de swap parece sano con solo mirar la RAM)
    pub swap_used: f64,
    pub swap_total: f64,
    pub temp: f32,
    pub gpu_temp: f32,
    pub gpu_load: f32,
    /// true solo cuando el controlador entregó una métrica de actividad real
    pub gpu_load_available: bool,
    /// Intel (i915/xe): frecuencia actual y máxima en MHz (para el respaldo por frecuencia)
    pub gpu_mhz: f32,
    pub gpu_max_mhz: f32,
    pub rx: f64,
    pub tx: f64,
    pub disk: f32,
    pub iface: String,
    pub ip: String,
    pub h_cpu: Series,
    pub h_mem: Series,
    pub h_temp: Series,
    pub h_gpu: Series,
    /// carga de la GPU (módulo `gpu` de la barra en estilo «gráfico»)
    pub h_gpu_load: Series,
    /// se detectó una GPU, aunque el controlador no siempre exponga su carga
    pub has_gpu: bool,
    pub h_rx: Series,
    pub h_tx: Series,
    pub online: bool,
    /// маршрут по умолчанию идёт через Wi-Fi (значок модуля `net`)
    pub wifi: bool,
    prev_cpu: Option<(u64, u64)>,
    prev_net: Option<(u64, u64, std::time::Instant)>,
    temp_path: Option<String>,
    tick: u64,
    pub want_gpu: bool,
    gpu_rx: Option<std::sync::mpsc::Receiver<Result<(f32, f32), ()>>>,
    /// AMD (amdgpu): temperatura y, si está disponible, carga desde /sys
    gpu_sys: Option<GpuSysMetrics>,
    /// contadores busy acumulados de los motores gráficos Intel
    gpu_engines: Vec<String>,
    /// Intel sin contadores busy (xe): (actual, máxima, mínima, rc6_residency_ms)
    gpu_freq: Option<(String, String, Option<String>, Option<String>)>,
    /// última lectura de rc6_residency_ms y cuándo fue (para el busy entre muestras)
    prev_rc6: Option<(u64, std::time::Instant)>,
    intel_gpu: bool,
    intel_sysfs_failed: bool,
    prev_gpu_engines: Option<(Vec<u64>, std::time::Instant)>,
    /// power/runtime_status de la tarjeta NVIDIA: en un portátil duerme (RTD3) y nvidia-smi la despertaría
    nv_pm: Option<String>,
    nvidia_gpu: bool,
    gpu_tool_failed: bool,
    /// la NVIDIA discreta duerme: no se consultan sus sensores
    pub gpu_sleep: bool,
    /// батарея ноутбука; None — батареи нет
    pub bat: Option<Bat>,
}

/// AMD: detecta la tarjeta independientemente de que exponga temperatura o busy_percent.
fn find_gpu_in(cards: impl IntoIterator<Item = std::path::PathBuf>, hwmons: impl IntoIterator<Item = std::path::PathBuf>) -> GpuDetection {
    let mut detected = false;
    let mut metrics = None;
    for card in cards {
        let device = card.join("device");
        if fs::read_to_string(device.join("vendor")).unwrap_or_default().trim() != "0x1002" {
            continue;
        }
        detected = true;
        let busy = device.join("gpu_busy_percent");
        if busy.is_file() {
            metrics = Some((None, Some(busy.to_string_lossy().into_owned())));
            break;
        }
    }
    for path in hwmons {
        if fs::read_to_string(path.join("name")).unwrap_or_default().trim() != "amdgpu" {
            continue;
        }
        detected = true;
        let temp = path.join("temp1_input");
        let busy = path.join("device/gpu_busy_percent");
        let temp = temp.is_file().then(|| temp.to_string_lossy().into_owned());
        let busy = busy.is_file().then(|| busy.to_string_lossy().into_owned());
        if temp.is_some() || busy.is_some() {
            metrics = Some((temp, busy));
            break;
        }
    }
    (detected, metrics)
}

fn find_gpu() -> GpuDetection {
    let hwmons = fs::read_dir("/sys/class/hwmon").ok().into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).collect::<Vec<_>>();
    find_gpu_in(drm_cards(), hwmons)
}

/// батарея: заряд, от сети ли, сколько минут до пустой (или до полной при зарядке)
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bat {
    pub pct: u8,
    /// идёт зарядка
    pub charging: bool,
    /// от сети, но не заряжается: полная или держит порог (Full, Not charging)
    pub plugged: bool,
    pub mins: Option<u32>,
}

/// заряд батарей системы (не мышек и наушников: у них scope=Device); несколько — по энергии,
/// без смешивания несовместимых единиц (µWh vs µAh vs %)
fn read_bat() -> Option<Bat> {
    let (mut e_now, mut e_full, mut e_rate, mut e_cnt) = (0.0f64, 0.0f64, 0.0f64, 0usize);
    let (mut c_now, mut c_full, mut c_rate, mut c_cnt) = (0.0f64, 0.0f64, 0.0f64, 0usize);
    let (mut p_sum, mut p_cnt) = (0.0f64, 0usize);
    let (mut charging, mut plugged, mut discharging) = (false, false, false);
    for e in fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let p = e.path();
        let rd = |k: &str| fs::read_to_string(p.join(k)).map(|s| s.trim().to_string()).unwrap_or_default();
        if rd("type") != "Battery" || rd("scope") == "Device" || rd("present") == "0" {
            continue;
        }
        let num = |k: &str| rd(k).parse::<f64>().ok().filter(|v| v.is_finite());
        let pct_one = if let (Some(n), Some(f)) = (num("energy_now"), num("energy_full")) {
            if f <= 0.0 {
                continue;
            }
            e_now += n;
            e_full += f;
            e_rate += num("power_now").unwrap_or(0.0).abs();
            e_cnt += 1;
            n / f * 100.0
        } else if let (Some(n), Some(f)) = (num("charge_now"), num("charge_full")) {
            if f <= 0.0 {
                continue;
            }
            c_now += n;
            c_full += f;
            c_rate += num("current_now").unwrap_or(0.0).abs();
            c_cnt += 1;
            n / f * 100.0
        } else if let Some(c) = num("capacity") {
            c
        } else {
            continue;
        };
        p_sum += pct_one.clamp(0.0, 100.0);
        p_cnt += 1;
        match rd("status").as_str() {
            "Charging" => charging = true,
            "Discharging" => discharging = true,
            "Full" | "Not charging" => plugged = true,
            _ => {}
        }
    }
    if p_cnt == 0 {
        return None;
    }
    // одна батарея разряжается, другая полная — значит, от батареи
    let plugged = plugged && !discharging && !charging;
    let (pct, mins) = if e_cnt == p_cnt && e_full > 0.0 {
        let left = if charging { (e_full - e_now).max(0.0) } else { e_now };
        let m = (e_rate > 0.0 && (charging || discharging)).then(|| (left / e_rate * 60.0).round() as u32).filter(|m| *m > 0 && *m < 100 * 60);
        ((e_now / e_full * 100.0).round().clamp(0.0, 100.0) as u8, m)
    } else if c_cnt == p_cnt && c_full > 0.0 {
        let left = if charging { (c_full - c_now).max(0.0) } else { c_now };
        let m = (c_rate > 0.0 && (charging || discharging)).then(|| (left / c_rate * 60.0).round() as u32).filter(|m| *m > 0 && *m < 100 * 60);
        ((c_now / c_full * 100.0).round().clamp(0.0, 100.0) as u8, m)
    } else {
        ((p_sum / p_cnt as f64).round().clamp(0.0, 100.0) as u8, None)
    };
    Some(Bat { pct, charging, plugged, mins })
}

fn find_temp() -> Option<String> {
    let mut best: Option<(i32, String)> = None;
    for e in fs::read_dir("/sys/class/hwmon").ok()?.flatten() {
        let p = e.path();
        let name = fs::read_to_string(p.join("name")).unwrap_or_default().trim().to_string();
        let rank = match name.as_str() {
            "k10temp" | "zenpower" => 3,
            "coretemp" => 3,
            "cpu_thermal" | "acpitz" => 1,
            _ => 0,
        };
        if rank == 0 {
            continue;
        }
        let input = p.join("temp1_input");
        if input.exists() && best.as_ref().map(|b| b.0 < rank).unwrap_or(true) {
            best = Some((rank, input.to_string_lossy().to_string()));
        }
    }
    best.map(|b| b.1).or_else(|| {
        let p = "/sys/class/thermal/thermal_zone0/temp";
        std::path::Path::new(p).exists().then(|| p.to_string())
    })
}

/// число из строки «Ключ: N kB» файлов /proc (meminfo, status, smaps_rollup)
pub fn kv_num(text: &str, key: &str) -> Option<f64> {
    text.lines().find(|l| l.starts_with(key))?.split_whitespace().nth(1)?.parse().ok()
}

/// видеокарты: папки cardN в /sys/class/drm (разъёмы cardN-… — не карты)
pub fn drm_cards() -> Vec<std::path::PathBuf> {
    let Ok(rd) = fs::read_dir("/sys/class/drm") else { return vec![] };
    rd.flatten()
        .filter(|e| e.file_name().to_str().is_some_and(|n| n.starts_with("card") && !n.contains('-')))
        .map(|e| e.path())
        .collect()
}

fn add_engine_busy_paths(dir: &std::path::Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let engine = entry.path();
        let path = [engine.join("busy_ns"), engine.join("busy"), engine.join("0/busy_ns"), engine.join("0/busy")]
            .into_iter()
            .find(|p| p.is_file());
        if let Some(path) = path {
            out.push(path.to_string_lossy().into_owned());
        }
    }
}

/// Los drivers i915/xe publican contadores acumulados busy en ns; frecuencia y RC6 no son uso.
fn find_intel_engines(cards: impl IntoIterator<Item = std::path::PathBuf>) -> (bool, Vec<String>) {
    let mut found = false;
    let mut paths = Vec::new();
    for card in cards {
        let device = card.join("device");
        if fs::read_to_string(device.join("vendor")).unwrap_or_default().trim() != "0x8086" {
            continue;
        }
        found = true;
        add_engine_busy_paths(&card.join("engine"), &mut paths);
        add_engine_busy_paths(&device.join("engine"), &mut paths);
        for root in [&device.join("gt"), &device.join("tile0")] {
            if let Ok(gts) = fs::read_dir(root) {
                for gt in gts.flatten() {
                    add_engine_busy_paths(&gt.path().join("engines"), &mut paths);
                    if let Ok(tiles) = fs::read_dir(gt.path().join("gt")) {
                        for tile in tiles.flatten() {
                            add_engine_busy_paths(&tile.path().join("engines"), &mut paths);
                        }
                    }
                }
            }
        }
        if let Ok(tiles) = fs::read_dir(&device) {
            for tile in tiles.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("tile")) {
                if let Ok(gts) = fs::read_dir(tile.path().join("gt")) {
                    for gt in gts.flatten() {
                        add_engine_busy_paths(&gt.path().join("engines"), &mut paths);
                    }
                }
            }
        }
    }
    paths.sort();
    paths.dedup();
    (found, paths)
}

fn engine_load(prev: &mut Option<(Vec<u64>, std::time::Instant)>, current: &[u64], now: std::time::Instant) -> Option<f32> {
    let load = prev.as_ref().and_then(|(old, at)| {
        let elapsed = now.duration_since(*at).as_nanos() as f64;
        engine_load_ratio(old, current, elapsed)
    });
    *prev = Some((current.to_vec(), now));
    load
}

fn engine_load_ratio(old: &[u64], current: &[u64], elapsed_ns: f64) -> Option<f32> {
    if old.len() != current.len() || old.is_empty() || elapsed_ns <= 0.0 {
        return None;
    }
    if old.iter().zip(current).any(|(before, after)| after < before) {
        return None;
    }
    let busiest = old.iter().zip(current).map(|(before, after)| after.saturating_sub(*before)).max()?;
    Some((busiest as f64 / elapsed_ns).clamp(0.0, 1.0) as f32)
}

/// Intel: frecuencia actual/máxima/mínima y contador rc6 (i915 y xe), si existen.
fn find_intel_freq_in(cards: impl IntoIterator<Item = std::path::PathBuf>) -> Option<(String, String, Option<String>, Option<String>)> {
    for card in cards {
        let cands = [card.join("gt/gt0/rps_cur_freq_mhz"), card.join("device/tile0/gt0/freq0/cur_freq")];
        for cur in cands {
            let (max_name, min_name) = if cur.ends_with("rps_cur_freq_mhz") { ("rps_max_freq_mhz", "rps_min_freq_mhz") } else { ("max_freq", "min_freq") };
            let max = cur.with_file_name(max_name);
            if cur.exists() && max.exists() {
                let dir = cur.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                let min = dir.join(min_name);
                let rc6_here = dir.join("rc6_residency_ms");
                let rc6_up = dir.parent().map(|d| d.join("rc6_residency_ms")).unwrap_or_default();
                let rc6 = [rc6_here, rc6_up].into_iter().find(|p| p.exists());
                return Some((
                    cur.to_string_lossy().into(),
                    max.to_string_lossy().into(),
                    min.exists().then(|| min.to_string_lossy().into()),
                    rc6.map(|p| p.to_string_lossy().into()),
                ));
            }
        }
    }
    None
}

/// Carga por frecuencia: 0 en la mínima, 1 en la máxima. Sin mínima conocida (o sin
/// rango) cae al cociente simple cur/max. Solo es el respaldo: manda el busy por RC6.
fn intel_freq_load(cur: f32, min: f32, max: f32) -> f32 {
    if max > min {
        ((cur - min) / (max - min)).clamp(0.0, 1.0)
    } else if max > 0.0 {
        (cur / max).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn find_intel_freq() -> Option<(String, String, Option<String>, Option<String>)> {
    find_intel_freq_in(drm_cards())
}

fn intel_tool_needed(intel: bool, engine_paths: usize, has_freq: bool, sysfs_failed: bool, tool_failed: bool) -> bool {
    intel && !has_freq && (engine_paths == 0 || sysfs_failed) && !tool_failed
}

fn intel_gpu_top_load(output: &str) -> Option<f32> {
    let mut busiest = None::<f64>;
    for line in output.lines() {
        let Ok(sample) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let Some(engines) = sample.get("engines").and_then(serde_json::Value::as_object) else { continue };
        for engine in engines.values() {
            if engine.get("unit").and_then(serde_json::Value::as_str).is_some_and(|unit| unit != "%") {
                continue;
            }
            let Some(busy) = engine.get("busy").and_then(serde_json::Value::as_f64).filter(|v| v.is_finite() && (0.0..=100.0).contains(v)) else { continue };
            busiest = Some(busiest.map_or(busy, |prev| prev.max(busy)));
        }
    }
    busiest.map(|busy| (busy / 100.0) as f32)
}

/// карта NVIDIA: файл её состояния питания
fn find_nvidia_gpu_in(cards: impl IntoIterator<Item = std::path::PathBuf>) -> (bool, Option<String>) {
    for card in cards {
        let d = card.join("device");
        if fs::read_to_string(d.join("vendor")).unwrap_or_default().trim() == "0x10de" {
            let p = d.join("power/runtime_status");
            return (true, p.is_file().then(|| p.to_string_lossy().to_string()));
        }
    }
    (false, None)
}

fn find_nvidia_gpu() -> (bool, Option<String>) {
    find_nvidia_gpu_in(drm_cards())
}

impl Sys {
    pub fn new() -> Sys {
        let (amd_gpu, gpu_sys) = find_gpu();
        let (nvidia_gpu, nv_pm) = find_nvidia_gpu();
        let (intel_gpu, gpu_engines) = find_intel_engines(drm_cards());
        let gpu_freq = if gpu_sys.is_some() { None } else { find_intel_freq() };
        // Una tarjeta de verdad, no solo el programa: nvidia-smi instalado sin controlador responde 0 %.
        let has_gpu = amd_gpu || nvidia_gpu || intel_gpu || gpu_freq.is_some();
        let mut s = Sys { temp_path: find_temp(), gpu_sys, gpu_engines, gpu_freq, intel_gpu, nvidia_gpu, has_gpu, nv_pm, bat: read_bat(), online: true, ..Default::default() };
        s.sample();
        s
    }

    fn read_cpu() -> Option<(u64, u64)> {
        let t = fs::read_to_string("/proc/stat").ok()?;
        let line = t.lines().next()?;
        let f: Vec<u64> = line.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
        let idle = f.get(3)? + f.get(4).unwrap_or(&0);
        Some((idle, f.iter().sum()))
    }

    fn read_net(&mut self) -> Option<(u64, u64)> {
        let route = fs::read_to_string("/proc/net/route").unwrap_or_default();
        // интерфейс маршрута по умолчанию
        let iface = route
            .lines()
            .skip(1)
            .find(|l| l.split_whitespace().nth(1) == Some("00000000"))
            .and_then(|l| l.split_whitespace().next())
            .map(String::from);
        self.online = iface.is_some();
        if iface.as_deref().unwrap_or("") != self.iface {
            self.wifi = iface.as_ref().is_some_and(|i| std::path::Path::new("/sys/class/net").join(i).join("wireless").exists());
            // при смене активного интерфейса сбрасываем предыдущие счётчики, чтобы не было ложного пика ГБ/с
            self.prev_net = None;
        }
        let t = fs::read_to_string("/proc/net/dev").ok()?;
        let (mut rx, mut tx) = (0u64, 0u64);
        for l in t.lines().skip(2) {
            let (name, rest) = l.split_once(':')?;
            let name = name.trim();
            let use_it = match &iface {
                Some(i) => name == i,
                None => name != "lo",
            };
            if !use_it {
                continue;
            }
            let f: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            rx += f.first().copied().unwrap_or(0);
            tx += f.get(8).copied().unwrap_or(0);
        }
        self.iface = iface.unwrap_or_default();
        Some((rx, tx))
    }

    pub fn sample(&mut self) {
        self.tick += 1;
        self.at = Some(std::time::Instant::now());
        if let Some((idle, total)) = Self::read_cpu() {
            if let Some((pi, pt)) = self.prev_cpu {
                let dt = total.saturating_sub(pt) as f32;
                if dt > 0.0 {
                    self.cpu = (1.0 - idle.saturating_sub(pi) as f32 / dt).clamp(0.0, 1.0);
                }
            }
            self.prev_cpu = Some((idle, total));
        }
        if let Ok(t) = fs::read_to_string("/proc/meminfo") {
            let get = |k: &str| kv_num(&t, k).unwrap_or(0.0);
            let total = get("MemTotal:");
            let avail = get("MemAvailable:");
            if total > 0.0 {
                self.mem = (1.0 - avail / total) as f32;
                self.mem_used = (total - avail) / 1048576.0;
                self.mem_total = total / 1048576.0;
            }
            let st = get("SwapTotal:");
            if st > 0.0 {
                let free = get("SwapFree:");
                self.swap = (1.0 - free / st) as f32;
                self.swap_used = (st - free) / 1048576.0;
                self.swap_total = st / 1048576.0;
            } else {
                self.swap = 0.0;
                self.swap_used = 0.0;
                self.swap_total = 0.0;
            }
        }
        if let Some(p) = &self.temp_path {
            if let Ok(v) = fs::read_to_string(p) {
                self.temp = v.trim().parse::<f32>().unwrap_or(0.0) / 1000.0;
            }
        }
        if let Some((rx, tx)) = self.read_net() {
            let now = std::time::Instant::now();
            if let Some((prx, ptx, pt)) = self.prev_net {
                let dt = now.duration_since(pt).as_secs_f64().max(0.1);
                self.rx = rx.saturating_sub(prx) as f64 / dt;
                self.tx = tx.saturating_sub(ptx) as f64 / dt;
            }
            self.prev_net = Some((rx, tx, now));
        }
        // GPU: NVIDIA usa nvidia-smi e Intel puede usar intel_gpu_top, ambos en segundo plano.
        if let Some(rx) = &self.gpu_rx {
            if let Ok(result) = rx.try_recv() {
                match result {
                    Ok((t, l)) => {
                        self.gpu_temp = t;
                        self.gpu_load = l;
                        self.gpu_load_available = true;
                    }
                    Err(()) => {
                        self.gpu_load = 0.0;
                        self.gpu_load_available = false;
                        self.gpu_tool_failed = true;
                    }
                }
            }
        }
        // AMD/Intel por sysfs: lecturas baratas cada segundo si hay contadores disponibles —
        // siempre que haya GPU, no solo con el módulo gpu en la barra o el panel abierto
        // (si no, al abrir el panel la carga iba a 0 % y sin historial, a diferencia del resto).
        // nvidia-smi e intel_gpu_top se consultan en segundo plano si el módulo está activo.
        if let Some((tp, busy)) = &self.gpu_sys {
            self.gpu_temp = tp
                .as_ref()
                .and_then(|p| fs::read_to_string(p).ok())
                .and_then(|v| v.trim().parse::<f32>().ok())
                .unwrap_or(0.0)
                / 1000.0;
            let load = busy
                .as_ref()
                .and_then(|b| fs::read_to_string(b).ok())
                .and_then(|v| v.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .map(|v| (v / 100.0).clamp(0.0, 1.0));
            self.gpu_load_available = load.is_some();
            self.gpu_load = load.unwrap_or(0.0);
        } else if !self.gpu_engines.is_empty() && !self.intel_sysfs_failed {
            let values = self.gpu_engines.iter().map(|p| fs::read_to_string(p).ok()?.trim().parse::<u64>().ok()).collect::<Option<Vec<_>>>();
            if let Some(values) = values {
                let load = engine_load(&mut self.prev_gpu_engines, &values, std::time::Instant::now());
                self.gpu_load_available = load.is_some();
                self.gpu_load = load.unwrap_or(0.0);
            } else {
                self.intel_sysfs_failed = true;
                self.prev_gpu_engines = None;
                self.gpu_load = 0.0;
                self.gpu_load_available = false;
            }
        } else if let Some((cur, max, minp, rc6p)) = &self.gpu_freq {
            // Intel sin contadores busy (xe): la actividad real es el tiempo FUERA de RC6
            // entre muestras; la frecuencia normalizada entre mínima y máxima es el respaldo.
            let read = |p: &String| fs::read_to_string(p).ok().and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(0.0);
            self.gpu_mhz = read(cur);
            self.gpu_max_mhz = read(max);
            let min = minp.as_ref().map(&read).unwrap_or(0.0);
            let mut load = intel_freq_load(self.gpu_mhz, min, self.gpu_max_mhz);
            let rc6_now = rc6p.as_ref().and_then(|p| fs::read_to_string(p).ok()).and_then(|v| v.trim().parse::<u64>().ok());
            if let (Some(now6), Some((prev6, t0))) = (rc6_now, self.prev_rc6) {
                let dt = t0.elapsed().as_millis() as u64;
                if dt > 0 {
                    let in_rc6 = now6.saturating_sub(prev6).min(dt);
                    load = (dt - in_rc6) as f32 / dt as f32;
                }
            }
            if let (Some(n6), Some(t1)) = (rc6_now, self.at) {
                self.prev_rc6 = Some((n6, t1));
            }
            self.gpu_load = load;
            self.gpu_load_available = self.gpu_mhz > 0.0 || rc6_now.is_some();
        } else if !self.nvidia_gpu && !self.intel_gpu {
            self.gpu_load = 0.0;
            self.gpu_load_available = false;
        } else if self.nvidia_gpu && self.nv_pm.is_some() && self.want_gpu && self.tick.is_multiple_of(3) {
            // спящую дискретку (ноутбук, RTD3) не будим: nvidia-smi раз в 3 с не дал бы ей уснуть
            self.gpu_sleep = self.nv_pm.as_ref().and_then(|p| fs::read_to_string(p).ok()).map(|v| v.trim() == "suspended").unwrap_or(false);
        }
        if self.gpu_sleep {
            self.gpu_temp = 0.0;
            self.gpu_load = 0.0;
            self.gpu_load_available = false;
        // NVIDIA se lee con nvidia-smi e Intel con los contadores de intel_gpu_top.
        } else if self.want_gpu
            && (self.nvidia_gpu && !self.gpu_tool_failed
                || intel_tool_needed(self.intel_gpu, self.gpu_engines.len(), self.gpu_freq.is_some(), self.intel_sysfs_failed, self.gpu_tool_failed))
            && self.tick.is_multiple_of(3)
        {
            static GPU_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !GPU_BUSY.swap(true, std::sync::atomic::Ordering::AcqRel) {
                let (tx, rx) = std::sync::mpsc::channel();
                self.gpu_rx = Some(rx);
                let intel = !self.nvidia_gpu;
                std::thread::spawn(move || {
                    use std::io::Read;
                    let mut cmd = std::process::Command::new(if intel { "intel_gpu_top" } else { "nvidia-smi" });
                    if intel {
                        cmd.args(["-J", "-s", "1000", "-o", "-"]);
                    } else {
                        cmd.args(["--query-gpu=temperature.gpu,utilization.gpu", "--format=csv,noheader,nounits"]);
                    }
                    cmd.stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::piped())
                        .stderr(std::process::Stdio::null());
                    if let Ok(mut ch) = crate::proc::owned(&mut cmd).spawn() {
                        let out_pipe = ch.stdout.take();
                        let reader = out_pipe.map(|mut p| {
                            std::thread::spawn(move || {
                                let mut s = String::new();
                                let _ = p.by_ref().take(65_536).read_to_string(&mut s);
                                s
                            })
                        });
                        let end = std::time::Instant::now() + std::time::Duration::from_millis(if intel { 2200 } else { 2000 });
                        let ok = loop {
                            match ch.try_wait() {
                                Ok(Some(st)) => break st.success(),
                                Ok(None) if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(25)),
                                _ => {
                                    let _ = ch.kill();
                                    let _ = ch.wait();
                                    break false;
                                }
                            }
                        };
                        if let Some(s) = reader.and_then(|r| r.join().ok()) {
                            let result = if intel {
                                intel_gpu_top_load(&s).map(|load| (0.0, load))
                            } else if ok {
                                s.lines().next().and_then(|first| {
                                    let values = first.trim().split(',').map(|x| x.trim().parse::<f32>()).collect::<Result<Vec<_>, _>>().ok()?;
                                    (values.len() >= 2 && values[0].is_finite() && values[1].is_finite())
                                        .then(|| (values[0], (values[1] / 100.0).clamp(0.0, 1.0)))
                                })
                            } else {
                                None
                            };
                            let _ = tx.send(result.ok_or(()));
                        } else {
                            let _ = tx.send(Err(()));
                        }
                    } else {
                        let _ = tx.send(Err(()));
                    }
                    GPU_BUSY.store(false, std::sync::atomic::Ordering::Release);
                });
            }
        }
        // батарея меняется медленно: раз в 5 с (и сразу, если её вставили/вынули — тоже за 5 с)
        if self.tick.is_multiple_of(5) {
            self.bat = read_bat();
        }
        if self.tick % 30 == 1 {
            if let Ok(st) = nix_statvfs("/") {
                self.disk = st;
            }
            self.ip = local_ip(&self.iface);
        }
        self.h_cpu.push(self.cpu);
        self.h_mem.push(self.mem);
        self.h_temp.push(self.temp);
        self.h_gpu.push(self.gpu_temp);
        if self.gpu_load_available {
            self.h_gpu_load.push(self.gpu_load);
        } else {
            self.h_gpu_load.v.clear();
        }
        self.h_rx.push(self.rx as f32);
        self.h_tx.push(self.tx as f32);
    }

    pub fn series(&self, src: &str) -> (&Series, f32) {
        // источник и «полная шкала» для графика
        match src {
            "ram" => (&self.h_mem, 1.0),
            "temp" => (&self.h_temp, 100.0),
            "gpu" => (&self.h_gpu, 100.0),
            "gpu_load" => (&self.h_gpu_load, 1.0),
            "rx" => (&self.h_rx, self.h_rx.max().max(64.0 * 1024.0)),
            "tx" => (&self.h_tx, self.h_tx.max().max(64.0 * 1024.0)),
            _ => (&self.h_cpu, 1.0),
        }
    }
}

fn nix_statvfs(path: &str) -> Result<f32, ()> {
    let c = std::ffi::CString::new(path).map_err(|_| ())?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return Err(());
    }
    let total = st.f_blocks as f64 * st.f_frsize as f64;
    let free = st.f_bavail as f64 * st.f_frsize as f64;
    Ok(if total > 0.0 { (1.0 - free / total) as f32 } else { 0.0 })
}

/// IPv4 интерфейса — из getifaddrs (netlink), без процесса `ip` в нити Wayland
fn local_ip(iface: &str) -> String {
    if iface.is_empty() {
        return String::new();
    }
    let mut all: *mut libc::ifaddrs = std::ptr::null_mut();
    if unsafe { libc::getifaddrs(&mut all) } != 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut p = all;
    while !p.is_null() {
        let a = unsafe { &*p };
        p = a.ifa_next;
        if a.ifa_addr.is_null() || a.ifa_name.is_null() || unsafe { (*a.ifa_addr).sa_family } as i32 != libc::AF_INET {
            continue;
        }
        if unsafe { std::ffi::CStr::from_ptr(a.ifa_name) }.to_bytes() == iface.as_bytes() {
            let sin = unsafe { &*(a.ifa_addr as *const libc::sockaddr_in) };
            out = std::net::Ipv4Addr::from(u32::from_be(sin.sin_addr.s_addr)).to_string();
            break;
        }
    }
    unsafe { libc::freeifaddrs(all) };
    out
}

/// 1536 → «1.5K», в байтах в секунду
pub fn rate(b: f64) -> String {
    if b < 1024.0 {
        format!("{:.0}B", b)
    } else if b < 1024.0 * 1024.0 {
        format!("{:.0}K", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1}M", b / 1048576.0)
    } else {
        format!("{:.1}G", b / 1073741824.0)
    }
}

/// своя память, МБ (настройки: «о шелле» и подпись слева): PSS — честная доля общих страниц,
/// как её меряют в README; без smaps_rollup (старое ядро) — RSS
pub fn self_mem_mb() -> f32 {
    let get = |f: &str, k: &str| fs::read_to_string(f).ok().and_then(|t| kv_num(&t, k));
    get("/proc/self/smaps_rollup", "Pss:").or_else(|| get("/proc/self/status", "VmRSS:")).map(|kb| kb as f32 / 1024.0).unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::Sys;
    use std::{fs, time::{SystemTime, UNIX_EPOCH}};

    #[test]
    fn intel_engine_busy_counter_is_found_under_drm_card() {
        let unique = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let card = std::env::temp_dir().join(format!("aspire-intel-gpu-{unique}"));
        let engine = card.join("device/engine/rcs0");
        fs::create_dir_all(&engine).unwrap();
        fs::write(card.join("device/vendor"), "0x8086\n").unwrap();
        fs::write(engine.join("busy_ns"), "42000000\n").unwrap();

        let (found, paths) = super::find_intel_engines([card.clone()]);
        assert!(found);
        assert_eq!(paths, vec![engine.join("busy_ns").to_string_lossy().into_owned()]);

        fs::remove_dir_all(card).unwrap();
    }

    #[test]
    fn amd_and_nvidia_detection_does_not_require_optional_sensor_files() {
        let unique = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let amd = std::env::temp_dir().join(format!("aspire-amd-gpu-{unique}"));
        let nvidia = std::env::temp_dir().join(format!("aspire-nvidia-gpu-{unique}"));
        fs::create_dir_all(amd.join("device")).unwrap();
        fs::create_dir_all(nvidia.join("device")).unwrap();
        fs::write(amd.join("device/vendor"), "0x1002\n").unwrap();
        fs::write(nvidia.join("device/vendor"), "0x10de\n").unwrap();

        assert_eq!(super::find_gpu_in([amd.clone()], Vec::new()), (true, None));
        assert_eq!(super::find_nvidia_gpu_in([nvidia.clone()]), (true, None));

        fs::remove_dir_all(amd).unwrap();
        fs::remove_dir_all(nvidia).unwrap();
    }

    #[test]
    fn gpu_sysfs_is_sampled_and_recorded_without_want_gpu() {
        // sin GPU sysfs en esta máquina (CI sin /sys gráfico) no hay nada que comprobar
        let mut s = Sys::new();
        if s.gpu_sys.is_none() && s.gpu_engines.is_empty() && s.gpu_freq.is_none() {
            return;
        }
        s.want_gpu = false;
        let before = s.h_gpu_load.v.len();
        s.sample();
        // la carga de GPU se lee y se historía como cpu/ram/temp, sin depender del módulo gpu
        if s.gpu_sys.is_some() || s.gpu_freq.is_some() || !s.gpu_engines.is_empty() {
            assert_eq!(s.h_gpu_load.v.len(), before + 1);
            assert_eq!(s.h_gpu_load.v.back(), Some(&s.gpu_load));
        }
        if s.gpu_freq.is_some() {
            assert!(s.gpu_mhz > 0.0, "Intel freq not read without want_gpu");
            assert!(s.gpu_load_available, "Intel freq load must be available without want_gpu");
        }
    }

    #[test]
    fn intel_frequency_is_found_under_drm_card_gt() {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let card = std::env::temp_dir().join(format!("aspire-intel-gpu-{unique}"));
        let gt = card.join("gt/gt0");
        fs::create_dir_all(&gt).unwrap();
        fs::write(gt.join("rps_cur_freq_mhz"), "600\n").unwrap();
        fs::write(gt.join("rps_max_freq_mhz"), "1200\n").unwrap();
        fs::write(gt.join("rps_min_freq_mhz"), "100\n").unwrap();
        fs::write(gt.join("rc6_residency_ms"), "42\n").unwrap();

        let found = super::find_intel_freq_in([card.clone()]).unwrap();
        assert_eq!(found.0, gt.join("rps_cur_freq_mhz").to_string_lossy().into_owned());
        assert_eq!(found.1, gt.join("rps_max_freq_mhz").to_string_lossy().into_owned());
        assert_eq!(found.2.as_deref(), Some(gt.join("rps_min_freq_mhz").to_string_lossy().as_ref()));
        assert_eq!(found.3.as_deref(), Some(gt.join("rc6_residency_ms").to_string_lossy().as_ref()));

        fs::remove_dir_all(card).unwrap();
    }

    #[test]
    fn intel_freq_load_normalizes_between_min_and_max() {
        assert_eq!(super::intel_freq_load(100.0, 100.0, 1200.0), 0.0);
        assert_eq!(super::intel_freq_load(1200.0, 100.0, 1200.0), 1.0);
        assert!((super::intel_freq_load(650.0, 100.0, 1200.0) - 0.5).abs() < 1e-6);
        assert_eq!(super::intel_freq_load(50.0, 100.0, 1200.0), 0.0);
        // sin mínima conocida cae al cociente simple
        assert!((super::intel_freq_load(600.0, 0.0, 1200.0) - 0.5).abs() < 1e-6);
        assert_eq!(super::intel_freq_load(600.0, 0.0, 0.0), 0.0);
    }

    #[test]
    fn intel_engine_load_uses_busy_delta_over_elapsed_time() {
        assert!((super::engine_load_ratio(&[0, 10_000_000], &[25_000_000, 60_000_000], 100_000_000.0).unwrap() - 0.5).abs() < 1e-6);
        assert_eq!(super::engine_load_ratio(&[0], &[120_000_000], 100_000_000.0), Some(1.0));
        assert_eq!(super::engine_load_ratio(&[10], &[5], 100.0), None);
        assert_eq!(super::engine_load_ratio(&[0], &[1], 0.0), None);
    }

    #[test]
    fn intel_gpu_top_uses_the_busiest_engine_and_rejects_missing_metrics() {
        let output = r#"{"engines":{"Render/3D":{"busy":38.0,"sema":0.0,"wait":0.0},"Video":{"busy":57.0,"sema":0.0,"wait":0.0}}}
{"engines":{"Render/3D":{"busy":44.0,"sema":0.0,"wait":0.0}}}"#;
        assert_eq!(super::intel_gpu_top_load(output), Some(0.57));
        assert_eq!(super::intel_gpu_top_load("{\"engines\":{\"Render\":{\"busy\":\"-\",\"unit\":\"%\"}}}"), None);
        assert_eq!(super::intel_gpu_top_load("{\"engines\":{\"Render\":{\"busy\":57.0,\"unit\":\"ms\"}}}"), None);
    }

    #[test]
    fn swap_is_reported_when_configured() {
        let s = Sys::new();
        if s.swap_total > 0.0 {
            assert!(s.swap_used <= s.swap_total);
            assert!((s.swap - (s.swap_used / s.swap_total) as f32).abs() < 0.02);
        }
    }
}
