// Модель окон и рабочих столов MangoWM; mango.rs переводит его IPC в формат shell.
//
// Сворачивание делает шелл: спрятанное окно пропадает из бара; раскладкой и плавающими окнами
// управляет композитор.

use serde_json::{json, Value};
use std::sync::mpsc;

#[derive(Clone, Debug, Default)]
pub struct Layout {
    /// Posición de la ventana relativa a su monitor.
    pub pos: (f64, f64),
    pub size: (f64, f64),
    /// колонка и место в ней (лента)
    pub col: Option<(u32, u32)>,
}

#[derive(Clone, Debug, Default)]
pub struct Win {
    pub id: u64,
    pub title: String,
    pub app_id: String,
    pub ws: Option<u64>,
    pub workspace_ids: Vec<u64>,
    pub output: String,
    pub floating: bool,
    pub focused: bool,
    pub urgent: bool,
    pub fullscreen: bool,
    pub maximized: bool,
    pub ts: f64,
    pub layout: Layout,
    pub pid: Option<u32>,
}

impl Win {
    pub fn on_workspace(&self, id: u64) -> bool {
        self.ws == Some(id) || self.workspace_ids.contains(&id)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Ws {
    pub id: u64,
    pub idx: u32,
    pub name: Option<String>,
    pub output: String,
    pub layout: String,
    pub active: bool,
    pub focused: bool,
    pub urgent: bool,
}

/// трансляция экрана (события Cast*): что показывается и кому. Свои снимки
/// (grim шелла и aspire-shot) сюда не попадают — см. `ours`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cast {
    pub stream: u64,
    pub session: u64,
    /// PipeWire (порталы: OBS, браузер, Discord); иначе wlr-screencopy
    pub pipewire: bool,
    pub active: bool,
    /// монитор или окно; оба пусты — цель ещё не выбрана
    pub output: String,
    pub window: Option<u64>,
    pub pw_node: Option<u32>,
    /// кто смотрит: имя процесса (wlr-screencopy) или программы из PipeWire (privacy.rs); пусто — не знаем
    pub who: String,
}

#[derive(Default)]
pub struct Wm {
    pub ws: Vec<Ws>,
    pub wins: Vec<Win>,
    pub casts: Vec<Cast>,
    pub kb_names: Vec<String>,
    pub kb_idx: usize,
    pub overview: bool,
    pub hidden: Vec<u64>,
    pub min_order: Vec<u64>,
    tx: Option<mpsc::Sender<Value>>,
}

pub enum Ev {
    /// окно открылось впервые
    NewWindow(u64),
    KbSwitched,
    /// трансляции экрана поменялись
    Casts,
    Changed,
}

/// в фокусе игра или окно на весь экран
pub fn game_focused() -> bool {
    let (id, fullscreen) = crate::mango::focused_app();
    id.starts_with("steam_app_") || id == "gamescope" || id == "org.vinegarhq.Sober" || id.ends_with(".exe") || fullscreen
}

/// MangoWM публикует события окон, тегов и мониторов через свой IPC.
pub fn spawn_stream(send: impl Fn(Value) + Send + 'static) {
    crate::mango::spawn_stream(send);
}

fn parse_win(v: &Value) -> Win {
    let l = &v["layout"];
    let pair = |x: &Value| -> Option<(f64, f64)> { Some((x.get(0)?.as_f64()?, x.get(1)?.as_f64()?)) };
    let ws = v["workspace_id"].as_u64();
    let mut workspace_ids = v["workspace_ids"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect::<Vec<_>>();
    if workspace_ids.is_empty() {
        workspace_ids.extend(ws);
    }
    Win {
        id: v["id"].as_u64().unwrap_or(0),
        title: v["title"].as_str().unwrap_or("").to_string(),
        app_id: v["app_id"].as_str().unwrap_or("").to_string(),
        ws,
        workspace_ids,
        output: v["output"].as_str().unwrap_or("").to_string(),
        floating: v["is_floating"].as_bool().unwrap_or(false),
        focused: v["is_focused"].as_bool().unwrap_or(false),
        urgent: v["is_urgent"].as_bool().unwrap_or(false),
        fullscreen: v["is_fullscreen"].as_bool().unwrap_or(false),
        maximized: v["is_maximized"].as_bool().unwrap_or(false),
        ts: ts_of(&v["focus_timestamp"]),
        pid: v["pid"].as_u64().map(|p| p as u32),
        layout: Layout {
            pos: pair(&l["tile_position"]).unwrap_or((0.0, 0.0)),
            size: pair(&l["tile_size"]).unwrap_or((0.0, 0.0)),
            col: l["pos_in_scrolling_layout"].get(0).and_then(|c| Some((c.as_u64()? as u32, l["pos_in_scrolling_layout"][1].as_u64()? as u32))),
        },
    }
}

fn ts_of(v: &Value) -> f64 {
    v["secs"].as_f64().unwrap_or(0.0) + v["nanos"].as_f64().unwrap_or(0.0) / 1e9
}

fn parse_ws(v: &Value) -> Ws {
    Ws {
        id: v["id"].as_u64().unwrap_or(0),
        idx: v["idx"].as_u64().unwrap_or(0) as u32,
        name: v["name"].as_str().map(|s| s.to_string()),
        output: v["output"].as_str().unwrap_or("").to_string(),
        layout: v["layout"].as_str().unwrap_or("").to_string(),
        active: v["is_active"].as_bool().unwrap_or(false),
        focused: v["is_focused"].as_bool().unwrap_or(false),
        urgent: v["is_urgent"].as_bool().unwrap_or(false),
    }
}

impl Wm {
    pub fn new() -> Wm {
        let (tx, rx) = mpsc::channel::<Value>();
        std::thread::Builder::new()
            .name("wm-act".into())
            .spawn(move || {
                while let Ok(a) = rx.recv() {
                    let Some(c) = a.as_str() else { continue };
                    crate::mango::run(c);
                }
            })
            .ok();
        Wm { tx: Some(tx), ..Default::default() }
    }

    pub fn act(&self, a: Value) {
        let Some(tx) = &self.tx else { return };
        for c in crate::mango::translate(self, &a) {
            let _ = tx.send(Value::String(c));
        }
    }

    // ── consultas ─────────────────────────────────────────────────────────────
    pub fn focused_output(&self) -> String {
        self.ws.iter().find(|w| w.focused).or(self.ws.first()).map(|w| w.output.clone()).unwrap_or_default()
    }
    pub fn active_ws(&self, output: &str) -> Option<&Ws> {
        self.ws.iter().find(|w| w.output == output && w.active)
    }
    pub fn active_layout(&self, output: &str) -> Option<&str> {
        self.active_ws(output).map(|ws| ws.layout.as_str()).filter(|layout| !layout.is_empty())
    }
    pub fn focused_win(&self) -> Option<&Win> {
        self.wins.iter().find(|w| w.focused)
    }
    pub fn win(&self, id: u64) -> Option<&Win> {
        self.wins.iter().find(|w| w.id == id)
    }
    pub fn is_min(&self, w: &Win) -> bool {
        self.hidden.contains(&w.id)
    }
    pub fn kb_short(&self) -> String {
        let n = self.kb_names.get(self.kb_idx).map(|s| s.to_lowercase()).unwrap_or_default();
        let code = match n.split(['(', ',']).next().unwrap_or("").trim() {
            "russian" => Some("RU"),
            "english" => Some("EN"),
            "spanish" => Some("ES"),
            "portuguese" => Some("PT"),
            "german" => Some("DE"),
            "french" => Some("FR"),
            "italian" => Some("IT"),
            "ukrainian" => Some("UK"),
            "polish" => Some("PL"),
            "dutch" => Some("NL"),
            "swedish" => Some("SV"),
            "czech" => Some("CS"),
            "turkish" => Some("TR"),
            _ => None,
        };
        if let Some(c) = code {
            return c.into();
        }
        if n.starts_with("eng") {
            "EN".into()
        } else if n.starts_with("rus") {
            "RU".into()
        } else {
            n.chars().take(2).collect::<String>().to_uppercase()
        }
    }
    /// столы монитора для бара: занятые и активный; спрятанные (только свёрнутые) — нет
    /// стол «занят» для бара: активный, с окнами (не свёрнутыми) или именованный, если он не
    /// только склад свёрнутых
    pub fn ws_busy(&self, ws: &Ws) -> bool {
        let live = self.wins.iter().any(|w| w.on_workspace(ws.id) && !self.is_min(w));
        let hidden = self.wins.iter().any(|w| w.on_workspace(ws.id) && self.hidden.contains(&w.id));
        ws.active || live || (!hidden && ws.name.is_some())
    }
    pub fn has_windows(&self, ws: u64) -> bool {
        self.wins.iter().any(|w| w.on_workspace(ws) && !self.is_min(w))
    }
    /// окна тега в порядке колонок, плавающие — после
    pub fn windows_on(&self, ws: u64) -> Vec<Win> {
        let mut v: Vec<Win> = self.wins.iter().filter(|w| w.on_workspace(ws) && !self.is_min(w)).cloned().collect();
        v.sort_by_key(|w| match w.layout.col {
            Some((c, t)) => (0u8, c, t, w.id),
            None => (1u8, u32::MAX, u32::MAX, w.id),
        });
        v
    }
    pub fn minimized(&self) -> Vec<Win> {
        let mut v: Vec<Win> = self.wins.iter().filter(|w| self.is_min(w)).cloned().collect();
        v.sort_by_key(|w| self.min_order.iter().position(|x| *x == w.id).unwrap_or(0));
        v
    }

    // ── acciones ────────────────────────────────────────────────────────────
    pub fn close_window(&self, id: u64) {
        self.act(json!({"CloseWindow": {"id": id}}));
    }
    pub fn focus_ws(&self, ws: &Ws) {
        if ws.output != self.focused_output() {
            self.act(json!({"FocusMonitor": {"output": ws.output}}));
        }
        self.act(json!({"FocusWorkspace": {"reference": {"Id": ws.id}}}));
    }

    pub fn minimize(&mut self, id: u64) {
        let Some(w) = self.win(id).cloned() else { return };
        if self.is_min(&w) {
            return;
        }
        self.min_order.retain(|x| *x != id);
        self.min_order.push(id);
        // Keep minimized window IDs in a shell-owned list for the dock.
        self.hidden.push(id);
        self.act(json!({"MinimizeWindow": {"id": id}}));
    }
    pub fn restore(&mut self, id: u64) {
        self.min_order.retain(|x| *x != id);
        self.hidden.retain(|x| *x != id);
        self.act(json!({"RestoreWindow": {"id": id}}));
    }
    pub fn restore_last(&mut self) {
        if let Some(w) = self.minimized().last() {
            let id = w.id;
            self.restore(id);
        }
    }
    /// к окну: свёрнутое — вернуть (фокус на спрятанный стол открыл бы его)
    pub fn focus_window(&mut self, id: u64) {
        if self.win(id).is_some_and(|w| self.is_min(w)) {
            self.restore(id);
        } else {
            self.act(json!({"FocusWindow": {"id": id}}));
        }
    }
    pub fn toggle_minimize(&mut self, id: u64) {
        let Some(w) = self.win(id).cloned() else { return };
        if self.is_min(&w) {
            self.restore(id);
        } else if w.focused {
            self.minimize(id);
        } else {
            self.act(json!({"FocusWindow": {"id": id}}));
        }
    }

    /// Синхронизировать состояние сворачивания, сообщённое MangoWM.
    fn note_minimized(&mut self, v: &Value) {
        let (Some(id), Some(min)) = (v["id"].as_u64(), v["is_minimized"].as_bool()) else { return };
        let had = self.hidden.contains(&id);
        if min && !had {
            self.hidden.push(id);
            self.min_order.push(id);
        } else if !min && had {
            self.hidden.retain(|x| *x != id);
            self.min_order.retain(|x| *x != id);
        }
    }

    // ── hilo de eventos ───────────────────────────────────────────────────────
    pub fn handle(&mut self, ev: Value) -> Vec<Ev> {
        let mut out = vec![Ev::Changed];
        let Value::Object(m) = ev else { return out };
        let Some((k, d)) = m.into_iter().next() else { return out };
        match k.as_str() {
            "WorkspacesChanged" => {
                self.ws = d["workspaces"].as_array().map(|a| a.iter().map(parse_ws).collect()).unwrap_or_default();
                self.ws.sort_by(|a, b| a.output.cmp(&b.output).then(a.idx.cmp(&b.idx)));
            }
            "WorkspaceActivated" => {
                let id = d["id"].as_u64().unwrap_or(0);
                let focused = d["focused"].as_bool().unwrap_or(false);
                if let Some(out) = self.ws.iter().find(|w| w.id == id).map(|w| w.output.clone()) {
                    for w in self.ws.iter_mut() {
                        if w.output == out {
                            w.active = w.id == id;
                        }
                        if focused {
                            w.focused = w.id == id;
                        }
                    }
                }
            }
            "WorkspaceUrgencyChanged" => {
                let id = d["id"].as_u64().unwrap_or(0);
                if let Some(w) = self.ws.iter_mut().find(|w| w.id == id) {
                    w.urgent = d["urgent"].as_bool().unwrap_or(false);
                }
            }
            "WindowsChanged" => {
                let list = d["windows"].as_array().cloned().unwrap_or_default();
                self.wins = list.iter().map(parse_win).collect();
                for w in &list {
                    self.note_minimized(w);
                }
                // окна, которых больше нет, — и из списков свёрнутых
                let live: Vec<u64> = self.wins.iter().map(|w| w.id).collect();
                self.hidden.retain(|x| live.contains(x));
                self.min_order.retain(|x| live.contains(x));
            }
            "WindowOpenedOrChanged" => {
                self.note_minimized(&d["window"]);
                let w = parse_win(&d["window"]);
                let known = self.wins.iter().any(|x| x.id == w.id);
                if w.focused {
                    for x in self.wins.iter_mut() {
                        x.focused = false;
                    }
                }
                if !known {
                    out.push(Ev::NewWindow(w.id));
                }
                if let Some(x) = self.wins.iter_mut().find(|x| x.id == w.id) {
                    *x = w;
                } else {
                    self.wins.push(w);
                }
            }
            "WindowClosed" => {
                let id = d["id"].as_u64().unwrap_or(0);
                self.wins.retain(|x| x.id != id);
                self.hidden.retain(|x| *x != id);
                self.min_order.retain(|x| *x != id);
            }
            "WindowFocusChanged" => {
                let id = d["id"].as_u64();
                for x in self.wins.iter_mut() {
                    x.focused = Some(x.id) == id;
                }
            }
            "WindowFocusTimestampChanged" => {
                let id = d["id"].as_u64().unwrap_or(0);
                if let Some(x) = self.wins.iter_mut().find(|x| x.id == id) {
                    x.ts = ts_of(&d["focus_timestamp"]);
                }
            }
            "WindowUrgencyChanged" => {
                let id = d["id"].as_u64().unwrap_or(0);
                if let Some(x) = self.wins.iter_mut().find(|x| x.id == id) {
                    x.urgent = d["urgent"].as_bool().unwrap_or(false);
                }
            }
            "WindowLayoutsChanged" => {
                if let Some(ch) = d["changes"].as_array() {
                    for c in ch {
                        let id = c[0].as_u64().unwrap_or(0);
                        let tmp = parse_win(&json!({"layout": c[1]}));
                        if let Some(x) = self.wins.iter_mut().find(|x| x.id == id) {
                            x.layout = tmp.layout;
                        }
                    }
                }
            }
            "KeyboardLayoutsChanged" => {
                let k = &d["keyboard_layouts"];
                self.kb_names = k["names"].as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default();
                self.kb_idx = k["current_idx"].as_u64().unwrap_or(0) as usize;
            }
            "KeyboardLayoutSwitched" => {
                self.kb_idx = d["idx"].as_u64().unwrap_or(0) as usize;
                out.push(Ev::KbSwitched);
            }
            // программа просит свернуть или вернуть окно (кнопка в её заголовке): композитор не сворачивает сам
            "MinimizeRequest" => {
                if let Some(id) = d["id"].as_u64() {
                    if d["minimized"].as_bool() == Some(false) {
                        if self.hidden.contains(&id) {
                            self.restore(id);
                        }
                    } else {
                        self.minimize(id);
                    }
                }
            }
            "OverviewOpenedOrClosed" => {
                self.overview = d["is_open"].as_bool().unwrap_or(false);
            }
            // весь список — в начале потока, дальше по одной: началась (или сменилась) и кончилась
            "CastsChanged" => {
                let old = std::mem::take(&mut self.casts);
                self.casts = d["casts"].as_array().into_iter().flatten().filter_map(|c| cast_of(c, &old)).collect();
                out.push(Ev::Casts);
            }
            "CastStartedOrChanged" => {
                if let Some(c) = cast_of(&d["cast"], &self.casts) {
                    match self.casts.iter_mut().find(|x| x.stream == c.stream) {
                        Some(x) => *x = c,
                        None => self.casts.push(c),
                    }
                    out.push(Ev::Casts);
                }
            }
            "CastStopped" => {
                let id = d["stream_id"].as_u64();
                self.casts.retain(|x| Some(x.stream) != id);
                out.push(Ev::Casts);
            }
            _ => {}
        }
        out
    }
}

/// трансляция из события; свои (снимки шелла и aspire-shot) — None. Имя смотрящего сохраняется из
/// прошлого состояния того же потока: PipeWire его не повторяет
fn cast_of(v: &Value, old: &[Cast]) -> Option<Cast> {
    let stream = v["stream_id"].as_u64()?;
    let pid = v["pid"].as_u64().map(|p| p as u32);
    if pid.is_some_and(ours) {
        return None;
    }
    let t = &v["target"];
    let mut c = Cast {
        stream,
        session: v["session_id"].as_u64().unwrap_or(0),
        pipewire: v["kind"].as_str() == Some("PipeWire"),
        active: v["is_active"].as_bool().unwrap_or(true),
        output: t["Output"]["name"].as_str().unwrap_or("").into(),
        window: t["Window"]["id"].as_u64(),
        pw_node: v["pw_node_id"].as_u64().map(|n| n as u32),
        who: pid.and_then(|p| std::fs::read_to_string(format!("/proc/{p}/comm")).ok()).map(|s| s.trim().to_string()).unwrap_or_default(),
    };
    if c.who.is_empty() {
        c.who = old.iter().find(|o| o.stream == stream && o.pw_node == c.pw_node).map(|o| o.who.clone()).unwrap_or_default();
    }
    Some(c)
}

/// снимок экрана от нас самих: процесс — шелл, aspire-shot или их ребёнок (grim) — до трёх колен вверх
fn ours(pid: u32) -> bool {
    let me = std::process::id();
    let mut p = pid;
    for _ in 0..4 {
        if p == me || p <= 1 {
            return p == me;
        }
        let comm = std::fs::read_to_string(format!("/proc/{p}/comm")).unwrap_or_default();
        if matches!(comm.trim(), "aspire-shell" | "aspire-shot") {
            return true;
        }
        let stat = std::fs::read_to_string(format!("/proc/{p}/stat")).unwrap_or_default();
        // поле 4 — родитель; имя (поле 2) в скобках может содержать пробелы
        let Some(pp) = stat.rsplit_once(')').and_then(|(_, r)| r.split_whitespace().nth(1)?.parse().ok()) else { return false };
        p = pp;
    }
    false
}
