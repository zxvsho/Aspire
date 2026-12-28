use crate::wm::{Wm, Ws};
use serde_json::{json, Value};

pub const NAME: &str = "MangoWM";

pub fn session_key() -> String {
    std::env::var("MANGO_INSTANCE_SIGNATURE").ok().filter(|v| !v.is_empty()).unwrap_or_default()
}
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::time::Duration;

fn socket() -> Option<String> {
    std::env::var("MANGO_INSTANCE_SIGNATURE").ok().filter(|s| !s.is_empty())
}

fn request(cmd: &str) -> Option<Value> {
    use std::io::Read;
    let mut stream = UnixStream::connect(socket()?).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    stream.write_all(cmd.as_bytes()).ok()?;
    stream.write_all(b"\n").ok()?;
    let mut raw = Vec::new();
    BufReader::new(stream.take(4 << 20)).read_until(b'\n', &mut raw).ok()?;
    serde_json::from_slice(&raw).or_else(|_| serde_json::from_str(&String::from_utf8_lossy(&raw))).ok()
}

pub fn monitors() -> Option<Value> {
    request("get all-monitors")
}

fn values<'a>(v: &'a Value, keys: &[&str]) -> &'a [Value] {
    v.as_array()
        .or_else(|| keys.iter().find_map(|k| v.get(*k).and_then(Value::as_array)))
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn workspace_id(monitor: usize, tag: u64) -> u64 {
    ((monitor as u64 + 1) << 32) | tag
}

fn tag_index(tag: &Value) -> Option<u64> {
    tag["index"].as_u64().filter(|i| *i > 0)
}

fn monitor_name(m: &Value) -> &str {
    m["name"].as_str().unwrap_or("")
}

/// Turn Mango's per-monitor tags and multi-tag client records into the shared shell model.
fn snapshot(monitors: &Value, clients: &Value) -> (Value, Value) {
    let monitors = values(monitors, &["all_monitors", "all-monitors", "monitors"]);
    let clients = values(clients, &["all_clients", "all-clients", "clients"]);
    let mut ws = Vec::new();
    let mut monitor_ids = HashMap::new();

    for (monitor_idx, monitor) in monitors.iter().enumerate() {
        let output = monitor_name(monitor);
        let (x, y) = (monitor["x"].as_f64().unwrap_or(0.0), monitor["y"].as_f64().unwrap_or(0.0));
        monitor_ids.insert(output.to_string(), (monitor_idx, x, y));
        let active_tags: Vec<u64> = values(monitor, &["active_tags"])
            .iter()
            .filter_map(Value::as_u64)
            .filter(|i| *i > 0)
            .collect();
        let primary_tag = active_tags.first().copied();

        for tag in values(monitor, &["tags"]) {
            let Some(idx) = tag_index(tag) else { continue };
            let active = tag["is_active"].as_bool().unwrap_or_else(|| active_tags.contains(&idx));
            let id = workspace_id(monitor_idx, idx);
            ws.push(json!({
                "id": id,
                "idx": idx,
                "name": tag["name"].as_str(),
                "output": output,
                "layout": monitor["layout_symbol"].as_str().unwrap_or(""),
                "is_active": active,
                "is_focused": monitor["active"].as_bool().unwrap_or(false) && primary_tag == Some(idx),
                "is_urgent": tag["is_urgent"].as_bool().unwrap_or(false),
            }));
        }
    }

    let windows = clients
        .iter()
        .enumerate()
        .map(|(order, client)| {
            let output = client["monitor"].as_str().unwrap_or("");
            let membership: Vec<u64> = values(client, &["tags"])
                .iter()
                .filter_map(Value::as_u64)
                .filter(|idx| *idx > 0)
                .filter_map(|idx| monitor_ids.get(output).map(|(mi, _, _)| workspace_id(*mi, idx)))
                .collect();
            let (mx, my) = monitor_ids.get(output).map(|(_, x, y)| (*x, *y)).unwrap_or((0.0, 0.0));
            let x = client["x"].as_f64().unwrap_or(0.0) - mx;
            let y = client["y"].as_f64().unwrap_or(0.0) - my;
            json!({
                "id": client["id"],
                "title": client["title"].as_str().unwrap_or(""),
                "app_id": client["appid"].as_str().unwrap_or(""),
                "output": output,
                "workspace_id": membership.first().copied(),
                "workspace_ids": membership,
                "is_floating": client["is_floating"].as_bool().unwrap_or(false),
                "is_focused": client["is_focused"].as_bool().unwrap_or(false),
                "is_urgent": client["is_urgent"].as_bool().unwrap_or(false),
                "is_fullscreen": client["is_fullscreen"].as_bool().unwrap_or(false),
                "is_maximized": client["is_maximized"].as_bool().unwrap_or(false),
                "is_minimized": client["is_minimized"].as_bool().unwrap_or(false) || client["is_scratchpad"].as_bool().unwrap_or(false),
                "pid": client["pid"],
                "focus_timestamp": { "secs": order, "nanos": 0 },
                "layout": {
                    "tile_pos_in_workspace_view": [x, y],
                    "tile_position": [x, y],
                    "tile_size": [client["width"].as_f64().unwrap_or(0.0), client["height"].as_f64().unwrap_or(0.0)],
                },
            })
        })
        .collect::<Vec<_>>();

    (json!({"WorkspacesChanged": {"workspaces": ws}}), json!({"WindowsChanged": {"windows": windows}}))
}

fn snapshot_now() -> Option<(Value, Value)> {
    let monitors = request("get all-monitors")?;
    let clients = request("get all-clients")?;
    Some(snapshot(&monitors, &clients))
}

fn watch(cmd: &'static str, tx: mpsc::Sender<Option<Value>>) {
    loop {
        if let Some(path) = socket() {
            if let Ok(stream) = UnixStream::connect(path) {
                let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                let mut stream = stream;
                if stream.write_all(cmd.as_bytes()).is_ok() && stream.write_all(b"\n").is_ok() {
                    let _ = stream.set_read_timeout(None);
                    let mut reader = BufReader::new(stream);
                    let mut line = Vec::new();
                    loop {
                        line.clear();
                        match reader.read_until(b'\n', &mut line) {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {
                                if tx.send(None).is_err() {
                                    return;
                                }
                            }
                        }
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn kb_event(layout: &str) -> Value {
    json!({"KeyboardLayoutsChanged": {"keyboard_layouts": {"names": [layout], "current_idx": 0}}})
}

fn watch_keyboard(tx: mpsc::Sender<Option<Value>>) {
    loop {
        if let Some(path) = socket() {
            if let Ok(stream) = UnixStream::connect(path) {
                let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                let mut stream = stream;
                if stream.write_all(b"watch keyboardlayout\n").is_ok() {
                    let _ = stream.set_read_timeout(None);
                    let mut reader = BufReader::new(stream);
                    let mut line = Vec::new();
                    let mut first = true;
                    loop {
                        line.clear();
                        match reader.read_until(b'\n', &mut line) {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {
                                let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
                                let Some(layout) = v["layout"].as_str().filter(|s| !s.is_empty()) else { continue };
                                if tx.send(Some(kb_event(layout))).is_err() {
                                    return;
                                }
                                if !first {
                                    let _ = tx.send(Some(json!({"KeyboardLayoutSwitched": {"idx": 0}})));
                                }
                                first = false;
                            }
                        }
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

pub fn spawn_stream(send: impl Fn(Value) + Send + 'static) {
    // None: compositor state changed, reload the snapshot; Some: an event ready to forward.
    let (tx, rx) = mpsc::channel::<Option<Value>>();
    for cmd in ["watch all-monitors", "watch all-clients", "watch all-tags"] {
        let tx = tx.clone();
        let _ = std::thread::Builder::new().name("mango-watch".into()).stack_size(512 * 1024).spawn(move || watch(cmd, tx));
    }
    {
        let tx = tx.clone();
        let _ = std::thread::Builder::new().name("mango-kb".into()).stack_size(512 * 1024).spawn(move || watch_keyboard(tx));
    }
    let _ = std::thread::Builder::new().name("mango-events".into()).stack_size(512 * 1024).spawn(move || {
        let mut last_snap: Option<(Value, Value)> = None;
        while let Ok(msg) = rx.recv() {
            if let Some(v) = msg {
                send(v);
                continue;
            }
            while rx.try_recv().is_ok() {}
            if let Some((workspaces, windows)) = snapshot_now() {
                if let Some((prev_ws, prev_win)) = &last_snap {
                    if *prev_ws != workspaces {
                        send(workspaces.clone());
                    }
                    if *prev_win != windows {
                        send(windows.clone());
                    }
                } else {
                    send(workspaces.clone());
                    send(windows.clone());
                }
                last_snap = Some((workspaces, windows));
            }
        }
    });
}

pub fn run(cmd: &str) {
    let Some(reply) = request(&format!("dispatch {cmd}")) else {
        eprintln!("mango: IPC request failed: {cmd}");
        return;
    };
    if reply.get("error").is_some() || reply.get("success").and_then(Value::as_bool) == Some(false) {
        eprintln!("mango: {cmd} → {reply}");
    }
}

pub fn spawn_sh(cmd: &str) -> bool {
    let Some(reply) = request(&format!("dispatch spawn,{cmd}")) else { return false };
    reply.get("success").and_then(Value::as_bool) == Some(true)
}

pub fn spawn_command(cmd: &str) {
    use std::process::{Command, Stdio};
    if !spawn_sh(cmd) {
        let _ = Command::new("setsid").args(["-f", "sh", "-c", cmd]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

pub fn focused_app() -> (String, bool) {
    let Some(reply) = request("get focusing-client") else { return (String::new(), false) };
    let client = ["focusing_client", "client", "focusing-client"].iter().find_map(|k| reply.get(*k)).unwrap_or(&reply);
    (client["appid"].as_str().unwrap_or("").to_string(), client["is_fullscreen"].as_bool().unwrap_or(false))
}

fn output_token(output: &str) -> bool {
    !output.is_empty() && output.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}

fn workspace_for_id(n: &Wm, id: u64) -> Option<&Ws> {
    n.ws.iter().find(|ws| ws.id == id)
}

pub fn translate(n: &Wm, action: &Value) -> Vec<String> {
    let Some((name, data)) = action.as_object().and_then(|m| m.iter().next()) else { return Vec::new() };
    let client_cmd = |func: &str, id: u64| format!("{func} client,{id}");

    match name.as_str() {
        "FocusMonitor" => {
            let output = data["output"].as_str().unwrap_or("");
            if output_token(output) { vec![format!("focusmon,{output}")] } else { Vec::new() }
        }
        "FocusWorkspace" => {
            let target = data["reference"]["Id"].as_u64().and_then(|id| workspace_for_id(n, id));
            let focused_output = n.focused_output();
            let output = target.map(|ws| ws.output.as_str()).unwrap_or(&focused_output).to_string();
            let idx = target.map(|ws| ws.idx as u64).or_else(|| data["reference"]["Index"].as_u64());
            let Some(idx) = idx else { return Vec::new() };
            let mut commands = Vec::new();
            if output != n.focused_output() && output_token(&output) {
                commands.push(format!("focusmon,{output}"));
            }
            commands.push(format!("view,{idx},0"));
            commands
        }
        "MoveWindowToWorkspace" => {
            let Some(id) = data["window_id"].as_u64().or_else(|| data["id"].as_u64()) else { return Vec::new() };
            let source = n.win(id).and_then(|win| win.ws.and_then(|ws| workspace_for_id(n, ws))).map(|ws| ws.output.as_str());
            let target = data["reference"]["Id"].as_u64().and_then(|ws| workspace_for_id(n, ws));
            let focused_output = n.focused_output();
            let output = target.map(|ws| ws.output.as_str()).or(source).unwrap_or(&focused_output).to_string();
            let idx = target.map(|ws| ws.idx as u64).or_else(|| data["reference"]["Index"].as_u64());
            let Some(idx) = idx else { return Vec::new() };
            if !output_token(&output) { return Vec::new() }
            let mut commands = Vec::new();
            if source.is_some_and(|from| from != output) {
                commands.push(client_cmd(&format!("tagmon,{output},1"), id));
            }
            commands.push(client_cmd(&format!("tag,{idx},0"), id));
            commands
        }
        "FocusWindow" => data["id"].as_u64().map(|id| vec![client_cmd("focusid", id)]).unwrap_or_default(),
        "CloseWindow" => data["id"].as_u64().map(|id| vec![client_cmd("killclient", id)]).unwrap_or_default(),
        "ToggleWindowFloating" => data["id"].as_u64().map(|id| vec![client_cmd("togglefloating", id)]).unwrap_or_default(),
        "FullscreenWindow" | "ToggleWindowFullscreen" => data["id"].as_u64().map(|id| vec![client_cmd("togglefullscreen", id)]).unwrap_or_default(),
        "ToggleWindowMaximize" => data["id"].as_u64().map(|id| vec![client_cmd("togglemaximizescreen", id)]).unwrap_or_default(),
        "MinimizeWindow" => data["id"].as_u64().map(|id| vec![client_cmd("minimized", id)]).unwrap_or_default(),
        "RestoreWindow" => data["id"].as_u64().map(|id| vec![client_cmd("restore_minimized", id)]).unwrap_or_default(),
        "MoveWindowBy" => {
            let (Some(id), Some(dx), Some(dy)) = (data["id"].as_u64(), data["dx"].as_i64(), data["dy"].as_i64()) else { return Vec::new() };
            vec![client_cmd(&format!("movewin,{dx:+},{dy:+}"), id)]
        }
        "ResizeWindowBy" => {
            let (Some(id), Some(dw), Some(dh)) = (data["id"].as_u64(), data["dw"].as_i64(), data["dh"].as_i64()) else { return Vec::new() };
            vec![client_cmd(&format!("resizewin,{dw:+},{dh:+}"), id)]
        }
        "SwitchLayout" => vec!["switch_keyboard_layout".into()],
        "Quit" => vec!["quit".into()],
        "ToggleOverview" => vec!["toggleoverview,0".into()],
        "FocusWorkspaceUp" => vec!["viewtoleft,0".into()],
        "FocusWorkspaceDown" => vec!["viewtoright,0".into()],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_preserves_per_monitor_and_multi_tag_membership() {
        let monitors = json!({"all_monitors": [{
            "name": "DP-1", "active": true, "x": 0, "y": 0, "active_tags": [2], "layout_symbol": "[]=",
            "tags": [
                {"index": 1, "is_active": false, "is_urgent": false},
                {"index": 2, "is_active": true, "is_urgent": true},
                {"index": 3, "is_active": false, "is_urgent": false}
            ]
        }]});
        let clients = json!({"all_clients": [{
            "id": 71, "pid": 900, "title": "editor", "appid": "editor", "monitor": "DP-1",
            "tags": [1, 3], "is_floating": true, "is_focused": false, "is_fullscreen": false,
            "is_urgent": false, "is_minimized": false, "is_scratchpad": false,
            "x": 40, "y": 50, "width": 600, "height": 400
        }]});

        let (workspaces, windows) = snapshot(&monitors, &clients);
        let list = workspaces["WorkspacesChanged"]["workspaces"].as_array().unwrap();
        let win = &windows["WindowsChanged"]["windows"][0];
        assert_eq!(list.len(), 3);
        assert_eq!(list[1]["id"], workspace_id(0, 2));
        assert_eq!(list[1]["is_active"], true);
        assert_eq!(list[1]["is_focused"], true);
        assert_eq!(list[1]["layout"], "[]=");
        assert_eq!(list[1]["is_urgent"], true);
        assert_eq!(win["workspace_ids"], json!([workspace_id(0, 1), workspace_id(0, 3)]));
        assert_eq!(win["workspace_id"], workspace_id(0, 1));
    }

    #[test]
    fn desk_geometry_actions_target_the_requested_client() {
        let wm = Wm::default();
        assert_eq!(
            translate(&wm, &json!({"MoveWindowBy": {"id": 71, "dx": 12, "dy": -8}})),
            vec!["movewin,+12,-8 client,71"]
        );
        assert_eq!(
            translate(&wm, &json!({"ResizeWindowBy": {"id": 71, "dw": -2, "dh": 34}})),
            vec!["resizewin,-2,+34 client,71"]
        );
        assert!(translate(&wm, &json!({"MoveWindowBy": {"dx": 12, "dy": 8}})).is_empty());
    }

    #[test]
    fn snapshot_keeps_unfocused_monitors_with_valid_modes() {
        let monitors = json!({"all_monitors": [
            {"name":"HDMI-A-1", "active":true, "x":0, "y":0, "layout_symbol":"[]=", "tags":[{"index":1,"is_active":true}]},
            {"name":"eDP-1", "active":false, "x":1680, "y":0, "layout_symbol":"|||", "tags":[{"index":1,"is_active":true}]}
        ]});
        let clients = json!({"all_clients": []});
        let (workspaces, _) = snapshot(&monitors, &clients);
        let workspaces = workspaces["WorkspacesChanged"]["workspaces"].as_array().unwrap();
        assert!(workspaces.iter().any(|ws| ws["output"] == "HDMI-A-1"));
        let unfocused = workspaces.iter().find(|ws| ws["output"] == "eDP-1").unwrap();
        assert_eq!(unfocused["is_focused"], false);
        assert_eq!(unfocused["layout"], "|||");
    }

    #[test]
    fn focus_and_tag_actions_use_mango_dispatches() {
        let mut n = Wm::default();
        n.ws.push(Ws { id: workspace_id(0, 2), idx: 2, output: "DP-1".into(), ..Default::default() });
        assert_eq!(translate(&n, &json!({"FocusWorkspace": {"reference": {"Id": workspace_id(0, 2)}}})), ["view,2,0"]);
        assert_eq!(translate(&n, &json!({"FocusWindow": {"id": 71}})), ["focusid client,71"]);
        assert_eq!(translate(&n, &json!({"CloseWindow": {"id": 71}})), ["killclient client,71"]);
        assert_eq!(translate(&n, &json!({"SwitchLayout": {"layout": "Next"}})), ["switch_keyboard_layout"]);
        assert_eq!(translate(&n, &json!({"Quit": {"skip_confirmation": true}})), ["quit"]);
    }

    #[test]
    fn events_populate_the_shared_window_model() {
        let monitors = json!({"all_monitors": [{
            "name": "DP-1", "active": true, "x": 0, "y": 0, "active_tags": [2], "layout_symbol": "[]=",
            "tags": [
                {"index": 1, "is_active": false, "is_urgent": false},
                {"index": 2, "is_active": true, "is_urgent": false}
            ]
        }]});
        let clients = json!({"all_clients": [{
            "id": 71, "pid": 900, "title": "editor", "appid": "editor", "monitor": "DP-1",
            "tags": [1, 2], "is_floating": true, "is_focused": true, "is_fullscreen": false,
            "is_urgent": false, "is_minimized": false, "is_scratchpad": false,
            "x": 40, "y": 50, "width": 600, "height": 400
        }]});
        let (workspaces, windows) = snapshot(&monitors, &clients);
        let mut n = Wm::default();
        n.handle(workspaces);
        n.handle(windows);

        assert_eq!(n.focused_output(), "DP-1");
        assert_eq!(n.active_ws("DP-1").map(|ws| ws.idx), Some(2));
        assert_eq!(n.active_layout("DP-1"), Some("[]="));
        let win = n.win(71).unwrap();
        assert!(win.on_workspace(workspace_id(0, 1)));
        assert!(win.on_workspace(workspace_id(0, 2)));
        assert_eq!(n.focused_win().map(|w| w.id), Some(71));
    }

    #[test]
    fn moving_a_window_between_monitors_preserves_its_tags_then_sets_target_tag() {
        let mut n = Wm::default();
        let source = workspace_id(0, 1);
        let target = workspace_id(1, 3);
        n.ws.push(Ws { id: source, idx: 1, output: "DP-1".into(), focused: true, ..Default::default() });
        n.ws.push(Ws { id: target, idx: 3, output: "DP-2".into(), ..Default::default() });
        n.wins.push(crate::wm::Win { id: 71, ws: Some(source), ..Default::default() });

        assert_eq!(
            translate(&n, &json!({"MoveWindowToWorkspace": {"window_id": 71, "reference": {"Id": target}}})),
            ["tagmon,DP-2,1 client,71", "tag,3,0 client,71"]
        );
    }
}